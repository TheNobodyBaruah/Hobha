//! A tool that asks one address on the internet, which the user has set up in a form (TOOL-08).
//!
//! The user decides where it goes. A model only fills in the parameters, and whatever it writes, the request goes
//! to the same place: its words can become a part of the path, but cannot leave it.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderName, HeaderValue};
use serde_json::{Map, Value, json};
use url::Url;

use crate::parts::without_numbers;
use crate::{About, Ask, GetPage, Granted, Mode, Output, Tool, ToolError};

const TIME: Duration = Duration::from_secs(40);
/// Many servers refuse longer addresses.
const LONGEST: usize = 8_000;
const MOST_PARAMETERS: usize = 20;
/// The connection itself needs these.
const RESERVED: [&str; 6] = [
    "host",
    "connection",
    "content-length",
    "content-type",
    "transfer-encoding",
    "upgrade",
];

/// What is asked, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpService {
    pub method: Method,
    /// Such as `https://api.example.com/weather/{city}?units=metric`. A parameter in `{}` is filled in there.
    pub address: String,
    pub parameters: Vec<Parameter>,
    /// The name of a header that carries a key.
    pub header: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// The other parameters are written after the `?`.
    Get,
    /// The other parameters are sent as JSON.
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub description: String,
    pub shape: Shape,
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Text,
    Number,
    YesOrNo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadHttpTool {
    #[error("this is not an address such as https://api.example.com/weather")]
    Address,
    #[error("a parameter in {{}} can only be in the path or after the question mark")]
    Place,
    #[error("the address has a name in {{}} that is not among the parameters")]
    UnknownParameter,
    #[error(
        "a parameter needs a name of letters, digits, _, - and ., and each name can be there only once"
    )]
    Parameter,
    #[error("this header cannot be used")]
    Header,
    #[error("the address is not encrypted, so others could read the key")]
    NotEncrypted,
}

/// Where the key is. It is read only when it is needed (SEC-01).
#[async_trait]
pub trait Key: Send + Sync {
    async fn read(&self) -> Result<String, String>;
}

impl HttpService {
    /// Could it work at all? This asks nobody.
    pub fn check(&self) -> Result<(), BadHttpTool> {
        let (origin, rest) = split(&self.address).ok_or(BadHttpTool::Address)?;
        if origin.contains(['{', '}']) {
            return Err(BadHttpTool::Place);
        }
        let url = Url::parse(origin).map_err(|_| BadHttpTool::Address)?;
        let no_password = url.username().is_empty() && url.password().is_none();
        if !matches!(url.scheme(), "http" | "https") || !url.has_host() || !no_password {
            return Err(BadHttpTool::Address);
        }
        if self
            .address
            .contains(|letter: char| letter.is_whitespace() || letter == '#')
        {
            return Err(BadHttpTool::Address);
        }
        let mut names: Vec<&str> = Vec::new();
        for Parameter { name, .. } in &self.parameters {
            let letters = |letter: char| letter.is_ascii_alphanumeric() || "_-.".contains(letter);
            let fits = (1..=64).contains(&name.len()) && name.chars().all(letters);
            if !fits || names.contains(&name.as_str()) || names.len() == MOST_PARAMETERS {
                return Err(BadHttpTool::Parameter);
            }
            names.push(name);
        }
        for piece in pieces(rest).ok_or(BadHttpTool::Place)? {
            if let Piece::Parameter(name) = piece
                && !names.contains(&name)
            {
                return Err(BadHttpTool::UnknownParameter);
            }
        }
        if let Some(header) = &self.header {
            let header = HeaderName::try_from(header).map_err(|_| BadHttpTool::Header)?;
            if RESERVED.contains(&header.as_str()) {
                return Err(BadHttpTool::Header);
            }
            // Only addresses of the internet are asked, so there is no exception for this computer.
            if url.scheme() != "https" {
                return Err(BadHttpTool::NotEncrypted);
            }
        }
        Ok(())
    }

    /// The scheme, the host and the port, if the address is right.
    #[must_use]
    pub fn origin(&self) -> Option<String> {
        let (origin, _) = split(&self.address)?;
        Some(Url::parse(origin).ok()?.origin().ascii_serialization())
    }

    /// Is it a part of the address? Then the request cannot do without it.
    fn is_in_address(&self, name: &str) -> bool {
        self.address.contains(&format!("{{{name}}}"))
    }

