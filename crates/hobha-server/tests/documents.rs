//! Files, and the search in them (CONV-03, CTX-01, CTX-02). The first tests are about security (PRD
//! section 11), and were written before the code.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::*;
use hobha_ingest::{MOST_FILE, Page, ReadFile, Unreadable};
use hobha_server::*;
use hobha_testkit::{MemoryStore, PretendModel};
use reqwest::{Method, Response, StatusCode};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

/// A server that keeps everything in one store.
async fn start(model: PretendModel) -> (Api, Arc<MemoryStore>, Arc<PretendModel>) {
    start_with(model, Arc::new(ReadsHere)).await
}

async fn start_with(
    model: PretendModel,
    reader: Arc<dyn ReadFile>,
) -> (Api, Arc<MemoryStore>, Arc<PretendModel>) {
    let (store, model) = (Arc::new(MemoryStore::default()), Arc::new(model));
    let mocks = Mocks {
        reply: says("Tea"),
        times: 100,
    };
    let options = Options {
        documents: store.clone(),
        model: model.clone(),
        reader,
        ..options(store.clone(), Arc::new(mocks))
    };
    (Api::start(options).await, store, model)
}

async fn send(api: &Api, name: &str, content: impl Into<reqwest::Body>) -> Response {
    let request = api.request(Method::POST, "/api/documents");
    let request = request.query(&[("name", name)]).body(content);
    request.send().await.unwrap()
}

