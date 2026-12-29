//! What every service has in common: the key stays safe (SEC-01), and errors are understood (RUN-10).

mod common;

use std::time::Duration;

use common::*;
use hobha_llm::*;
use serde_json::json;
use tokio::net::TcpListener;

fn connect(service: Service, address: &str) -> Result<Provider, ProviderError> {
    Provider::new(service, address, Some(ApiKey::new(KEY)))
}

#[tokio::test]
async fn sec_01_each_service_gets_the_key_once_and_only_in_a_header() {
    for service in Service::ALL {
        let (_, sent) = talk(service, ok(""), request("some-model")).await;
        let header = match service {
            Service::Anthropic => format!("x-api-key: {KEY}"),
            Service::Gemini => format!("x-goog-api-key: {KEY}"),
            _ => format!("authorization: bearer {KEY}"),
        };
        let (head, _) = sent.split_once("\r\n\r\n").unwrap();
        let mut lines = head.lines();
        // Addresses are written into logs all over the world, so a key must never be in one.
        assert!(!lines.next().unwrap().contains(KEY), "{service:?}");
        assert!(
            lines.any(|line| line.eq_ignore_ascii_case(&header)),
            "{service:?}: {head}"
        );
        assert_eq!(sent.matches(KEY).count(), 1, "{service:?}");
    }
}

#[test]
fn sec_01_a_key_is_never_printed() {
    assert!(!format!("{:?}", ApiKey::new(KEY)).contains("secret"));
    for service in Service::ALL {
        let provider = connect(service, "https://example.com/v1").unwrap();
        assert!(!format!("{provider:?}").contains("secret"), "{service:?}");
    }
}

#[test]
fn sec_01_a_key_is_only_sent_over_an_encrypted_connection() {
    for service in Service::ALL {
        let with_key = |address: &str| connect(service, address).err();
        let not_encrypted = Some(ProviderError::NotEncrypted);
        assert_eq!(with_key("http://example.com/v1"), not_encrypted);
        assert_eq!(with_key("http://192.168.1.5:11434/v1"), not_encrypted);
        assert_eq!(with_key("http://127.0.0.1.example.com/v1"), not_encrypted);
        assert_eq!(with_key("https://example.com/v1"), None);
        // These never leave this computer.
        for local in ["localhost:11434", "127.0.0.1:11434", "[::1]:11434"] {
            assert_eq!(with_key(&format!("http://{local}/v1")), None);
        }
        // Without a key there is nothing to steal.
        assert!(Provider::new(service, "http://192.168.1.5:11434/v1", None).is_ok());
        for wrong in [
            "",
            "not an address",
            "file:///etc/passwd",
            "mailto:me@example.com",
            "https://me:SECRET@example.com/v1",
            "https://example.com/v1?key=SECRET",
            "https://example.com/v1#SECRET",
        ] {
            assert_eq!(with_key(wrong), Some(ProviderError::BadAddress), "{wrong}");
        }
    }
}

/// The addresses that Hobha knows itself.
#[test]
fn sec_01_known_addresses_are_safe_for_a_key() {
    for service in Service::ALL {
        let Some(address) = service.address() else {
            assert_eq!(service, Service::Other);
            continue;
        };
        assert_eq!(connect(service, address).err(), None, "{service:?}");
        let leaves_this_computer = service != Service::Ollama;
        assert_eq!(address.starts_with("https://"), leaves_this_computer);
        assert_eq!(service.needs_key(), leaves_this_computer);
    }
}

#[tokio::test]
async fn sec_01_a_key_repeated_by_the_service_is_hidden() {
    for service in Service::ALL {
        let message = format!("bad key {KEY}");
        let inside = format!(
            "data: {{\"type\":\"error\",\"error\":{{\"message\":\"{message}\"}},\"message\":\"{message}\"}}\n\n"
        );
        for response in [
            error("400 Bad Request", "", &message),
            error("404 Not Found", "", &message),
            ok(&inside),
            ok(&format!("data: \"{KEY}\"\n\n")),
        ] {
            let (items, _) = talk(service, response, request("m")).await;
            let Some(Err(error)) = items.last() else {
                panic!("{service:?}: {items:?}")
            };
            let shown = format!("{error} {error:?}");
            assert!(!shown.contains("secret"), "{service:?}: {shown}");
        }
    }
}

