//! The screen's TypeScript types are written from the Rust types.

use std::path::Path;

use hobha_domain::Setting;
use hobha_server::*;
use hobha_store::{ModelChoice, SavedAgent};
use ts_rs::{Config, TS};

/// Writes `ui/src/generated`. On GitHub, a later step checks that the committed files are the same.
#[test]
fn prd_10_the_typescript_types_are_written() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/generated");
    // JSON has only one kind of number, and reading it never gives TypeScript's `bigint`.
    let config = Config::new().with_large_int("number").with_out_dir(folder);
    // Each one brings along the types it uses.
    NewSessionRequest::export_all(&config).unwrap();
    ProviderRequest::export_all(&config).unwrap();
    ProviderView::export_all(&config).unwrap();
    SavedAgentRequest::export_all(&config).unwrap();
    SavedAgent::export_all(&config).unwrap();
    ThinkingView::export_all(&config).unwrap();
    PromptPreview::export_all(&config).unwrap();
    SayRequest::export_all(&config).unwrap();
    PickRequest::export_all(&config).unwrap();
    ShotRequest::export_all(&config).unwrap();
    SkipRequest::export_all(&config).unwrap();
    AftertalkRequest::export_all(&config).unwrap();
    Setting::export_all(&config).unwrap();
    ModelChoice::export_all(&config).unwrap();
    AppChoices::export_all(&config).unwrap();
    LibraryPage::export_all(&config).unwrap();
    Update::export_all(&config).unwrap();
    DocumentView::export_all(&config).unwrap();
    SearchRequest::export_all(&config).unwrap();
    SearchView::export_all(&config).unwrap();
    SearchModelView::export_all(&config).unwrap();
    VoicesView::export_all(&config).unwrap();
    SampleRequest::export_all(&config).unwrap();
    LinkRequest::export_all(&config).unwrap();
    WebSearchRequest::export_all(&config).unwrap();
    WebSearchView::export_all(&config).unwrap();
    SandboxView::export_all(&config).unwrap();
    ToolView::export_all(&config).unwrap();
    McpServerView::export_all(&config).unwrap();
    McpServerRequest::export_all(&config).unwrap();
    ConfirmRequest::export_all(&config).unwrap();
    McpToolsRequest::export_all(&config).unwrap();
    HttpToolView::export_all(&config).unwrap();
    HttpToolRequest::export_all(&config).unwrap();
    GrantRequest::export_all(&config).unwrap();
    ApprovalRequest::export_all(&config).unwrap();
    RecorderView::export_all(&config).unwrap();
    RecordRequest::export_all(&config).unwrap();
    Covered::export_all(&config).unwrap();
    UncoverRequest::export_all(&config).unwrap();
    Held::export_all(&config).unwrap();
    ComeBackRequest::export_all(&config).unwrap();
    StreamView::export_all(&config).unwrap();
    GoLiveRequest::export_all(&config).unwrap();
    StreamRequest::export_all(&config).unwrap();
    Problem::export_all(&config).unwrap();
}
