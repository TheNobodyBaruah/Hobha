//! What the page may do (SEC-07). If one of these fails, the page was given more: change the test only
//! together with the reason for it.

use serde_json::{Value, json};

fn read(file: &str) -> Value {
    serde_json::from_str(file).unwrap()
}

/// `connect` tells the page how to reach the local API. `export_conversation` takes only the number of a
/// conversation: Hobha itself writes the file, where the user says (HIST-07). `open_folder` takes the same, and
/// shows the folder with the files that agents wrote (TOOL-05). `open_video` and `show_video` take the number of a
/// recording, and Hobha knows where that is (REC-03). `videos_folder` only tells the user where new ones go, and
/// `choose_videos_folder` takes nothing from the page: the user chooses in a dialog (REC-02). The page never gets the `dialog`, `fs` and
/// `opener` permissions, with which it could choose what is written or opened.
#[test]
fn sec_07_the_page_may_ask_the_app_for_seven_things_only() {
    let capability = read(include_str!("../capabilities/main.json"));
    assert_eq!(
        capability["permissions"],
        json!([
            "allow-connect",
            "allow-export-conversation",
            "allow-open-folder",
            "allow-open-video",
            "allow-show-video",
            "allow-videos-folder",
            "allow-choose-videos-folder"
        ])
    );
    assert_eq!(capability["windows"], json!(["main"]));
    assert!(capability.get("remote").is_none(), "no other site may ask");

    let config = read(include_str!("../tauri.conf.json"));
    assert_eq!(config["app"]["security"]["capabilities"], json!(["main"]));
}

#[test]
fn sec_07_the_window_loads_only_what_is_in_the_app() {
    let config = read(include_str!("../tauri.conf.json"));
    assert_eq!(config["build"], json!({ "frontendDist": "../../ui/dist" }));

    let rules = config["app"]["security"]["csp"].as_str().unwrap();
    let rules: Vec<&str> = rules.split("; ").collect();
    let expected = [
        "default-src 'none'",
        "script-src 'self'",
        "style-src 'self'",
        "img-src 'self'",
        // 'self' is for the models of the creatures, which are files of the app (section 7.8).
        "connect-src 'self' ipc: http://ipc.localhost http://127.0.0.1:*",
        "base-uri 'none'",
        "form-action 'none'",
    ];
    assert_eq!(rules, expected);
}
