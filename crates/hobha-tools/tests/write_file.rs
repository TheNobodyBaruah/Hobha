//! `write_file` (TOOL-05).

mod common;

use common::{Folder, call};
use hobha_tools::{Mode, Tool, ToolError, UsersFiles, Workspace, WriteFile};
use serde_json::json;

fn tool(folder: &Folder) -> (WriteFile, Workspace) {
    let workspace = Workspace::new(folder.path("work"));
    let users = vec!["Report.md".to_owned()];
    (
        WriteFile::new(workspace.clone(), UsersFiles::new(&users)),
        workspace,
    )
}

#[test]
fn tool_03_write_file_is_dangerous_and_denied_at_first() {
    let about = WriteFile::describe();
    assert!(about.dangerous);
    assert_eq!(about.usual, Mode::Deny);
}

#[tokio::test]
async fn tool_05_write_file_writes_and_says_what_it_did() {
    let folder = Folder::new();
    let (tool, workspace) = tool(&folder);
    let new = call(&tool, json!({ "file": "plan.md", "text": "Tea.\n" }));
    assert_eq!(new.await.unwrap().text, "Saved as \"plan.md\".");
    let again = call(&tool, json!({ "file": " ./plan.md", "text": "Coffee.\0" }));
    let said = again.await.unwrap().text;
    assert_eq!(
        said,
        "Saved as \"plan.md\". It replaced the file that was there."
    );
    assert_eq!(workspace.read("plan.md").unwrap(), "Coffee.");
}

#[tokio::test]
async fn sec_05_write_file_says_why_it_refuses() {
    let folder = Folder::new();
    let (tool, workspace) = tool(&folder);
    let refused = |input| {
        let tool = &tool;
        async move {
            match call(tool, input).await {
                Err(ToolError::Failed(why) | ToolError::BadInput(why)) => why,
                other => panic!("{other:?}"),
            }
        }
    };
    let why = refused(json!({ "file": "../plan.md", "text": "" })).await;
    assert!(why.contains("without folders"), "{why}");
    let why = refused(json!({ "file": "run.bat", "text": "" })).await;
    assert!(why.contains(".txt"), "{why}");
    // Nobody could tell the two apart.
    let why = refused(json!({ "file": "report.MD", "text": "" })).await;
    assert!(why.contains("user"), "{why}");
    refused(json!({ "file": "plan.md" })).await;
    assert_eq!(workspace.files(), Vec::<String>::new());
    assert!(tool.about().description.len() < 500);
}
