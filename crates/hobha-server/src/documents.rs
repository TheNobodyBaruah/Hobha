//! Files the user adds, and the search in them (CONV-03, CTX-01, CTX-02).
//!
//! A file is read as soon as it is chosen, and belongs to a conversation once that is created. The search
//! model then reads its pieces in the background. Until it is done, or without it, words still work.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::body::to_bytes;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, Request, State};
use axum::http::StatusCode;
use hobha_context::{Embedder, ModelProblem, SearchModel, merge};
use hobha_domain::one_line;
use hobha_ingest::{Format, MOST_FILE, Page, ReadFile, Unreadable, same_signs, split};
use hobha_store::{Documents, Meaning, NewDocument, NewPiece, StoreError};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::{Notify, Semaphore, watch};
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use uuid::Uuid;

use crate::api::{App, Body, Done, ItemId};
use crate::closed;
use crate::problem::{Problem, Reason};
use crate::wire::{DocumentView, FoundPiece, SearchModelView, SearchRequest, SearchView};

/// The model takes a lot of memory, so it is closed when nobody has needed it for this long.
const IDLE: Duration = Duration::from_secs(120);
/// How many pieces the model reads before a search may come in between.
const TOGETHER: usize = 8;
/// How many are fetched from the database at once.
const FETCH: u32 = 64;
/// How many pieces each of the two searches finds, and how many are shown.
const EACH_FINDS: u32 = 30;
const SHOWN: usize = 8;
/// Longer names and questions are cut off.
const LONGEST: usize = 200;
const LONGEST_QUESTION: usize = 2000;

pub struct Library {
    documents: Arc<dyn Documents>,
    reader: Arc<dyn ReadFile>,
    model: Arc<dyn SearchModel>,
    /// One file at a time, because each may need a lot of memory.
    reading: Semaphore,
    /// The model, while it is needed. It does one thing at a time.
    open: Arc<tokio::sync::Mutex<Option<Box<dyn Embedder>>>>,
    /// Wakes up `read_along`.
    work: Notify,
    status: Mutex<Status>,
}

#[derive(Default)]
struct Status {
    /// How many bytes have been downloaded, while that goes on.
    so_far: Option<u64>,
    problem: Option<ModelProblem>,
}

impl Library {
    pub fn new(
        documents: Arc<dyn Documents>,
        reader: Arc<dyn ReadFile>,
        model: Arc<dyn SearchModel>,
    ) -> Library {
        Library {
            documents,
            reader,
            model,
            reading: Semaphore::new(1),
            open: Arc::default(),
            work: Notify::new(),
            status: Mutex::default(),
        }
    }

    /// Lets the model read every new piece, until the app closes.
    pub async fn read_along(self: Arc<Self>, closing: watch::Receiver<bool>) {
        let work = async {
            loop {
                if self.model.is_here() {
                    self.read_all().await;
                }
                if timeout(IDLE, self.work.notified()).await.is_err() {
                    *self.open.lock().await = None;
                    self.work.notified().await;
                }
            }
        };
        tokio::select! {
            () = work => {}
            () = closed(closing) => {}
        }
    }

    async fn read_all(&self) {
        loop {
            let name = self.model.name();
            let unread = match self.documents.unread_pieces(name, FETCH).await {
                Ok(unread) if unread.is_empty() => return,
                Ok(unread) => unread,
                Err(error) => return eprintln!("The search model found nothing to read: {error}"),
            };
            for some in unread.chunks(TOGETHER) {
                let texts: Vec<String> = some.iter().map(|unread| unread.text.clone()).collect();
                let Ok(read) = self.ask(move |model| model.passages(&texts)).await else {
                    return; // the screen shows why
                };
                let read = some.iter().zip(read).map(|(unread, numbers)| Meaning {
                    piece: unread.piece,
                    numbers,
                });
                let read: Vec<Meaning> = read.collect();
                if let Err(error) = self.documents.save_meanings(name, &read).await {
                    return eprintln!("What the search model has read could not be saved: {error}");
                }
            }
        }
    }