async fn add(api: &Api, name: &str, content: &str) -> DocumentView {
    let response = send(api, name, content.to_owned()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    response.json().await.unwrap()
}

async fn search(api: &Api, documents: &[Uuid], question: &str) -> SearchView {
    let asked = json!({ "documents": documents, "question": question });
    let response = api.post("/api/documents/search", asked).await;
    assert_eq!(response.status(), StatusCode::OK);
    response.json().await.unwrap()
}

async fn model(api: &Api) -> SearchModelView {
    api.get("/api/search-model").await.json().await.unwrap()
}

async fn document(api: &Api, id: Uuid) -> DocumentView {
    let response = api.get(&format!("/api/documents/{id}")).await;
    assert_eq!(response.status(), StatusCode::OK);
    response.json().await.unwrap()
}

/// Until the search model has read all of it.
async fn read_through(api: &Api, id: Uuid) {
    let reading = async {
        loop {
            let now = document(api, id).await;
            if now.read == now.pieces {
                return;
            }
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(10), reading).await.unwrap();
}

fn with_documents(documents: &[Uuid]) -> Value {
    let mut new = new_session(&["Sam", "Riya"]);
    new["documents"] = json!(documents);
    new
}

#[tokio::test]
async fn sec_a_file_that_is_too_large_is_refused() {
    let (api, ..) = start(PretendModel::default()).await;
    let refused = send(&api, "large.txt", vec![b'a'; MOST_FILE + 1]).await;
    let problem = problem(refused, StatusCode::PAYLOAD_TOO_LARGE).await;
    assert_eq!(problem.reason, Reason::TooLarge);
    assert!(problem.message.contains("50 MB"), "{}", problem.message);
    // The other addresses keep their small limit.
    let long = json!({ "documents": [], "question": "a".repeat(3_000_000) });
    let refused = api.post("/api/documents/search", long).await;
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
}

/// The name is only shown. It never says where something is written or read.
#[tokio::test]
async fn sec_a_name_is_only_a_name() {
    let (api, ..) = start(PretendModel::default()).await;
    for (name, shown) in [
        ("../../etc/passwd.txt", "../../etc/passwd.txt"),
        ("two\nlines\0.txt", "two lines .txt"),
        (
            "<img src=x onerror=alert(1)>.md",
            "<img src=x onerror=alert(1)>.md",
        ),
    ] {
        assert_eq!(add(&api, name, shown).await.name, shown);
    }
    let long = format!("{}.txt", "চাহ".repeat(500));
    let shown = add(&api, &long, "long").await.name;
    assert!(shown.len() < 800 && shown.starts_with("চাহ"), "{shown}");
    for (name, reason) in [("photo.png", Reason::Unreadable), ("", Reason::Unreadable)] {
        let problem = problem(send(&api, name, "x").await, StatusCode::CONFLICT).await;
        assert_eq!(problem.reason, reason);
    }
    let no_name = api.request(Method::POST, "/api/documents").body("x");
    assert_eq!(
        no_name.send().await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );
}

/// Files are read one after another, so many large ones at once do not fill the memory.
#[tokio::test]
async fn sec_files_are_read_one_after_another() {
    #[derive(Default)]
    struct Slow {
        now: AtomicUsize,
        most: AtomicUsize,
    }
    #[async_trait::async_trait]
    impl ReadFile for Slow {
        async fn read(&self, _: &str, _: Vec<u8>) -> Result<Vec<Page>, Unreadable> {
            let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(now, Ordering::SeqCst);
            sleep(Duration::from_millis(50)).await;
            self.now.fetch_sub(1, Ordering::SeqCst);
            Err(Unreadable::Damaged)
        }
    }
    let reader = Arc::new(Slow::default());
    let (api, ..) = start_with(PretendModel::default(), reader.clone()).await;
    let sent = ["a.pdf", "b.pdf", "c.pdf"].map(|name| send(&api, name, name));
    for refused in futures::future::join_all(sent).await {
        let problem = problem(refused, StatusCode::CONFLICT).await;
        assert!(problem.message.contains("damaged"), "{}", problem.message);
    }
    assert_eq!(reader.most.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn sec_a_hand_made_request_cannot_have_too_many_files() {
    let (api, ..) = start(PretendModel::default()).await;
    let mut documents = Vec::new();
    for n in 0..21 {
        documents.push(add(&api, "a.txt", &format!("Text {n}")).await.id);
    }
    let refused = api.post("/api/sessions", with_documents(&documents)).await;
    let problem = problem(refused, StatusCode::CONFLICT).await;
    assert!(
        problem.message.contains("at most 20"),
        "{}",
        problem.message
    );
    api.create(with_documents(&documents[..20])).await;
    // The same one twice is no mistake.
    api.create(with_documents(&[documents[0], documents[0]]))
        .await;
}

#[tokio::test]
async fn conv_03_a_file_belongs_to_the_conversations_that_use_it() {
    let (api, ..) = start(PretendModel::default()).await;
    let tea = add(&api, "tea.md", "# Tea\n\nAssam is strong.").await;
    assert_eq!((tea.name.as_str(), tea.pieces, tea.read), ("tea.md", 1, 0));
    // The same file under another name is not saved again.
    let copy = add(&api, "copy.md", "# Tea\n\nAssam is strong.").await;
    assert_eq!((copy.id, copy.name.as_str()), (tea.id, "copy.md"));
    // But as another kind of file it is read in another way.
    assert_ne!(
        add(&api, "tea.html", "# Tea\n\nAssam is strong.").await.id,
        tea.id
    );

    let id = api.create(with_documents(&[tea.id])).await.id;
    let address = format!("/api/documents/{}", tea.id);
    let forget = async || {
        let sent = api.request(Method::DELETE, &address).send().await.unwrap();
        assert_eq!(sent.status(), StatusCode::NO_CONTENT);
    };
    forget().await;
    document(&api, tea.id).await; // still there, because the conversation needs it
    let sent = api.request(Method::DELETE, &path(id, "")).send().await;
    assert_eq!(sent.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(api.get(&address).await.status(), StatusCode::NOT_FOUND);
    forget().await; // twice is no mistake

    let refused = api.post("/api/sessions", with_documents(&[tea.id])).await;
    let problem = problem(refused, StatusCode::CONFLICT).await;
    assert_eq!(problem.reason, Reason::UnknownDocument);
}

/// Files that were added to a conversation which never began.
#[tokio::test]
async fn conv_03_forgotten_files_go_away_at_the_next_start() {
    let (api, store, _) = start(PretendModel::default()).await;
    let tea = add(&api, "tea.txt", "Tea.").await;
    let used = add(&api, "used.txt", "Used.").await;
    api.create(with_documents(&[used.id])).await;
    api.server.shutdown().await;
    let mocks = Mocks {
        reply: says("Tea"),
        times: 1,
    };
    let options = Options {
        documents: store.clone(),
        ..options(store.clone(), Arc::new(mocks))
    };
    let again = Api::start(options).await;
    let missing = again.get(&format!("/api/documents/{}", tea.id)).await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    document(&again, used.id).await;
}

#[tokio::test]
async fn conv_03_pages_keep_their_numbers() {
    struct Pages;
    #[async_trait::async_trait]
    impl ReadFile for Pages {
        async fn read(&self, _: &str, _: Vec<u8>) -> Result<Vec<Page>, Unreadable> {
            let page = |number, text: &str| Page {
                number: Some(number),
                text: text.into(),
            };
            Ok(vec![page(2, "Tea grows in Assam."), page(5, "Coffee.")])
        }
    }
    let (api, ..) = start_with(PretendModel::default(), Arc::new(Pages)).await;
    let book = add(&api, "book.pdf", "").await;
    let found = search(&api, &[book.id], "assam").await;
    assert_eq!(found.pieces[0].page, Some(2));
    assert_eq!(found.pieces[0].name, "book.pdf");
}

#[tokio::test]
async fn ctx_02_words_work_without_the_model_and_meaning_with_it() {
    let (api, _, pretend) = start(PretendModel::default()).await;
    let house = add(&api, "house.txt", "Your hund may stay.").await;
    let other = add(&api, "other.txt", "A dog.").await;
    let found = search(&api, &[house.id], "Is my DOG welcome?").await;
    assert!(!found.by_meaning && found.pieces.is_empty());
    assert_eq!(search(&api, &[house.id], "may I?").await.pieces.len(), 1);

    let before = model(&api).await;
    assert_eq!(
        (before.is_here, before.size, before.so_far),
        (false, 100, None)
    );
    // Nothing is downloaded before the user agrees.
    assert!(!pretend.is_here.load(Ordering::Relaxed));
    api.done("/api/search-model", json!(null)).await;
    api.done("/api/search-model", json!(null)).await; // twice is no mistake
    assert!(model(&api).await.so_far.is_some());
    read_through(&api, house.id).await;
    let after = model(&api).await;
    assert_eq!(
        (after.is_here, after.so_far, after.problem),
        (true, None, None)
    );

    let found = search(&api, &[house.id], "Is my DOG welcome?").await;
    assert!(found.by_meaning);
    assert_eq!(found.pieces[0].text, "Your hund may stay.");
    assert!(found.pieces.iter().all(|piece| piece.name != other.name));
    assert_eq!(pretend.opened.load(Ordering::Relaxed), 1);
    let nothing = search(&api, &[house.id], " \0 ").await;
    assert!(nothing.pieces.is_empty());
}

#[tokio::test]
async fn ctx_01_a_new_file_is_read_by_the_model_in_the_background() {
    let (api, ..) = start(PretendModel::here()).await;
    let long = "Pets are welcome here. ".repeat(3000);
    let long = add(&api, "long.txt", &long).await;
    assert!(long.pieces > 50, "{}", long.pieces);
    read_through(&api, long.id).await;
}

#[tokio::test]
async fn ctx_02_after_a_crash_the_model_is_opened_anew() {
    let (api, _, pretend) = start(PretendModel::here()).await;
    let house = add(&api, "house.txt", "Your hund may stay.").await;
    read_through(&api, house.id).await;
    pretend.crashes_once.store(true, Ordering::Relaxed);
    let found = search(&api, &[house.id], "May a dog stay?").await;
    assert!(!found.by_meaning);
    assert_eq!(found.pieces.len(), 1);
    assert!(search(&api, &[house.id], "dog").await.by_meaning);
    assert_eq!(pretend.opened.load(Ordering::Relaxed), 2);
    assert_eq!(model(&api).await.problem, None);
}

#[tokio::test]
async fn ctx_02_letters_are_found_however_they_were_saved() {
    let (api, ..) = start(PretendModel::default()).await;
    let house = add(
        &api,
        "house.txt",
        "Sie o\u{308}ffnen das \u{fb01}nstere Haus.",
    )
    .await;
    for question in ["öffnen", "o\u{308}ffnen", "finstere", "\u{fb01}nstere"] {
        let found = search(&api, &[house.id], question).await;
        assert_eq!(found.pieces.len(), 1, "{question}");
    }
}

#[tokio::test]
async fn ctx_02_a_broken_model_leaves_the_search_for_words() {
    let pretend = PretendModel::default();
    pretend.is_broken.store(true, Ordering::Relaxed);
    let (api, _, pretend) = start(pretend).await;
    let tea = add(&api, "tea.txt", "Tea is warm.").await;
    let told = async || {
        let wait = async {
            loop {
                if let Some(problem) = model(&api).await.problem {
                    return problem;
                }
                sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(Duration::from_secs(10), wait).await.unwrap()
    };
    // First the download fails, and then the model that is there.
    api.done("/api/search-model", json!(null)).await;
    assert_eq!(told().await, "The pretend model is broken.");
    pretend.is_here.store(true, Ordering::Relaxed);
    let found = search(&api, &[tea.id], "warm").await;
    assert!(!found.by_meaning);
    assert_eq!(found.pieces.len(), 1);
    // After a repair, pressing the button again is enough.
    pretend.is_broken.store(false, Ordering::Relaxed);
    api.done("/api/search-model", json!(null)).await;
    read_through(&api, tea.id).await;
    assert_eq!(model(&api).await.problem, None);
}
