//! Files the user adds, and the search in them (CONV-03, CTX-01, CTX-02).
//!
//! A file is read as soon as it is chosen, and belongs to a conversation once that is created. The search
//! model then reads its pieces in the background. Until it is done, or without it, words still work.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::Json;
use axum::body::to_bytes;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, Request, State};
use axum::http::StatusCode;
use hobha_context::{Embedder, ModelProblem, Place, SearchModel, merge};
use hobha_domain::{Seq, SessionId, Source, one_line};
use hobha_ingest::{Format, MOST_FILE, Page, ReadFile, Unreadable, same_signs, split};
use hobha_orchestrator::Files;
use hobha_store::{
    Documents, Meaning, MessagePiece, NewDocument, NewPiece, Outline, Piece, SearchIn, StoreError,
};
use hobha_tools::{Download, FileInfo, Kind, Passage};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::{Notify, Semaphore, watch};
use tokio::task::spawn_blocking;
use tokio::time::{sleep, timeout};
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
/// How many an agent gets, if it has room for them.
const MOST_PLACES: usize = 24;
/// How many a search with `read_document` gives, so that they fit into what is kept free for tools.
const FOR_A_TOOL: usize = 6;
/// How long the search model may take to understand a question.
const MEANING: Duration = Duration::from_secs(5);
/// How long an agent waits until the model has read what was said last, and how often it looks. After that,
/// words have to do.
const READ_LAST: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// No text has more than this in one token on average, so a longer one certainly does not fit.
const BYTES_IN_A_TOKEN: u64 = 8;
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
        let sha256 = hash(format, &bytes);
        let pages = self.reader.read(&name, bytes).await?;
        self.keep(name.clone(), name, sha256, &pages).await
    }

    /// A web page that was read with `read_page`.
    pub async fn add_page(
        &self,
        name: String,
        page: Download,
        text: &[Page],
    ) -> Result<DocumentView, Problem> {
        let sha256 = hash(format(page.kind).0, &page.bytes);
        let name = cut(&name, LONGEST);
        self.keep(name, page.address, sha256, text).await
    }

    /// The text of a web page. The error is for the user, or for a model.
    pub async fn read_page(&self, kind: Kind, bytes: Vec<u8>) -> Result<Vec<Page>, String> {
        let _others_wait = self.reading.acquire().await;
        let pages = self.reader.read(format(kind).1, bytes).await;
        pages.map_err(|why| match (kind, why) {
            (Kind::Html, Unreadable::NoText) => {
                "This page has no text of its own. Some pages show it only in a browser.".into()
            }
            _ => why.to_string(),
        })
    }

    async fn keep(
        &self,
        name: String,
        source: String,
        sha256: String,
        pages: &[Page],
    ) -> Result<DocumentView, Problem> {
        let pieces = split(pages).into_iter().map(|piece| NewPiece {
            page: piece.page,
            text: piece.text,
        });
        let new = NewDocument {
            id: Uuid::new_v4(),
            title: name.clone(),
            source,
            sha256,
            pieces: pieces.collect(),
            text: with_page_breaks(pages),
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

    /// The pieces of files that fit best, and whether the meaning counted.
    async fn best(
        &self,
        documents: &[Uuid],
        question: &str,
        most: usize,
    ) -> Result<(Vec<Piece>, bool), StoreError> {
        let within = SearchIn::Documents(documents);
        let (best, by_meaning) = self.best_in(within, question, most).await?;
        Ok((self.documents.pieces(&best).await?, by_meaning))
    }

    /// What was said about something in this conversation, the best first. `said` are all messages, and only
    /// those in `heard` are searched.
    pub async fn recall(
        &self,
        session: SessionId,
        said: &[(Seq, String)],
        heard: &[Seq],
        words: &str,
    ) -> Result<Vec<MessagePiece>, StoreError> {
        let last = self.documents.last_remembered(session).await?;
        let new = said.iter().filter(|(seq, _)| Some(*seq) > last);
        let new = new.map(|(seq, text)| {
            let text = same_signs(text);
            let pieces = split(&[Page { number: None, text }]);
            (*seq, pieces.into_iter().map(|piece| piece.text).collect())
        });
        let new: Vec<(Seq, Vec<String>)> = new.collect();
        if !new.is_empty() {
            self.documents.remember(session, &new).await?;
        }
        if self.model.is_here() {
            self.work.notify_one();
            let _ = timeout(READ_LAST, self.everything_is_read()).await;
        }
        let within = SearchIn::Messages(session, heard);
        let (best, _) = self.best_in(within, words, FOR_A_TOOL).await?;
        self.documents.message_pieces(&best).await
    }

    /// Waits for `read_along`. If the model does not work, waiting is of no use.
    async fn everything_is_read(&self) -> Result<(), StoreError> {
        while self.status.lock().unwrap().problem.is_none() {
            let unread = self.documents.unread_pieces(self.model.name(), 1).await?;
            if unread.is_empty() {
                break;
            }
            sleep(LOOK_AGAIN).await;
        }
        Ok(())
    }

    /// The pieces that fit best, by words and by meaning (CTX-02), and whether the meaning counted.
    async fn best_in(
        &self,
        within: SearchIn<'_>,
        question: &str,
        most: usize,
    ) -> Result<(Vec<Uuid>, bool), StoreError> {
        let question = same_signs(&cut(question, LONGEST_QUESTION)).replace('\0', " ");
        if question.trim().is_empty() {
            return Ok((Vec::new(), false));
        }
        let words = self.documents.find_by_words(within, &question, EACH_FINDS);
        let mut rankings = vec![words.await?];
        if self.model.is_here()
            // The model may be busy with a new file. Nobody should wait for that.
            && let Ok(Ok(numbers)) =
                timeout(MEANING, self.ask(move |model| model.question(&question))).await
        {
            let name = self.model.name();
            let near = self
                .documents
                .find_by_meaning(within, name, &numbers, EACH_FINDS);
            rankings.push(near.await?);
            self.work.notify_one(); // counts again until the model is closed
        }
        let mut best = merge(&rankings);
        best.truncate(most);
        Ok((best, rankings.len() > 1))
    }

    async fn search(&self, documents: &[Uuid], question: &str) -> Result<SearchView, StoreError> {
        let (pieces, by_meaning) = self.best(documents, question, SHOWN).await?;
        Ok(SearchView {
            by_meaning,
            pieces: pieces
                .into_iter()
                .map(|piece| FoundPiece {
                    document: piece.document,
                    name: piece.title,
                    page: piece.page,
                    text: piece.text,
                })
                .collect(),
        })
    }

    async fn whole_files(
        &self,
        documents: &[Uuid],
        most: u64,
    ) -> Result<Option<Vec<Place>>, StoreError> {
        let outlines = self.documents.outlines(documents).await?;
        let size: u64 = outlines.iter().map(|outline| outline.size).sum();
        if size > most * BYTES_IN_A_TOKEN {
            return Ok(None);
        }
        let mut places = Vec::new();
        for (first, outline) in numbered(&outlines) {
            let text = self.documents.whole_text(outline.document).await?;
            if outline.last_page.is_none() {
                places.push(place(first, outline, None, text));
                continue;
            }
            for (page, text) in (1..).zip(text.split('\u{c}')) {
                if !text.trim().is_empty() {
                    places.push(place(first, outline, Some(page), text.to_owned()));
                }
            }
        }
        Ok(Some(places))
    }

    async fn places(
        &self,
        documents: &[Uuid],
        question: &str,
        most: usize,
    ) -> Result<Vec<Place>, StoreError> {
        let outlines = self.documents.outlines(documents).await?;
        let (pieces, _) = self.best(documents, question, most).await?;
        let numbered = numbered(&outlines);
        let places = pieces.into_iter().filter_map(|piece| {
            let mut all = numbered.iter();
            let (first, outline) = all.find(|(_, one)| one.document == piece.document)?;
            Some(place(*first, outline, piece.page, piece.text))
        });
        Ok(places.collect())
    }

    /// In the same order as `documents`. One that was deleted meanwhile is missing.
    pub async fn files(&self, documents: &[Uuid]) -> Result<Vec<FileInfo>, StoreError> {
        let outlines = self.documents.outlines(documents).await?;
        let files = outlines.into_iter().map(|outline| FileInfo {
            name: outline.title,
            pages: outline.last_page,
        });
        Ok(files.collect())
    }

    /// One page of one of these files, or nothing if there is no text on it.
    pub async fn page(
        &self,
        documents: &[Uuid],
        file: usize,
        page: u32,
    ) -> Result<Vec<Passage>, StoreError> {
        let outlines = self.documents.outlines(documents).await?;
        let numbered = numbered(&outlines);
        let Some((first, outline)) = numbered.get(file) else {
            return Ok(Vec::new());
        };
        let text = self.documents.whole_text(outline.document).await?;
        let has_pages = outline.last_page.is_some();
        let wanted = page.saturating_sub(1) as usize;
        let text = if has_pages {
            text.split('\u{c}').nth(wanted)
        } else {
            (wanted == 0).then_some(text.as_str())
        };
        let text = text.filter(|text| !text.trim().is_empty());
        let found = text.map(|text| {
            let page = has_pages.then_some(page);
            passage(place(*first, outline, page, text.to_owned()))
        });
        Ok(found.into_iter().collect())
    }

    /// The pieces of these files that fit best, the best first.
    pub async fn passages(
        &self,
        documents: &[Uuid],
        words: &str,
    ) -> Result<Vec<Passage>, StoreError> {
        let places = self.places(documents, words, FOR_A_TOOL).await?;
        Ok(places.into_iter().map(passage).collect())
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

/// If the files cannot be read now, the agents go on without them. They are told that nothing was found.
#[async_trait]
impl Files for Library {
    async fn whole(&self, documents: &[Uuid], most: u64) -> Option<Vec<Place>> {
        self.whole_files(documents, most)
            .await
            .unwrap_or_else(|error| {
                eprintln!("The files of a conversation cannot be read: {error}");
                None
            })
    }

    async fn find(&self, documents: &[Uuid], question: &str) -> Vec<Place> {
        self.places(documents, question, MOST_PLACES)
            .await
            .unwrap_or_else(|error| {
                eprintln!("The files of a conversation cannot be searched: {error}");
                Vec::new()
            })
    }
}

/// Each document with the number of its first page. A page keeps its number during the whole conversation,
/// because the files of a conversation never change.
fn numbered(outlines: &[Outline]) -> Vec<(u32, &Outline)> {
    let mut next = 1;
    let number = |outline: &'_ Outline| {
        let first = next;
        next += outline.last_page.unwrap_or(1).max(1);
        first
    };
    let first: Vec<u32> = outlines.iter().map(number).collect();
    first.into_iter().zip(outlines).collect()
}

fn place(first: u32, outline: &Outline, page: Option<u32>, text: String) -> Place {
    Place {
        source: Source {
            number: first + page.map_or(0, |page| page.saturating_sub(1)),
            name: outline.title.clone(),
            page,
        },
        text,
    }
}

fn passage(place: Place) -> Passage {
    Passage {
        number: place.source.number,
        name: place.source.name,
        page: place.source.page,
        text: place.text,
    }
}

fn hash(format: Format, bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update([format as u8]);
    hash.update(bytes);
    let numbers = hash.finalize();
    numbers.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What a web page is, and a name from which the reader can tell.
fn format(kind: Kind) -> (Format, &'static str) {
    match kind {
        Kind::Html => (Format::Html, "page.html"),
        Kind::Pdf => (Format::Pdf, "page.pdf"),
        Kind::Text => (Format::Text, "page.txt"),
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