    /// What a model is told about the parameters, as a JSON schema.
    #[must_use]
    pub fn input(&self) -> Value {
        let properties = self.parameters.iter().map(|parameter| {
            let kind = match parameter.shape {
                Shape::Text => "string",
                Shape::Number => "number",
                Shape::YesOrNo => "boolean",
            };
            let about = json!({ "type": kind, "description": parameter.description });
            (parameter.name.clone(), about)
        });
        let properties: Map<String, Value> = properties.collect();
        let required = self.parameters.iter();
        let required = required.filter(|one| one.required || self.is_in_address(&one.name));
        let required: Vec<&String> = required.map(|one| &one.name).collect();
        json!({ "type": "object", "properties": properties, "required": required })
    }

    /// The request for what a model wrote.
    fn request(&self, input: &Map<String, Value>) -> Result<Ask, ToolError> {
        let bad = |why: String| ToolError::BadInput(why);
        let mut values: Vec<(&Parameter, Value)> = Vec::new();
        for (name, value) in input {
            let known = self.parameters.iter().find(|one| one.name == *name);
            let parameter = known.ok_or_else(|| bad(format!("there is no {name}")))?;
            if value.is_null() {
                continue; // for some models, that is how they leave something out
            }
            let value = fit(parameter.shape, value);
            let value = value.ok_or_else(|| bad(format!("{name} is of the wrong kind")))?;
            values.push((parameter, value));
        }
        for parameter in &self.parameters {
            let is_there = values.iter().any(|(one, _)| one.name == parameter.name);
            if !is_there && (parameter.required || self.is_in_address(&parameter.name)) {
                return Err(bad(format!("{} is missing", parameter.name)));
            }
        }
        let wrong = || ToolError::Failed("The address of this tool is not right.".into());
        let (origin, rest) = split(&self.address).ok_or_else(wrong)?;
        let mut address = origin.to_owned();
        for piece in pieces(rest).ok_or_else(wrong)? {
            match piece {
                Piece::Text(text) => address.push_str(text),
                Piece::Parameter(name) => {
                    let value = values.iter().find(|(one, _)| one.name == name);
                    let (_, value) = value.ok_or_else(wrong)?;
                    address.push_str(&encoded(&plain(value)));
                }
            }
        }
        // `..` would lead out of the path that the user chose, and an empty part to another one.
        let path = address[origin.len()..]
            .split('?')
            .next()
            .unwrap_or_default();
        let intended = self.address[origin.len()..].split('?').next();
        let leads_away = |part: &str| part == "." || part == "..";
        let empty = |path: &str| path.split('/').filter(|part| part.is_empty()).count();
        if path.split('/').any(leads_away) || empty(path) != empty(intended.unwrap_or_default()) {
            return Err(bad("a part of the address cannot be empty, . or ..".into()));
        }
        let mut address = Url::parse(&address).map_err(|_| wrong())?;
        let others = values
            .iter()
            .filter(|(one, _)| !self.is_in_address(&one.name));
        let body = match self.method {
            Method::Get => {
                for (parameter, value) in others {
                    let mut query = address.query_pairs_mut();
                    query.append_pair(&parameter.name, &plain(value));
                }
                None
            }
            Method::Post => {
                let sent = others.map(|(one, value)| (one.name.clone(), value.clone()));
                Some(Value::Object(sent.collect()))
            }
        };
        if address.as_str().len() > LONGEST {
            return Err(bad("this is too long for an address".into()));
        }
        Ok(Ask {
            address,
            body,
            header: None,
        })
    }
}

/// `https://example.com` and the rest.
fn split(address: &str) -> Option<(&str, &str)> {
    let host = address.find("://")? + 3;
    let end = address[host..].find(['/', '?', '#', '\\']);
    Some(address.split_at(end.map_or(address.len(), |end| host + end)))
}

enum Piece<'a> {
    Text(&'a str),
    Parameter(&'a str),
}

/// `None` if a `{` is not closed, or a `}` was never opened.
fn pieces(text: &str) -> Option<Vec<Piece<'_>>> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, after) = after.split_once('}')?;
        pieces.push(Piece::Text(before));
        pieces.push(Piece::Parameter(name));
        rest = after;
    }
    pieces.push(Piece::Text(rest));
    let is_closed = |piece: &Piece| !matches!(piece, Piece::Text(text) if text.contains('}'));
    pieces.iter().all(is_closed).then_some(pieces)
}

