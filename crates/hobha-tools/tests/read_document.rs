//! The first real tool. Written before the code.

use std::sync::Arc;

use async_trait::async_trait;
use hobha_tools::{
    Answer, FileInfo, GrantPolicy, Mode, Output, Passage, READ_DOCUMENT, ReadDocument, Shelf, Tool,
    ToolError,
};
use serde_json::{Value, json};

/// Two files, one with pages and one without.
struct Pretend;

fn passage(number: u32, name: &str, page: Option<u32>, text: &str) -> Passage {
    Passage {
        number,
        name: name.into(),
        page,
        text: text.into(),
    }
}

#[async_trait]
impl Shelf for Pretend {
    async fn read(&self, file: usize, page: u32) -> Result<Vec<Passage>, String> {
        Ok(match (file, page) {
            (0, 1) => vec![passage(1, "Tea report.pdf", Some(1), "Tea is old.")],
            (0, 3) => vec![passage(3, "Tea report.pdf", Some(3), "Tea is green.")],
            (1, 1) => vec![passage(4, "notes.txt", None, "Buy milk.")],
            _ => Vec::new(),
        })
    }

    async fn search(&self, words: &str) -> Result<Vec<Passage>, String> {
        assert_eq!(words, "green");
        Ok(vec![passage(3, "Tea report.pdf", Some(3), "Tea is green.")])
    }
}

fn tool() -> ReadDocument {
    let file = |name: &str, pages| FileInfo {
        name: name.into(),
        pages,
    };
    let files = vec![file("Tea report.pdf", Some(3)), file("notes.txt", None)];
    ReadDocument::new(files, Arc::new(Pretend))
}

async fn call(input: Value) -> Result<Output, ToolError> {
    let mut policy = GrantPolicy::default();
    policy.set(1_u8, READ_DOCUMENT, Mode::Allow);
    let Answer::Granted(granted) = policy.check(&1, READ_DOCUMENT, input) else {
        panic!("it is allowed");
    };
    tool().call(granted).await
}

#[tokio::test]
async fn tool_01_read_document_reads_a_page() {
    let output = call(json!({ "file": "Tea report.pdf", "page": 3 }))
        .await
        .unwrap();
    assert_eq!(
        output.text,
        "\"Tea report.pdf\" has 3 pages.\n\n[3] \"Tea report.pdf\", page 3:\nTea is green."
    );
    assert_eq!(output.places.len(), 1);
    assert_eq!(
        (output.places[0].number, output.places[0].page),
        (3, Some(3))
    );
}

/// Small models do not always write what the description asks for.
#[tokio::test]
async fn tool_01_read_document_understands_small_mistakes() {
    for input in [
        json!({ "file": "tea report.PDF", "page": "3" }),
        json!({ "file": "report", "page": 3.0, "search": "" }),
        json!({ "file": "Tea report.pdf", "page": 3, "search": null, "extra": true }),
    ] {
        let output = call(input.clone()).await.unwrap();
        assert!(output.text.contains("Tea is green."), "{input}");
    }
    let output = call(json!({ "file": "Tea report.pdf" })).await.unwrap();
    assert!(
        output.text.contains("Tea is old."),
        "it begins with the first page"
    );
    // A guessed page of a file without pages. Llama 3.2 does this all the time.
    for page in [1, 2] {
        let output = call(json!({ "file": "notes.txt", "page": page }))
            .await
            .unwrap();
        assert_eq!(
            output.text,
            "\"notes.txt\" has no pages. This is its text:\n\n[4] \"notes.txt\":\nBuy milk."
        );
    }
}

#[tokio::test]
async fn tool_01_read_document_searches() {
    let output = call(json!({ "search": "green" })).await.unwrap();
    assert_eq!(
        output.text,
        "[3] \"Tea report.pdf\", page 3:\nTea is green."
    );
}

#[tokio::test]
async fn tool_01_read_document_says_what_there_is() {
    let output = call(json!({})).await.unwrap();
    assert!(output.text.contains("\"Tea report.pdf\", 3 pages"));
    assert!(output.text.contains("\"notes.txt\", no pages"));
    for input in [
        json!({ "file": "../../secret.txt" }),
        json!({ "file": "Tea report.pdf", "page": 9 }),
        json!({ "file": "e" }), // fits to both
    ] {
        let error = call(input.clone()).await.unwrap_err();
        assert!(matches!(error, ToolError::Failed(_)), "{input}");
        assert!(error.to_string().contains("Tea report.pdf"), "{error}");
    }
}

/// The description is sent with every request, so twenty long names must not fill it.
#[test]
fn ctx_04_the_description_stays_short() {
    let files = (0..20).map(|n| FileInfo {
        name: format!("{} {n}.pdf", "long name ".repeat(15)),
        pages: Some(1000),
    });
    let tool = ReadDocument::new(files.collect(), Arc::new(Pretend));
    assert!(tool.about().description.len() < 1000);
    assert!(tool.about().description.contains("more"));
}
