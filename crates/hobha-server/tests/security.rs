//! SEC-01 and SEC-02: who may use the local API. Written before the guard.

mod common;

use common::*;
use reqwest::header::{HOST, HeaderMap, ORIGIN};
use reqwest::{Client, Method, StatusCode};
use serde_json::json;

use hobha_server::Reason;

/// Addresses that exist and some that do not, so that a stranger cannot find out which is which.
const PATHS: [&str; 18] = [
    "/",
    "/api/settings",
    "/api/sessions",
    "/api/sessions/00000000-0000-0000-0000-000000000001",
    "/api/sessions/00000000-0000-0000-0000-000000000001/events",
    "/api/sessions/00000000-0000-0000-0000-000000000001/aftertalks",
    "/api/sessions/00000000-0000-0000-0000-000000000001/read-on",
    "/api/sessions/00000000-0000-0000-0000-000000000001/model",
    "/api/sessions/00000000-0000-0000-0000-000000000001/shot",
    "/api/documents",
    "/api/documents/00000000-0000-0000-0000-000000000001",
    "/api/documents/search",
    "/api/search-model",
    "/api/voices",
    "/api/voices/sample",
    "/api/sandbox",
    "/api/sandbox/image",
    "/nothing/here",
];

#[tokio::test]
async fn sec_02_every_request_needs_the_token() {
    let (api, _) = Api::new(says("Tea")).await;
    let token = api.server.token().expose().to_owned();
    let almost = format!("Bearer {}x", &token[..token.len() - 1]);
    let longer = format!("Bearer {token}0");
    let basic = format!("Basic {token}");
    for path in PATHS {
        let address = format!("{}{path}", api.server.address());
        let without = [
            None,
            Some(""),
            Some("Bearer "),
            Some(&almost),
            Some(&longer),
        ];
        for header in without.into_iter().chain([Some(&*token), Some(&*basic)]) {
            for method in [Method::GET, Method::POST, Method::DELETE, Method::OPTIONS] {
                let mut request = Client::new().request(method, &address);
                if let Some(header) = header {
                    request = request.header("Authorization", header);
                }
                let refused = request.send().await.unwrap();
                let problem = problem(refused, StatusCode::UNAUTHORIZED).await;
                assert_eq!(problem.reason, Reason::WrongToken);
            }
        }
        // An address can end up in a history or a log, so a token there is not accepted.
        for name in ["token", "access_token", "authorization"] {
            let address = format!("{address}?{name}={token}");
            let refused = Client::new().get(address).send().await.unwrap();
            assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        }
    }
    assert_eq!(api.get("/api/settings").await.status(), StatusCode::OK);
}

/// A web page can point its own name at this computer ("DNS rebinding"). The request then arrives here
/// with that name in `Host`.
#[tokio::test]
async fn sec_02_another_host_name_is_refused() {
    let (api, _) = Api::new(says("Tea")).await;
    let host = api.server.address().strip_prefix("http://").unwrap();
    let port = host.strip_prefix("127.0.0.1:").unwrap();
    for wrong in [
        "evil.example".to_owned(),
        format!("evil.example:{port}"),
        format!("127.0.0.1.evil.example:{port}"),
        "127.0.0.1".to_owned(),
        "127.0.0.1:1".to_owned(),
    ] {
        let request = api.request(Method::GET, "/api/settings");
        let refused = request.header(HOST, &wrong).send().await.unwrap();
        let problem = problem(refused, StatusCode::FORBIDDEN).await;
        assert_eq!(problem.reason, Reason::WrongOrigin, "{wrong}");
    }
}

