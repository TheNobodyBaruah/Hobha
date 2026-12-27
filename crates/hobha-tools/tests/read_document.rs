//! The first real tool. Written before the code.

mod common;

use std::sync::Arc;

use async_trait::async_trait;
use common::{Folder, granted};
use hobha_tools::{
    FileInfo, Output, Passage, READ_DOCUMENT, ReadDocument, Shelf, Tool, ToolError, Workspace,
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
        let found = passage(3, "Tea report.pdf", Some(3), "Tea is green.");
        Ok((words == "green").then_some(found).into_iter().collect())
    }
}

fn tool(workspace: Workspace) -> ReadDocument {
    let file = |name: &str, pages| FileInfo {
        name: name.into(),
        pages,
    };
    let files = vec![file("Tea report.pdf", Some(3)), file("notes.txt", None)];
    ReadDocument::new(files, Arc::new(Pretend), workspace)
}

fn nothing_written() -> Workspace {
    Workspace::new("/there/is/no/such/folder".into())
}

async fn call(input: Value) -> Result<Output, ToolError> {
    let tool = tool(nothing_written());
    tool.call(granted(READ_DOCUMENT, input)).await
}

/// Two links of one website can have the same name, because what comes after `?` is not in it.
#[tokio::test]
async fn tool_01_files_with_the_same_name_can_both_be_read() {
    let file = || FileInfo {
        name: "Tea report.pdf".into(),
        pages: None,
    };
    let files = vec![file(), file(), file()];
    let tool = ReadDocument::new(files, Arc::new(Pretend), nothing_written());
    let about = &tool.about().description;
    assert!(about.contains("\"Tea report.pdf (2)\"") && about.contains("\"Tea report.pdf (3)\""));
    for (name, text) in [
        ("Tea report.pdf", "Tea is old."),
        ("Tea report.pdf (2)", "Buy milk."),
    ] {
        let input = json!({ "file": name });
        let output = tool.call(granted(READ_DOCUMENT, input)).await.unwrap();
        assert!(output.text.contains(text), "{}", output.text);
    }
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
    let tool = ReadDocument::new(files.collect(), Arc::new(Pretend), nothing_written());
    assert!(tool.about().description.len() < 1000);
    assert!(tool.about().description.contains("more"));
}

#[tokio::test]
async fn tool_01_read_document_reads_what_agents_wrote() {
    let folder = Folder::new();
    let workspace = Workspace::new(folder.path("work"));
    let tool = tool(workspace.clone());
    let read = |input| common::call(&tool, input);
    workspace
        .write("plan.md", "First, buy green cups.")
        .unwrap();
    workspace.write("Notes.txt", "The agent's notes.").unwrap();

    let output = read(json!({ "file": "plan" })).await.unwrap();
    assert_eq!(
        output.text,
        "\"plan.md\", written by an agent:\n\nFirst, buy green cups."
    );
    // It can change, so an answer cannot point to a place in it.
    assert!(output.places.is_empty());
    // The user's file with the same name comes first.
    let output = read(json!({ "file": "notes.txt" })).await.unwrap();
    assert!(output.text.contains("Buy milk."), "{}", output.text);

    let output = read(json!({ "search": "green" })).await.unwrap();
    assert!(output.text.contains("[3] \"Tea report.pdf\", page 3"));
    assert!(output.text.contains("\"plan.md\", written by an agent:"));
    assert_eq!(output.places.len(), 1);

    let list = read(json!({})).await.unwrap().text;
    assert!(list.contains("Files written by agents: \"Notes.txt\"; \"plan.md\"."));
    // A model chose these names, so they do not stand among Hobha's own words.
    assert!(!tool.about().description.contains("plan.md"));
}

#[tokio::test]
async fn ctx_04_a_long_written_file_has_pages() {
    let folder = Folder::new();
    let workspace = Workspace::new(folder.path("work"));
    let tool = tool(workspace.clone());
    let lines: Vec<String> = (1..=2000).map(|n| format!("Line {n} is here.")).collect();
    workspace.write("long.txt", &lines.join("\n")).unwrap();
    let read = |page: u32| common::call(&tool, json!({ "file": "long.txt", "page": page }));
    let first = read(1).await.unwrap().text;
    assert!(
        first.starts_with("\"long.txt\", written by an agent, page 1 of 4:"),
        "{first}"
    );
    assert!(first.contains("Line 1 is") && !first.contains("Line 2000 "));
    let last = read(4).await.unwrap().text;
    assert!(last.ends_with("Line 2000 is here."));
    assert!(read(5).await.unwrap_err().to_string().contains("4 pages"));
}
