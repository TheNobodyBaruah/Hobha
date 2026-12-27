//! Gets pages from the open internet, and from nowhere else (SEC-04).
//!
//! The addresses come from models, and what they read can mislead them. Without these rules, a page could make
//! an agent open the router, a database on this computer, or a service that gives out passwords.

use std::error::Error;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use encoding_rs::Encoding;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderValue, LOCATION};
use reqwest::{Client, Response, redirect};
use serde_json::Value;
use tokio::time::timeout;
use url::{Host, Url};

const MOST_REDIRECTS: usize = 5;
/// The largest page, in bytes. It is counted while it comes, because a server can say anything about it.
const MOST_BYTES: usize = 10 * 1024 * 1024;
/// The longest answer of a service. A model could not read a tenth of it.
const MOST_ANSWER: usize = 1024 * 1024;
/// For everything together, also the redirects.
const TIME: Duration = Duration::from_secs(30);
const CONNECT: Duration = Duration::from_secs(10);
/// Some websites refuse a program that does not name itself. This says nothing about the user.
const PROGRAM: &str = "Mozilla/5.0 (compatible; Hobha)";

/// Whatever can get a page.
#[async_trait]
pub trait GetPage: Send + Sync {
    async fn get(&self, address: &str) -> Result<Download, WebError>;

    /// Asks a service that the user has set up. The same addresses are blocked, and it follows no redirect, because
    /// a key could go along.
    async fn ask(&self, request: Ask) -> Result<Reply, WebError>;
}

/// One request to a service.
#[derive(Clone, PartialEq)]
pub struct Ask {
    pub address: Url,
    /// With a body it is a POST, and otherwise a GET.
    pub body: Option<Value>,
    /// The name of a header, and a secret (SEC-01).
    pub header: Option<(String, String)>,
}

/// What a service answered, whether it did what it was asked or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub bytes: Vec<u8>,
}

/// Without the secret.
impl fmt::Debug for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ask")
            .field("address", &self.address.as_str())
            .field("body", &self.body)
            .field("header", &self.header.as_ref().map(|(name, _)| name))
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    /// Where it was in the end, after every redirect.
    pub address: String,
    pub kind: Kind,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Html,
    Pdf,
    Text,
}

/// Why there is no page. None of these repeats anything that the website has sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WebError {
    #[error(
        "This is not a web address. It looks like https://example.com/page, without a password."
    )]
    NotAnAddress,
    #[error(
        "Only public addresses of the internet can be opened, and nothing in this network or on this computer."
    )]
    Blocked,
    #[error("The website sends its readers on too often.")]
    TooManyRedirects,
    #[error("This is larger than {} MB.", MOST_BYTES / 1024 / 1024)]
    TooLarge,
    #[error("This is not a web page, a PDF or a text.")]
    WrongKind,
    #[error("The website answered with error {0}.")]
    Refused(u16),
    #[error("The website did not answer in time.")]
    TooSlow,
    #[error("The website could not be reached.")]
    Unreachable,
}

pub struct Web {
    client: Client,
    rule: Rule,
}

/// May this be opened? Only the tests have another rule than [`is_public`].
type Rule = fn(IpAddr) -> bool;

impl Web {
    pub fn new() -> Result<Web, reqwest::Error> {
        Web::with(is_public, Arc::new(System))
    }

    fn with(rule: Rule, names: Arc<dyn Names>) -> Result<Web, reqwest::Error> {
        let client = Client::builder()
            // Whatever a name leads to is checked right when the connection is made. So it cannot lead somewhere
            // else a moment later.
            .dns_resolver(Checked { names, rule })
            // A proxy would look up the names itself, and nobody would check them.
            .no_proxy()
            // `get` follows them, because each has to be checked.
            .redirect(redirect::Policy::none())
            .referer(false)
            .user_agent(PROGRAM)
            .connect_timeout(CONNECT)
            .build()?;
        Ok(Web { client, rule })
    }