/// Even with the right token, because a token may leak.
#[tokio::test]
async fn sec_02_another_web_page_is_refused() {
    let (api, _) = Api::new(says("Tea")).await;
    for origin in [
        "https://evil.example",
        "null",
        "http://localhost",
        "tauri://localhost.evil.example",
        "",
        api.server.address(),
    ] {
        for method in [Method::GET, Method::PUT, Method::OPTIONS] {
            let request = api.request(method, "/api/settings");
            // Everything is there, so only the origin can be the reason to refuse it.
            let request = request.json(&json!({
                "user_name": "Mallory", "confirm_stop": false, "look": "flat", "realistic": true, "quality": "low", "movement": "less",
                "room": "horror", "automatic_camera": true, "menu_open": false, "volume": 1, "muted": true, "sound_effects": false,
                "voice_speed": "1.5",
            }));
            let refused = request.header(ORIGIN, origin).send().await.unwrap();
            assert!(!allows_anybody(refused.headers()), "{origin}");
            let problem = problem(refused, StatusCode::FORBIDDEN).await;
            assert_eq!(problem.reason, Reason::WrongOrigin);
        }
    }
    let settings = api.get("/api/settings").await;
    let untouched = r#"{"user_name":null,"confirm_stop":true,"look":"usual","realistic":false,"quality":"high","movement":"system","room":"simple","automatic_camera":false,"menu_open":true,"summary_model":null,"volume":80,"muted":false,"sound_effects":true,"voice_speed":"1"}"#;
    assert_eq!(settings.text().await.unwrap(), untouched);
}

/// The window has another origin than the API. Before a request with a token, its browser engine asks
/// for permission with `OPTIONS`, and that question never has the token.
#[tokio::test]
async fn sec_02_the_apps_window_is_let_in() {
    let (api, _) = Api::new(says("Tea")).await;
    let address = format!("{}/api/settings", api.server.address());
    let question = Client::new().request(Method::OPTIONS, &address);
    let question = question
        .header(ORIGIN, WINDOW)
        .header("Access-Control-Request-Method", "PUT")
        .header(
            "Access-Control-Request-Headers",
            "authorization,content-type",
        );
    let answer = question.send().await.unwrap();
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
    let header = |name: &str| answer.headers()[name].to_str().unwrap().to_lowercase();
    assert_eq!(header("Access-Control-Allow-Origin"), WINDOW);
    for method in ["get", "post", "put", "patch", "delete"] {
        assert!(header("Access-Control-Allow-Methods").contains(method));
    }
    assert!(header("Access-Control-Allow-Headers").contains("authorization"));
    assert!(header("Access-Control-Allow-Headers").contains("content-type"));

    // The window must be able to read every answer, also when it is a refusal.
    for (path, status) in [
        ("/api/settings", StatusCode::OK),
        ("/nothing", StatusCode::NOT_FOUND),
    ] {
        let request = api.request(Method::GET, path).header(ORIGIN, WINDOW);
        let answer = request.send().await.unwrap();
        assert_eq!(answer.status(), status);
        assert_eq!(answer.headers()["Access-Control-Allow-Origin"], WINDOW);
        assert_eq!(answer.headers()["Vary"], "Origin");
    }
    let without_token = Client::new().get(&address).header(ORIGIN, WINDOW);
    let refused = without_token.send().await.unwrap();
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refused.headers()["Access-Control-Allow-Origin"], WINDOW);
}

#[tokio::test]
async fn sec_02_it_listens_on_this_computer_only_and_each_launch_has_its_own_token() {
    let (one, _) = Api::new(says("Tea")).await;
    let (two, _) = Api::new(says("Tea")).await;
    assert!(one.server.address().starts_with("http://127.0.0.1:"));
    let (one, two) = (one.server.token(), two.server.token());
    assert_ne!(one.expose(), two.expose());
    assert!(one.expose().len() >= 32); // 128 bits, as 32 hexadecimal digits
    assert!(!format!("{one:?}").contains(one.expose()));
}

/// Answers may hold private conversations, so nothing on the way may keep a copy.
#[tokio::test]
async fn sec_01_answers_are_not_kept_by_the_browser() {
    let (api, _) = Api::new(says("Tea")).await;
    let answer = api.get("/api/settings").await;
    assert_eq!(answer.headers()["Cache-Control"], "no-store");
}

fn allows_anybody(headers: &HeaderMap) -> bool {
    headers.contains_key("Access-Control-Allow-Origin")
}