    /// Opens the model if it is closed. Its work goes to a thread of its own, because it takes long and
    /// would hold up everything else here.
    async fn ask<T: Send + 'static>(
        &self,
        question: impl FnOnce(&mut dyn Embedder) -> Result<T, ModelProblem> + Send + 'static,
    ) -> Result<T, ModelProblem> {
        let mut open = self.open.clone().lock_owned().await;
        let model = self.model.clone();
        let work = spawn_blocking(move || {
            if open.is_none() {
                *open = Some(model.open()?);
            }
            // It goes back only if this works, so that a broken one is opened anew.
            let mut opened = open.take().expect("it was opened a moment ago");
            let answer = question(&mut *opened)?;
            *open = Some(opened);
            Ok(answer)
        });
        let answer = work.await.unwrap_or_else(|crash| {
            Err(ModelProblem {
                message: "The search model could not be used.",
                details: crash.to_string(),
            })
        });
        let mut status = self.status.lock().unwrap();
        status.problem = answer.as_ref().err().cloned();
        if let Some(problem) = &status.problem {
            eprintln!("{problem}");
        }
        answer
    }

    async fn add(&self, name: String, request: Request) -> Result<DocumentView, Problem> {
        let format = Format::of(&name)?;
        let _others_wait = self.reading.acquire().await;
        // What the request says about its own length may be wrong, so this counts.
        let bytes = to_bytes(request.into_body(), MOST_FILE).await;
        let bytes = bytes.map_err(|_| Unreadable::TooLarge)?.to_vec();
        let mut hash = Sha256::new();
        hash.update([format as u8]);
        hash.update(&bytes);
        let sha256 = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();

        let pages = self.reader.read(&name, bytes).await?;
        let pieces = split(&pages).into_iter().map(|piece| NewPiece {
            page: piece.page,
            text: piece.text,
        });
        let new = NewDocument {
            id: Uuid::new_v4(),
            title: name.clone(),
            source: name.clone(),
            sha256,
            pieces: pieces.collect(),
            text: with_page_breaks(&pages),
        };
        let id = self.documents.add_document(&new).await?;
        self.work.notify_one();
        // The same file may have been saved under another name. The user sees the name they chose.
        Ok(DocumentView {
            name,
            ..self.document(id).await?
        })
    }

    async fn document(&self, id: Uuid) -> Result<DocumentView, StoreError> {
        let found = self.documents.document(id, self.model.name()).await?;
        Ok(DocumentView {
            id,
            name: found.title,
            pieces: found.pieces,
            read: found.read,
        })
    }

    /// The pieces that fit best, by words and by meaning (CTX-02).
    async fn search(&self, documents: &[Uuid], question: &str) -> Result<SearchView, StoreError> {
        let question = same_signs(&cut(question, LONGEST_QUESTION)).replace('\0', " ");
        if question.trim().is_empty() {
            return Ok(SearchView {
                pieces: Vec::new(),
                by_meaning: false,
            });
        }
        let words = self
            .documents
            .find_by_words(documents, &question, EACH_FINDS);
        let mut rankings = vec![words.await?];
        if self.model.is_here()
            && let Ok(numbers) = self.ask(move |model| model.question(&question)).await
        {
            let name = self.model.name();
            let near = self
                .documents
                .find_by_meaning(documents, name, &numbers, EACH_FINDS);
            rankings.push(near.await?);
            self.work.notify_one(); // counts again until the model is closed
        }
        let mut best = merge(&rankings);
        best.truncate(SHOWN);
        let pieces = self.documents.pieces(&best).await?.into_iter();
        Ok(SearchView {
            by_meaning: rankings.len() > 1,
            pieces: pieces
                .map(|piece| FoundPiece {
                    document: piece.document,
                    name: piece.title,
                    page: piece.page,
                    text: piece.text,
                })
                .collect(),
        })
    }

    async fn download(self: Arc<Self>, closing: watch::Receiver<bool>) {
        let so_far = |bytes| self.status.lock().unwrap().so_far = Some(bytes);
        let result = tokio::select! {
            result = self.model.download(&so_far) => result,
            () = closed(closing) => return,
        };
        let mut status = self.status.lock().unwrap();
        status.so_far = None;
        status.problem = result.err();
        self.work.notify_one();
    }
}

/// The start of a text, without half a letter at the end.
fn cut(text: &str, longest: usize) -> String {
    text[..text.floor_char_boundary(longest)].to_owned()
}

/// Page 3 comes after two page breaks, also if page 2 was empty.
fn with_page_breaks(pages: &[Page]) -> String {
    let mut text = String::new();
    let mut now = 1;
    for page in pages {
        while now < page.number.unwrap_or(1) {
            text.push('\u{c}');
            now += 1;
        }
        text.push_str(&page.text);
    }
    text
}

impl From<Unreadable> for Problem {
    fn from(why: Unreadable) -> Problem {
        let reason = match why {
            Unreadable::TooLarge => Reason::TooLarge,
            _ => Reason::Unreadable,
        };
        Problem::new(reason, &why.to_string())
    }
}

#[derive(Deserialize)]
pub struct Named {
    name: String,
}

pub async fn add_document(
    State(rooms): App,
    query: Result<Query<Named>, QueryRejection>,
    request: Request,
) -> Result<(StatusCode, Json<DocumentView>), Problem> {
    let Ok(Query(Named { name })) = query else {
        return Err(Problem::invalid());
    };
    // The end stays, because it says what kind of file it is.
    let name = one_line(&name.replace('\0', " "));
    let (start, end) = name.rsplit_once('.').ok_or(Unreadable::UnknownFormat)?;
    let name = format!("{}.{}", cut(start, LONGEST), cut(end, LONGEST));
    let added = rooms.library.add(name, request).await?;
    Ok((StatusCode::CREATED, Json(added)))
}

pub async fn read_document(
    State(rooms): App,
    ItemId(id): ItemId,
) -> Result<Json<DocumentView>, Problem> {
    Ok(Json(rooms.library.document(id).await?))
}

/// The user took it out of a conversation that has not begun. If another one uses it, it stays.
pub async fn drop_document(State(rooms): App, ItemId(id): ItemId) -> Done {
    rooms.library.documents.drop_document(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn search(
    State(rooms): App,
    Body(asked): Body<SearchRequest>,
) -> Result<Json<SearchView>, Problem> {
    let found = rooms.library.search(&asked.documents, &asked.question);
    Ok(Json(found.await?))
}

pub async fn read_model(State(rooms): App) -> Json<SearchModelView> {
    let library = &rooms.library;
    let status = library.status.lock().unwrap();
    Json(SearchModelView {
        is_here: library.model.is_here(),
        size: library.model.size(),
        so_far: status.so_far,
        problem: status
            .problem
            .as_ref()
            .map(|problem| problem.message.to_owned()),
    })
}

/// The user agreed to the download. If the model is there already, it is tried again.
pub async fn get_model(State(rooms): App) -> StatusCode {
    let library = &rooms.library;
    let mut status = library.status.lock().unwrap();
    if status.so_far.is_none() {
        status.problem = None;
        if library.model.is_here() {
            library.work.notify_one();
        } else {
            status.so_far = Some(0);
            tokio::spawn(library.clone().download(rooms.closing()));
        }
    }
    StatusCode::NO_CONTENT
}