    /// An address made of numbers is never looked up as a name, so it has to be checked here.
    fn check(&self, url: &Url) -> Result<(), WebError> {
        let without_password = url.username().is_empty() && url.password().is_none();
        if !matches!(url.scheme(), "http" | "https") || !without_password {
            return Err(WebError::NotAnAddress);
        }
        let allowed = match url.host() {
            None => return Err(WebError::NotAnAddress),
            Some(Host::Domain(_)) => true,
            Some(Host::Ipv4(ip)) => (self.rule)(ip.into()),
            Some(Host::Ipv6(ip)) => (self.rule)(ip.into()),
        };
        allowed.then_some(()).ok_or(WebError::Blocked)
    }

    async fn follow(&self, mut url: Url) -> Result<Download, WebError> {
        for _ in 0..=MOST_REDIRECTS {
            self.check(&url)?;
            let request = self.client.get(url.clone());
            let request =
                request.header(ACCEPT, "text/html, application/pdf, text/plain, */*;q=0.1");
            let response = request.send().await.map_err(|error| reason(&error))?;
            let status = response.status();
            if status.is_redirection()
                && let Some(next) = response.headers().get(LOCATION)
            {
                let next = next.to_str().map_err(|_| WebError::NotAnAddress)?;
                url = url.join(next).map_err(|_| WebError::NotAnAddress)?;
                continue;
            }
            if !status.is_success() {
                return Err(WebError::Refused(status.as_u16()));
            }
            return download(&url, response).await;
        }
        Err(WebError::TooManyRedirects)
    }
}

#[async_trait]
impl GetPage for Web {
    async fn get(&self, address: &str) -> Result<Download, WebError> {
        let address = address.trim();
        // People and models leave out the beginning.
        let url = if address.contains("://") {
            Url::parse(address)
        } else {
            Url::parse(&format!("https://{address}"))
        };
        let url = url.map_err(|_| WebError::NotAnAddress)?;
        let result = timeout(TIME, self.follow(url)).await;
        result.unwrap_or(Err(WebError::TooSlow))
    }

    async fn ask(&self, request: Ask) -> Result<Reply, WebError> {
        self.check(&request.address)?;
        let sending = match &request.body {
            None => self.client.get(request.address),
            Some(body) => self.client.post(request.address).json(body),
        };
        let mut sending = sending.header(ACCEPT, "application/json, text/plain, */*;q=0.1");
        if let Some((name, secret)) = request.header {
            // So that it is left out wherever the request is shown.
            let secret = HeaderValue::from_str(&secret);
            let mut secret = secret.map_err(|_| WebError::NotAnAddress)?;
            secret.set_sensitive(true);
            sending = sending.header(name, secret);
        }
        let work = async {
            let response = sending.send().await.map_err(|error| reason(&error))?;
            Ok(Reply {
                status: response.status().as_u16(),
                bytes: body(response, MOST_ANSWER).await?,
            })
        };
        timeout(TIME, work).await.unwrap_or(Err(WebError::TooSlow))
    }
}

async fn download(url: &Url, response: Response) -> Result<Download, WebError> {
    let (kind, charset) = kind(response.headers());
    let mut bytes = body(response, MOST_BYTES).await?;
    let kind = match kind {
        Some(Said::Kind(kind)) => kind,
        // The website did not say what it is.
        _ if bytes.starts_with(b"%PDF") => Kind::Pdf,
        None => Kind::Html,
        Some(Said::SomethingElse) => return Err(WebError::WrongKind),
    };
    // What the website says about the letters counts more than what stands in the page. The mark at the beginning
    // tells every reader that this is UTF-8 now.
    if let Some(charset) = charset.filter(|_| kind != Kind::Pdf) {
        bytes = format!("\u{feff}{}", charset.decode(&bytes).0).into_bytes();
    }
    Ok(Download {
        address: url.to_string(),
        kind,
        bytes,
    })
}