/// OpenRouter packs the answer of whoever runs the model into its own, with the user's numbers at both.
#[tokio::test]
async fn sec_01_an_error_is_shown_in_words_and_without_account_numbers() {
    let raw = json!({ "status": 404, "title": "Not Found",
        "detail": "Function 'made-up-function': Not found for account 'made-up-account'" });
    let nested = json!({ "error": { "message": "Provider returned error", "code": 404,
        "metadata": { "raw": raw.to_string(), "provider_name": "Nvidia", "is_byok": false } },
        "user_id": "made-up-user" });
    let with_key =
        json!({ "error": { "message": format!("bad key {KEY}") }, "user_id": "made-up-user" });
    let cases = [
        (
            nested.to_string(),
            "Provider returned error (Nvidia: Function 'made-up-function': Not found)",
        ),
        (raw.to_string(), "Function 'made-up-function': Not found"),
        (
            json!({ "error": "no such model" }).to_string(),
            "no such model",
        ),
        (with_key.to_string(), "bad key [key]"),
        // Nothing is lost if Hobha does not understand it.
        ("404 page not found".into(), "404 page not found"),
        (r#"{"odd":1}"#.into(), r#"{"odd":1}"#),
    ];
    for (body, expected) in cases {
        let (items, _) = talk(
            Service::OpenRouter,
            error("404 Not Found", "", &body),
            request("m"),
        )
        .await;
        assert_eq!(items, [Err(ProviderError::NotFound(expected.into()))]);
    }
}

/// A key with a line break in it could add headers of its own to the request.
#[tokio::test]
async fn sec_01_a_broken_key_is_not_sent() {
    for service in Service::ALL {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let key = ApiKey::new("secret\r\nx-more: 1");
        let provider = Provider::new(service, &address, Some(key)).unwrap();
        let items = ask(&provider, request("m")).await;
        assert_eq!(items, [Err(ProviderError::KeyRefused)], "{service:?}");
    }
}

/// A redirect could lead the key, or the conversation, to somewhere the user never chose.
#[tokio::test]
async fn sec_01_redirects_are_not_followed() {
    for service in Service::ALL {
        let elsewhere = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let location = format!("location: http://{}/\r\n", elsewhere.local_addr().unwrap());
        let response = error("307 Temporary Redirect", &location, "");
        let (items, _) = talk(service, response, request("m")).await;
        assert!(matches!(
            items[..],
            [Err(ProviderError::Refused { status: 307, .. })]
        ));
        let visit = tokio::time::timeout(Duration::from_millis(50), elsewhere.accept()).await;
        assert!(visit.is_err(), "nobody should connect");
    }
}

/// The user types the name of the model, and for Gemini it becomes part of the address.
#[tokio::test]
async fn sec_01_a_models_name_cannot_change_the_address() {
    let name = "../../other?key=1#x";
    let (_, sent) = talk(Service::Gemini, ok(""), request(name)).await;
    let line = sent.lines().next().unwrap();
    assert_eq!(
        line,
        "POST /v1/models/..%2F..%2Fother%3Fkey=1%23x:streamGenerateContent?alt=sse HTTP/1.1"
    );
}

#[tokio::test]
async fn run_10_errors_say_whether_to_try_again() {
    let refused = ProviderError::Refused {
        status: 422,
        message: "unknown setting".into(),
    };
    let limited = ProviderError::RateLimited {
        retry_after: Some(Duration::from_secs(7)),
    };
    for service in Service::ALL {
        for (status, headers, body, expected, retry) in [
            (
                "401 Unauthorized",
                "",
                "no",
                &ProviderError::KeyRefused,
                false,
            ),
            ("403 Forbidden", "", "no", &ProviderError::KeyRefused, false),
            (
                "429 Too Many Requests",
                "retry-after: 7\r\n",
                "",
                &limited,
                true,
            ),
            (
                "422 Unprocessable Entity",
                "",
                "unknown setting",
                &refused,
                false,
            ),
        ] {
            assert_eq!(expected.worth_retrying(), retry);
            let (items, _) = talk(service, error(status, headers, body), request("m")).await;
            assert_eq!(items, [Err(expected.clone())], "{service:?}");
        }
        // Anthropic says 529 when it has too much to do.
        for status in ["503 Service Unavailable", "529 Overloaded"] {
            let (items, _) = talk(service, error(status, "", ""), request("m")).await;
            assert!(matches!(items[..], [Err(ProviderError::Busy(_))]));
        }
    }
}

/// Otherwise half a sentence would look like a finished one.
#[tokio::test]
async fn run_10_a_reply_without_an_end_is_an_error() {
    for service in Service::ALL {
        let (items, _) = talk(service, ok(""), request("m")).await;
        assert!(
            matches!(items[..], [Err(ProviderError::Broken(_))]),
            "{service:?}: {items:?}"
        );
    }
}