/// Small models often write `"3"` for 3.
fn fit(shape: Shape, value: &Value) -> Option<Value> {
    match (shape, value) {
        (Shape::Text, Value::String(_))
        | (Shape::Number, Value::Number(_))
        | (Shape::YesOrNo, Value::Bool(_)) => Some(value.clone()),
        (Shape::Text, Value::Number(_) | Value::Bool(_)) => Some(value.to_string().into()),
        (Shape::Number, Value::String(text)) => {
            let read = serde_json::from_str::<Value>(text.trim()).ok();
            read.filter(Value::is_number)
        }
        (Shape::YesOrNo, Value::String(text)) => text.trim().parse().ok().map(Value::Bool),
        _ => None,
    }
}

fn plain(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), Into::into)
}

/// Everything that could have a meaning in an address, such as `/` or `?`, becomes `%` and a number.
fn encoded(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

pub struct HttpTool {
    about: About,
    service: HttpService,
    web: Arc<dyn GetPage>,
    key: Arc<dyn Key>,
}

impl HttpTool {
    #[must_use]
    pub fn new(
        about: About,
        service: HttpService,
        web: Arc<dyn GetPage>,
        key: Arc<dyn Key>,
    ) -> Self {
        HttpTool {
            about,
            service,
            web,
            key,
        }
    }

    #[must_use]
    pub fn describe(name: String, description: String, service: &HttpService) -> About {
        About {
            name,
            description,
            input: service.input(),
            // Hobha cannot know what the service does with a request.
            dangerous: true,
            usual: Mode::Deny,
            time_limit: TIME,
        }
    }
}

#[async_trait]
impl Tool for HttpTool {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let input: Map<String, Value> = granted.input(self)?;
        let mut request = self.service.request(&input)?;
        let mut key = None;
        if let Some(header) = &self.service.header {
            let secret = self.key.read().await.map_err(ToolError::Failed)?;
            if HeaderValue::from_str(&secret).is_err() {
                return Err(ToolError::Failed(
                    "The key of this tool is not right.".into(),
                ));
            }
            request.header = Some((header.clone(), secret.clone()));
            key = Some(secret);
        }
        let reply = self.web.ask(request).await;
        let reply = reply.map_err(|error| ToolError::Failed(error.to_string()))?;
        let text = match String::from_utf8(reply.bytes) {
            Ok(text) => text.trim().trim_start_matches('\u{feff}').to_owned(),
            Err(_) => return Err(ToolError::Failed("The answer is not a text.".into())),
        };
        // The service may repeat what it was sent (SEC-01).
        let text = match key {
            Some(key) => {
                // Also without the word before it, as in `Bearer …`.
                let last = key.rsplit(' ').next().unwrap_or_default();
                let text = text.replace(&key, "•••");
                if last.len() < 6 {
                    text
                } else {
                    text.replace(last, "•••")
                }
            }
            None => text,
        };
        match reply.status {
            200..300 if text.is_empty() => {
                Ok(Output::text("It worked. The answer is empty.".into()))
            }
            200..300 => Ok(Output::text(without_numbers(&text))),
            300..400 => Err(ToolError::Failed(
                "The service is at another address now. The user can change it under Tools.".into(),
            )),
            status => Err(ToolError::Failed(format!(
                "The service answered with error {status}.\n{}",
                without_numbers(&text)
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::tests::{answer, server, web};
    use crate::{Answer, GrantPolicy};

    fn parameter(name: &str, shape: Shape, required: bool) -> Parameter {
        Parameter {
            name: name.into(),
            description: format!("The {name}."),
            shape,
            required,
        }
    }

    fn weather(method: Method, address: &str) -> HttpService {
        HttpService {
            method,
            address: address.into(),
            parameters: vec![
                parameter("city", Shape::Text, false),
                parameter("days", Shape::Number, true),
                parameter("wind", Shape::YesOrNo, false),
            ],
            header: None,
        }
    }

    fn asks(service: &HttpService, input: Value) -> Result<Ask, ToolError> {
        assert_eq!(service.check(), Ok(()));
        service.request(input.as_object().unwrap())
    }

    #[test]
    fn tool_08_parameters_are_filled_in() {
        let get = weather(
            Method::Get,
            "https://tea.example/v1/{city}/now?units=metric",
        );
        let input = json!({ "city": "New York/USA?", "days": "3", "wind": true });
        let ask = asks(&get, input.clone()).unwrap();
        let expected =
            "https://tea.example/v1/New%20York%2FUSA%3F/now?units=metric&days=3&wind=true";
        assert_eq!((ask.address.as_str(), ask.body), (expected, None));
        let post = weather(Method::Post, "https://tea.example/v1/{city}");
        let ask = asks(&post, input).unwrap();
        assert_eq!(ask.address.path(), "/v1/New%20York%2FUSA%3F");
        assert_eq!(ask.body, Some(json!({ "days": 3, "wind": true })));
        let told = post.input();
        assert_eq!(told["required"], json!(["city", "days"]));
        assert_eq!(told["properties"]["wind"]["type"], "boolean");

        for (wrong, word) in [
            (json!({ "days": 3 }), "city is missing"),
            (json!({ "city": "Rome" }), "days is missing"),
            (json!({ "city": null, "days": 3 }), "city is missing"),
            (json!({ "city": "Rome", "days": "many" }), "wrong kind"),
            (json!({ "city": ["Rome"], "days": 3 }), "wrong kind"),
            (json!({ "city": "Rome", "days": 3, "host": "x" }), "no host"),
            (json!({ "city": "x".repeat(9_000), "days": 3 }), "too long"),
        ] {
            let why = asks(&get, wrong).unwrap_err().to_string();
            assert!(why.contains(word), "{why}");
        }
    }

    /// Whatever a model writes, the request goes where the user said.
    #[test]
    fn sec_04_a_model_cannot_change_where_a_request_goes() {
        for method in [Method::Get, Method::Post] {
            for address in [
                "https://tea.example/v1/{city}/now",
                "https://tea.example/v1/{city}",
                "https://tea.example/v1/{city}/now?a={city}",
            ] {
                let service = weather(method, address);
                for city in ["", ".", ".."] {
                    let asked = asks(&service, json!({ "city": city, "days": 1 }));
                    assert!(matches!(asked, Err(ToolError::BadInput(_))), "{city}");
                }
                for city in [
                    "../../admin",
                    "..\\..\\admin",
                    "%2e%2e",
                    "..%2f",
                    "/",
                    "//evil.example",
                    "@evil.example",
                    "x?admin=1",
                    "x#",
                    "x&admin=1",
                    "\r\nHost: evil.example",
                    ":80",
                    "...",
                    "\t..",
                    "..\n",
                ] {
                    let ask = asks(&service, json!({ "city": city, "days": 1 })).unwrap();
                    assert_eq!(
                        ask.address.origin().ascii_serialization(),
                        "https://tea.example"
                    );
                    let path: Vec<&str> = ask.address.path().split('/').collect();
                    let parts = address.split('?').next().unwrap().split('/').count() - 2;
                    assert_eq!(
                        (path[1], path.len()),
                        ("v1", parts),
                        "{city}: {}",
                        ask.address
                    );
                    assert!(!ask.address.query_pairs().any(|(name, _)| name == "admin"));
                    assert_eq!(ask.address.fragment(), None);
                }
            }
        }
    }

    #[test]
    fn tool_08_the_form_is_checked() {
        let check = |address: &str| weather(Method::Get, address).check();
        for fine in [
            "https://tea.example",
            "http://tea.example:81/a?b={city}",
            "https://tea.example/{city}.json",
        ] {
            assert_eq!(check(fine), Ok(()), "{fine}");
        }
        for (wrong, why) in [
            ("", BadHttpTool::Address),
            ("tea.example/a", BadHttpTool::Address),
            ("ftp://tea.example/", BadHttpTool::Address),
            ("https://sam:key@tea.example/", BadHttpTool::Address),
            ("https://tea.example/a b", BadHttpTool::Address),
            ("https://tea.example/a#b", BadHttpTool::Address),
            ("https://{city}.example/", BadHttpTool::Place),
            ("https://{city}/", BadHttpTool::Place),
            ("https://tea.example/{city", BadHttpTool::Place),
            ("https://tea.example/city}", BadHttpTool::Place),
            ("https://tea.example/{town}", BadHttpTool::UnknownParameter),
        ] {
            assert_eq!(check(wrong), Err(why), "{wrong}");
        }
        let mut service = weather(Method::Get, "https://tea.example/");
        for (header, expected) in [
            ("Authorization", Ok(())),
            ("X-Api-Key", Ok(())),
            ("Host", Err(BadHttpTool::Header)),
            ("content-length", Err(BadHttpTool::Header)),
            ("X Key", Err(BadHttpTool::Header)),
            ("X:Key\r\n", Err(BadHttpTool::Header)),
        ] {
            service.header = Some(header.into());
            assert_eq!(service.check(), expected, "{header}");
        }
        service.header = Some("X-Api-Key".into());
        service.address = "http://tea.example/".into();
        assert_eq!(service.check(), Err(BadHttpTool::NotEncrypted));
        for names in [vec![""], vec!["a b"], vec!["{a}"], vec!["a", "a"]] {
            let parameters = names.iter().map(|name| parameter(name, Shape::Text, true));
            service.parameters = parameters.collect();
            service.address = "https://tea.example/".into();
            assert_eq!(service.check(), Err(BadHttpTool::Parameter), "{names:?}");
        }
    }

    struct Secret;

    #[async_trait]
    impl Key for Secret {
        async fn read(&self) -> Result<String, String> {
            Ok("Bearer secret-tea".into())
        }
    }

    async fn call(
        method: Method,
        header: Option<&str>,
        reply: Vec<u8>,
    ) -> (Result<Output, ToolError>, String) {
        let (there, asked) = server([127, 0, 0, 1], vec![reply]).await;
        let mut service = weather(
            method,
            &format!("http://tea.test:{}/{{city}}", there.port()),
        );
        service.header = header.map(Into::into); // here without `check`, which wants https
        let about = HttpTool::describe("weather".into(), "Weather.".into(), &service);
        let web = Arc::new(web(&[("tea.test", &[[127, 0, 0, 1]])]));
        let tool = HttpTool::new(about, service, web, Arc::new(Secret));
        assert!(tool.about().dangerous && tool.about().usual == Mode::Deny);
        let mut policy = GrantPolicy::default();
        policy.set("Sam", "weather", Mode::Allow);
        let input = json!({ "city": "Rome", "days": 2 });
        let Answer::Granted(granted) = policy.check(&"Sam", "weather", input) else {
            panic!("it was allowed");
        };
        let output = tool.call(granted).await;
        (output, asked.await.unwrap().remove(0))
    }

    #[tokio::test]
    async fn tool_08_a_service_is_asked() {
        let reply = || answer("200 OK", "", br#"{"sun": [1]}"#);
        let (output, asked) = call(Method::Get, None, reply()).await;
        assert_eq!(output.unwrap().text, r#"{"sun": (1)}"#);
        assert!(asked.starts_with("GET /Rome?days=2 HTTP/1.1"), "{asked}");
        let (_, asked) = call(Method::Post, Some("Authorization"), reply()).await;
        assert!(asked.starts_with("POST /Rome HTTP/1.1"), "{asked}");
        assert!(asked.ends_with(r#"{"days":2}"#));
        assert!(
            asked
                .to_lowercase()
                .contains("authorization: bearer secret-tea")
        );
    }

    #[tokio::test]
    async fn sec_01_a_service_that_repeats_the_key_does_not_tell_it_to_a_model() {
        for status in ["200 OK", "400 Bad Request"] {
            let reply = answer(
                status,
                "",
                b"You sent Bearer secret-tea. Is secret-tea right?",
            );
            let (output, _) = call(Method::Get, Some("Authorization"), reply).await;
            let text = output.map_or_else(|error| error.to_string(), |output| output.text);
            assert!(text.contains("You sent •••. Is ••• right?"), "{text}");
        }
    }

    #[tokio::test]
    async fn tool_08_errors_are_told() {
        let moved = answer("302 Found", "Location: http://127.0.0.1:9/\r\n", b"");
        for (reply, word) in [
            (moved, "another address"),
            (
                answer("404 Not Found", "", b"No such city."),
                "404.\nNo such city.",
            ),
            (answer("200 OK", "", &[0xff, 0xfe, 0]), "not a text"),
        ] {
            let why = call(Method::Get, None, reply)
                .await
                .0
                .unwrap_err()
                .to_string();
            assert!(why.contains(word), "{why}");
        }
        let (output, _) = call(Method::Post, None, answer("204 No Content", "", b"")).await;
        assert!(output.unwrap().text.contains("It worked"));
    }

    /// SEC-04 holds for these too, although the user typed the address: a name can lead anywhere.
    #[tokio::test]
    async fn sec_04_a_service_cannot_be_in_this_network() {
        for address in [
            "http://127.0.0.2/",
            "http://192.168.1.1/",
            "http://[::1]/",
            "http://private.test/",
        ] {
            let web = web(&[("private.test", &[[127, 0, 0, 2]])]);
            let request = Ask {
                address: Url::parse(address).unwrap(),
                body: None,
                header: None,
            };
            let got = web.ask(request).await;
            assert_eq!(got, Err(crate::WebError::Blocked), "{address}");
        }
    }
}