/// Everything that a server sends, but never more than `most` bytes.
pub(crate) async fn body(mut response: Response, most: usize) -> Result<Vec<u8>, WebError> {
    let mut bytes = Vec::new();
    while let Some(more) = response.chunk().await.map_err(|error| reason(&error))? {
        if bytes.len() + more.len() > most {
            return Err(WebError::TooLarge);
        }
        bytes.extend_from_slice(&more);
    }
    Ok(bytes)
}

enum Said {
    Kind(Kind),
    SomethingElse,
}

/// What a website says about its page, and how the letters are saved.
fn kind(headers: &HeaderMap) -> (Option<Said>, Option<&'static Encoding>) {
    let said = headers.get(CONTENT_TYPE).map(HeaderValue::to_str);
    let Some(Ok(said)) = said else {
        return (None, None);
    };
    let said = said.to_ascii_lowercase();
    let (kind, more) = said.split_once(';').unwrap_or((&said, ""));
    let kind = match kind.trim() {
        "" => None,
        "text/html" | "application/xhtml+xml" => Some(Said::Kind(Kind::Html)),
        "application/pdf" => Some(Said::Kind(Kind::Pdf)),
        "application/json" => Some(Said::Kind(Kind::Text)),
        text if text.starts_with("text/") => Some(Said::Kind(Kind::Text)),
        _ => Some(Said::SomethingElse),
    };
    let charset = more.split(';').find_map(|part| {
        let (_, name) = part.split_once("charset=")?;
        Encoding::for_label(name.trim_matches(['"', '\'', ' ']).as_bytes())
    });
    (kind, charset)
}

pub(crate) fn reason(error: &reqwest::Error) -> WebError {
    if error.is_timeout() {
        return WebError::TooSlow;
    }
    // The resolver's own error is inside of several others.
    let mut inner: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(error) = inner {
        if error.is::<NotPublic>() {
            return WebError::Blocked;
        }
        inner = error.source();
    }
    WebError::Unreachable
}

/// Finds out where a name leads.
#[async_trait]
trait Names: Send + Sync {
    async fn look_up(&self, name: &str) -> std::io::Result<Vec<IpAddr>>;
}

struct System;

#[async_trait]
impl Names for System {
    async fn look_up(&self, name: &str) -> std::io::Result<Vec<IpAddr>> {
        let found = tokio::net::lookup_host((name, 0)).await?;
        Ok(found.map(|address| address.ip()).collect())
    }
}

/// Gives only addresses that may be opened. The connection goes to one of these and to no other.
struct Checked {
    names: Arc<dyn Names>,
    rule: Rule,
}

#[derive(Debug, thiserror::Error)]
#[error("this name does not lead to a public address")]
struct NotPublic;

impl Resolve for Checked {
    fn resolve(&self, name: Name) -> Resolving {
        let (names, rule) = (self.names.clone(), self.rule);
        Box::pin(async move {
            let mut found = names.look_up(name.as_str()).await?;
            found.retain(|ip| rule(*ip));
            if found.is_empty() {
                return Err(NotPublic.into());
            }
            // With 0, the usual port of http or https is used.
            let found = found.into_iter().map(|ip| SocketAddr::new(ip, 0));
            Ok(Box::new(found) as Addrs)
        })
    }
}

/// Is this address somewhere on the open internet? The lists are from IANA: "IPv4 Special-Purpose Address
/// Registry" and "IPv6 Special-Purpose Address Registry".
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let within = |network: [u8; 4], length: u32| {
        let mask = u32::MAX << (32 - length);
        ip.to_bits() & mask == Ipv4Addr::from(network).to_bits()
    };
    let special = [
        ([0, 0, 0, 0], 8),       // this computer
        ([10, 0, 0, 0], 8),      // private
        ([100, 64, 0, 0], 10),   // inside of an internet provider
        ([127, 0, 0, 0], 8),     // this computer
        ([169, 254, 0, 0], 16),  // this network, and the services of clouds that give out passwords
        ([172, 16, 0, 0], 12),   // private
        ([192, 0, 0, 0], 24),    // special purposes
        ([192, 0, 2, 0], 24),    // examples
        ([192, 88, 99, 0], 24),  // an old way to IPv6
        ([192, 168, 0, 0], 16),  // private
        ([198, 18, 0, 0], 15),   // measuring networks
        ([198, 51, 100, 0], 24), // examples
        ([203, 0, 113, 0], 24),  // examples
        ([224, 0, 0, 0], 4),     // many receivers at once
        ([240, 0, 0, 0], 4),     // never given out, and "everybody"
    ];
    !special
        .iter()
        .any(|&(network, length)| within(network, length))
}

