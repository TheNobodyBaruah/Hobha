//! Who may use the local API (SEC-02).

use std::fmt;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use subtle::ConstantTimeEq;

use crate::problem::{Problem, Reason};

/// Made at each launch. Only the app's own window is given it.
#[derive(Clone)]
pub struct Token(String);

impl Token {
    pub fn random() -> Result<Token, getrandom::Error> {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes)?;
        let digits: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Token(digits.concat()))
    }

    /// For the app's window. Never print or save it (SEC-01).
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}

pub struct Guard {
    token: Token,
    host: String,
    allowed_origins: Vec<String>,
}

impl Guard {
    pub fn new(token: Token, host: String, allowed_origins: Vec<String>) -> Guard {
        Guard {
            token,
            host,
            allowed_origins,
        }
    }
}

/// Stands before every address, also before those that do not exist.
pub async fn check(State(guard): State<Arc<Guard>>, request: Request, next: Next) -> Response {
    let origin = match guard.origin(request.headers()) {
        Ok(origin) => origin,
        Err(problem) => return problem.into_response(),
    };
    let is_question = request.method() == Method::OPTIONS && origin.is_some();
    let mut response = if is_question {
        // Before a request with a token, the window asks whether it may send one. It cannot send the
        // token along with the question.
        may_ask()
    } else if guard.has_token(request.headers()) {
        next.run(request).await
    } else {
        Problem::new(Reason::WrongToken, "The token is missing or wrong.").into_response()
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(origin) = origin {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    }
    response
}

impl Guard {
    /// The page that sent the request, or `None` for a program, which has no `Origin`. An error if the
    /// page is not Hobha's own, or if the request was meant for another computer.
    fn origin(&self, headers: &HeaderMap) -> Result<Option<HeaderValue>, Problem> {
        let refused = || Problem::new(Reason::WrongOrigin, "Only Hobha's own window is let in.");
        // A web page can point its own name at this computer. The name is then in `Host`.
        if only_one(headers, header::HOST) != Some(self.host.as_bytes()) {
            return Err(refused());
        }
        if !headers.contains_key(header::ORIGIN) {
            return Ok(None);
        }
        let origin = only_one(headers, header::ORIGIN).ok_or_else(refused)?;
        let mut allowed = self.allowed_origins.iter();
        if !allowed.any(|allowed| allowed.as_bytes() == origin) {
            return Err(refused());
        }
        Ok(headers.get(header::ORIGIN).cloned())
    }

    fn has_token(&self, headers: &HeaderMap) -> bool {
        let sent = only_one(headers, header::AUTHORIZATION);
        let Some(sent) = sent.and_then(|sent| sent.strip_prefix(b"Bearer ")) else {
            return false;
        };
        // Always takes the same time. An ordinary comparison stops at the first wrong letter, so its
        // time tells how much of a guess was right.
        sent.ct_eq(self.token.0.as_bytes()).into()
    }
}

/// `None` also when there are several, because it would not be clear which one counts.
fn only_one(headers: &HeaderMap, name: HeaderName) -> Option<&[u8]> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(value), None) => Some(value.as_bytes()),
        _ => None,
    }
}

fn may_ask() -> Response {
    let allowed = [
        (
            header::ACCESS_CONTROL_ALLOW_METHODS,
            "GET, POST, PUT, PATCH, DELETE",
        ),
        (
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "Authorization, Content-Type",
        ),
    ];
    (StatusCode::NO_CONTENT, allowed).into_response()
}