/// All public addresses begin with 2000::/3. That leaves out this computer (::1), private networks, and the
/// ranges that hide an IPv4 address, such as ::ffff:127.0.0.1.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    let within = |network: [u16; 2], length: u32| {
        let start = ip.to_bits() >> 96;
        let network = (u128::from(network[0]) << 16) | u128::from(network[1]);
        start >> (32 - length) == network >> (32 - length)
    };
    let special = [
        ([0x2001, 0], 23),     // special purposes, and tunnels to IPv4
        ([0x2001, 0xdb8], 32), // examples
        ([0x2002, 0], 16),     // tunnels to IPv4
        ([0x3fff, 0], 20),     // examples
    ];
    within([0x2000, 0], 3)
        && !special
            .iter()
            .any(|&(network, length)| within(network, length))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn sec_04_only_public_addresses_are_allowed() {
        for blocked in [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "10.255.255.255",
            "100.64.0.1",
            "100.127.255.255",
            "127.0.0.1",
            "127.255.255.254",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.8",
            "192.0.2.1",
            "192.88.99.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.19.255.255",
            "198.51.100.7",
            "203.0.113.7",
            "224.0.0.1",
            "239.255.255.250",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:8.8.8.8",
            "::127.0.0.1",
            "64:ff9b::7f00:1",
            "64:ff9b:1::1",
            "100::1",
            "2001::1",
            "2001:db8::1",
            "2002:7f00:1::",
            "3fff::1",
            "5f00::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
        ] {
            assert!(!is_public(blocked.parse().unwrap()), "{blocked}");
        }
        for public in [
            "1.1.1.1",
            "8.8.8.8",
            "9.255.255.255",
            "11.0.0.0",
            "100.63.255.255",
            "100.128.0.0",
            "126.255.255.255",
            "128.0.0.0",
            "169.253.255.255",
            "172.15.255.255",
            "172.32.0.0",
            "192.167.255.255",
            "192.169.0.0",
            "198.17.255.255",
            "198.20.0.0",
            "223.255.255.255",
            "2001:4860:4860::8888",
            "2606:4700:4700::1111",
            "2a00:1450:4001::1",
            "3ffe::1",
        ] {
            assert!(is_public(public.parse().unwrap()), "{public}");
        }
    }

    /// Each name leads to the first of its addresses once, and then to the next one.
    #[derive(Default)]
    struct Book(Mutex<HashMap<String, Vec<IpAddr>>>);

    #[async_trait]
    impl Names for Book {
        async fn look_up(&self, name: &str) -> std::io::Result<Vec<IpAddr>> {
            let mut book = self.0.lock().unwrap();
            let left = book.get_mut(name).filter(|left| !left.is_empty());
            let left = left.ok_or(std::io::ErrorKind::NotFound)?;
            Ok(vec![left.remove(0)])
        }
    }

    /// In the tests, only this one counts as public. Linux and Windows have the other ones that begin with 127 too.
    fn only_one(ip: IpAddr) -> bool {
        ip == IpAddr::from([127, 0, 0, 1])
    }

    pub(crate) fn web(names: &[(&str, &[[u8; 4]])]) -> Web {
        let names = names.iter().map(|(name, addresses)| {
            let addresses = addresses.iter().map(|ip| IpAddr::from(*ip)).collect();
            ((*name).to_owned(), addresses)
        });
        Web::with(only_one, Arc::new(Book(Mutex::new(names.collect())))).unwrap()
    }

    /// A small web server. It gives these answers one after the other, and then says what it was asked.
    pub(crate) async fn server(
        ip: [u8; 4],
        answers: Vec<Vec<u8>>,
    ) -> (SocketAddr, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind(SocketAddr::from((ip, 0))).await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let mut asked = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().await.unwrap();
                asked.push(read_request(&mut stream).await);
                let _ = stream.write_all(&answer).await;
            }
            asked
        });
        (address, task)
    }

    /// The head and, if it says how long it is, the body.
    async fn read_request(stream: &mut tokio::net::TcpStream) -> String {
        let mut text = String::new();
        loop {
            let mut some = [0; 4096];
            let read = stream.read(&mut some).await.unwrap();
            text.push_str(&String::from_utf8_lossy(&some[..read]));
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                assert!(read > 0, "the request is not complete: {text}");
                continue;
            };
            let head = head.to_lowercase();
            let mut lines = head.lines();
            let length = lines.find_map(|line| line.strip_prefix("content-length: "));
            if body.len() >= length.map_or(0, |length| length.parse().unwrap()) || read == 0 {
                return text;
            }
        }
    }

    pub(crate) fn answer(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
        let length = body.len();
        let head = format!(
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n"
        );
        [head.as_bytes(), body].concat()
    }

    fn sends_to(address: &str) -> Vec<u8> {
        answer("302 Found", &format!("Location: {address}\r\n"), b"")
    }

    #[tokio::test]
    async fn sec_04_a_page_is_read_and_redirects_are_followed() {
        let page = answer("200 OK", "Content-Type: text/html\r\n", b"<p>Tea</p>");
        let (there, asked) = server([127, 0, 0, 1], vec![sends_to("/tea?a=1"), page]).await;
        let web = web(&[("tea.test", &[[127, 0, 0, 1]; 2])]);
        let address = format!("http://tea.test:{}/", there.port());
        let got = web.get(&address).await.unwrap();
        assert_eq!(got.address, format!("{address}tea?a=1"));
        assert_eq!(
            (got.kind, got.bytes.as_slice()),
            (Kind::Html, &b"<p>Tea</p>"[..])
        );
        let asked = asked.await.unwrap();
        assert!(asked[1].starts_with("GET /tea?a=1 "));
        // A website learns nothing about where the reader came from.
        assert!(!asked[1].to_lowercase().contains("referer"), "{}", asked[1]);
    }

    /// Each hop is checked, and nothing is even connected to.
    #[tokio::test]
    async fn sec_04_redirects_to_private_addresses_are_refused() {
        // A Mac has only the first address that begins with 127. There, trying to connect would end with
        // `Unreachable` and not with `Blocked`, so the test notices it as well.
        let secret = if cfg!(target_os = "macos") {
            None
        } else {
            Some(TcpListener::bind("127.0.0.2:0").await.unwrap())
        };
        let port = secret
            .as_ref()
            .map_or(8080, |secret| secret.local_addr().unwrap().port());
        for target in [
            format!("http://127.0.0.2:{port}/"),
            format!("//127.0.0.2:{port}/"),
            format!("http://2130706434:{port}/"), // the same as one number
            format!("http://0x7f.2:{port}/"),
            format!("http://[::ffff:127.0.0.2]:{port}/"),
            format!("http://private.test:{port}/"),
            "http://10.0.0.1/".into(),
            "http://169.254.169.254/latest/meta-data/".into(),
            "http://[::1]/".into(),
        ] {
            let (there, _) = server([127, 0, 0, 1], vec![sends_to(&target)]).await;
            let web = web(&[("private.test", &[[127, 0, 0, 2]])]);
            let got = web.get(&format!("http://{there}/")).await;
            assert_eq!(got, Err(WebError::Blocked), "{target}");
            // The same without a redirect.
            if target.starts_with("http") {
                let web = self::web(&[("private.test", &[[127, 0, 0, 2]])]);
                assert_eq!(web.get(&target).await, Err(WebError::Blocked), "{target}");
            }
        }
        if let Some(secret) = secret {
            let nobody = timeout(Duration::from_millis(50), secret.accept()).await;
            assert!(nobody.is_err(), "somebody connected");
        }
    }

    #[tokio::test]
    async fn sec_04_only_http_and_https_are_opened() {
        for target in [
            "file:///etc/passwd",
            "ftp://127.0.0.1/",
            "gopher://127.0.0.1/",
            "data:text/html,hello",
            "javascript:alert(1)",
            "http://user:password@127.0.0.1/",
            "http://user@127.0.0.1/",
            "https://",
            "",
            "two words",
        ] {
            let got = web(&[]).get(target).await;
            assert_eq!(got, Err(WebError::NotAnAddress), "{target}");
            if target.contains("://") && target != "https://" {
                let (there, _) = server([127, 0, 0, 1], vec![sends_to(target)]).await;
                let got = web(&[]).get(&format!("http://{there}/")).await;
                assert_eq!(got, Err(WebError::NotAnAddress), "{target}");
            }
        }
    }

    /// The name leads to a public address first, and to a private one a moment later (DNS rebinding). Every
    /// connection uses the address that was checked for it.
    #[tokio::test]
    async fn sec_04_a_name_that_changes_does_not_help() {
        let (there, asked) = server([127, 0, 0, 1], vec![sends_to("/again")]).await;
        let web = web(&[("changes.test", &[[127, 0, 0, 1], [127, 0, 0, 2]])]);
        let got = web
            .get(&format!("http://changes.test:{}/", there.port()))
            .await;
        assert_eq!(got, Err(WebError::Blocked));
        assert_eq!(asked.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn sec_04_limits_end_a_download() {
        let again = vec![sends_to("/"); MOST_REDIRECTS + 1];
        let (there, _) = server([127, 0, 0, 1], again).await;
        let got = web(&[]).get(&format!("http://{there}/")).await;
        assert_eq!(got, Err(WebError::TooManyRedirects));

        // It does not say how long it is.
        let mut endless = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
        endless.resize(MOST_BYTES + 1000, b'a');
        let (there, _) = server([127, 0, 0, 1], vec![endless]).await;
        let got = web(&[]).get(&format!("http://{there}/")).await;
        assert_eq!(got, Err(WebError::TooLarge));
    }

    #[tokio::test]
    async fn tool_01_the_kind_of_a_page_is_found() {
        let tea = "Grüner Tee";
        let latin = b"Gr\xfcner Tee";
        for (headers, body, expected) in [
            (
                "Content-Type: text/plain\r\n",
                tea.as_bytes(),
                Ok((Kind::Text, tea.into())),
            ),
            (
                "Content-Type: Text/HTML; Charset=\"ISO-8859-1\"\r\n",
                latin,
                Ok((Kind::Html, format!("\u{feff}{tea}"))),
            ),
            ("", b"%PDF-1.7", Ok((Kind::Pdf, "%PDF-1.7".to_owned()))),
            ("", b"<p>", Ok((Kind::Html, "<p>".to_owned()))),
            (
                "Content-Type: application/octet-stream\r\n",
                b"%PDF-1.7",
                Ok((Kind::Pdf, "%PDF-1.7".into())),
            ),
            (
                "Content-Type: image/png\r\n",
                b"...",
                Err(WebError::WrongKind),
            ),
        ] {
            let (there, _) = server([127, 0, 0, 1], vec![answer("200 OK", headers, body)]).await;
            let got = web(&[]).get(&format!("http://{there}/")).await;
            let got = got.map(|got| (got.kind, String::from_utf8(got.bytes).unwrap()));
            assert_eq!(got, expected, "{headers}");
        }
        let (there, _) = server([127, 0, 0, 1], vec![answer("404 Not Found", "", b"")]).await;
        let got = web(&[]).get(&format!("http://{there}/")).await;
        assert_eq!(got, Err(WebError::Refused(404)));
        let got = web(&[]).get("http://unknown.test/").await;
        assert_eq!(got, Err(WebError::Unreachable));
    }
}
