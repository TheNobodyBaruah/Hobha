//! Sends a stream to YouTube, over one connection after the other (LIV-08). Whoever makes the stream never waits for it: what
//! cannot be sent in time is left out.

use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use rustls_platform_verifier::BuilderVerifierExt;

use crate::flv::{Kind, Tag};
use crate::rtmp::Client;
use crate::steady::Steady;
use crate::{StreamAddress, StreamKey, lock};

/// How long a server may take to answer.
const ANSWER: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 15 });
/// If nothing can be sent for so long, the connection is dead.
const STALLS: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 10 });
/// After so long without a connection, Hobha gives up and asks the user.
const GIVE_UP: Duration = Duration::from_secs(if cfg!(test) { 4 } else { 60 });
/// Between two tries.
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 2000 });
/// How long the goodbye may take.
const GOODBYE: Duration = Duration::from_secs(2);
/// So many bytes go to the network at once. What is still here can be taken back, so this is small.
const AT_ONCE: usize = 64 * 1024;
/// If so much waits, in thousandths of a second, nothing is filled up any more, so that the network can catch up.
const FULL: i64 = 500;
/// If so much waits, in thousandths of a second, the connection is too slow, and the user hears of it.
const SLOW: i64 = 3000;
/// If so much waits, the oldest part is left out.
const TOO_MUCH: i64 = 8000;
/// So long after that, the connection still counts as slow, because the viewers have seen a jump.
const REMEMBER: Duration = Duration::from_secs(10);
/// The speed is measured over this time.
const MEASURE: Duration = Duration::from_secs(3);

/// A connection that never waits: if there is nothing to read or no room to write, it says [`ErrorKind::WouldBlock`].
pub trait Wire: Read + Write + Send {}

impl<T: Read + Write + Send> Wire for T {}

/// Opens connections. The app uses [`Encrypted`], and tests pretend.
pub trait Dial: Send + Sync {
    fn dial(&self, address: &StreamAddress) -> io::Result<Box<dyn Wire>>;
}

/// The real way to YouTube. The certificate of the server has to be right, as in a browser.
pub struct Encrypted;

impl Dial for Encrypted {
    fn dial(&self, address: &StreamAddress) -> io::Result<Box<dyn Wire>> {
        let config = ClientConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .and_then(BuilderVerifierExt::with_platform_verifier)
            .map_err(io::Error::other)?;
        encrypted(config.with_no_client_auth(), address.host(), 443)
    }
}

fn encrypted(config: ClientConfig, host: &str, port: u16) -> io::Result<Box<dyn Wire>> {
    let name = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;
    let secret = ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
    let mut last = io::Error::other("the address is not known");
    for address in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, ANSWER) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                stream.set_nonblocking(true)?;
                return Ok(Box::new(StreamOwned::new(secret, stream)));
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// How the stream gets to YouTube (LIV-08). This is only what Hobha sees: what YouTube thinks of it stands in YouTube
/// Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// For the first time.
    Connecting,
    Good,
    /// The internet connection is too slow, so a part waits or is left out.
    Slow,
    /// It broke off, and Hobha tries again. The reason is for people to read.
    Again(String),
    /// Hobha has given up until the user wants to try again.
    Lost(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub link: Link,
    /// How fast it is sent, in thousands of bits per second.
    pub speed: u32,
}

/// What waits for the network.
pub(crate) struct Line(Mutex<Inside>);

struct Inside {
    /// How many bits one second of pictures has (LIV-05).
    rate: u32,
    /// What every connection needs first.
    setup: Vec<Tag>,
    waiting: VecDeque<Tag>,
    /// Something was left out, so the next picture has to be a fresh one.
    broken: bool,
    /// When it was last left out because the network was too slow.
    left_out: Option<Instant>,
    /// Nothing more comes.
    over: bool,
    /// The user wants to try again.
    again: bool,
    link: Link,
    /// How much was sent, and when it was counted.
    sent: VecDeque<(Instant, usize)>,
}

impl Inside {
    fn span(&self) -> i64 {
        match (self.waiting.front(), self.waiting.back()) {
            (Some(first), Some(last)) => last.at - first.at,
            _ => 0,
        }
    }

    fn clear(&mut self) {
        self.waiting.clear();
        self.broken = true;
    }

    /// The next one that can be sent. After a gap, that is a fresh picture, and nothing before it.
    fn next(&mut self) -> Option<Tag> {
        while let Some(tag) = self.waiting.pop_front() {
            if !self.broken || tag.kind == (Kind::Picture { fresh: true }) {
                self.broken = false;
                return Some(tag);
            }
        }
        None
    }
}

impl Line {
    pub fn new(setup: Vec<Tag>, rate: u32) -> Line {
        Line(Mutex::new(Inside {
            rate,
            setup,
            waiting: VecDeque::new(),
            broken: true,
            left_out: None,
            over: false,
            again: false,
            link: Link::Connecting,
            sent: VecDeque::new(),
        }))
    }

    pub fn push(&self, tag: Tag) {
        let mut inside = lock(&self.0);
        inside.waiting.push_back(tag);
        if inside.span() > TOO_MUCH {
            // From the newest fresh picture on, so that the stream is on time again.
            let fresh = Kind::Picture { fresh: true };
            let newest = inside.waiting.iter().rposition(|tag| tag.kind == fresh);
            match newest {
                Some(0) | None => inside.waiting.clear(),
                Some(newest) => drop(inside.waiting.drain(..newest)),
            }
            inside.broken = true;
            inside.left_out = Some(Instant::now());
        }
    }

    /// Nobody gets what still waits here (LIV-07). Says where that began.
    pub fn cut(&self) -> Option<i64> {
        let mut inside = lock(&self.0);
        let first = inside.waiting.front().map(|tag| tag.at);
        inside.clear();
        first
    }

    /// Nothing more comes. What waits is still sent.
    pub fn finish(&self) {
        lock(&self.0).over = true;
    }

    pub fn try_again(&self) {
        lock(&self.0).again = true;
    }

    pub fn health(&self) -> Health {
        let inside = lock(&self.0);
        let recent = inside.sent.iter().filter(|(at, _)| at.elapsed() < MEASURE);
        let bytes: usize = recent.map(|(_, bytes)| bytes).sum();
        let left_out = inside.left_out.is_some_and(|at| at.elapsed() < REMEMBER);
        let link = match &inside.link {
            Link::Good if left_out || inside.span() > SLOW => Link::Slow,
            link => link.clone(),
        };
        Health {
            link,
            speed: u32::try_from(bytes * 8 / MEASURE.as_millis() as usize).unwrap_or(u32::MAX),
        }
    }

    fn is(&self, link: Link) {
        lock(&self.0).link = link;
    }

    fn is_over(&self) -> bool {
        lock(&self.0).over
    }

    fn count(&self, bytes: usize) {
        let mut inside = lock(&self.0);
        inside.sent.push_back((Instant::now(), bytes));
        while inside
            .sent
            .front()
            .is_some_and(|(at, _)| at.elapsed() > MEASURE)
        {
            inside.sent.pop_front();
        }
    }
}

/// Why a connection is over.
enum End {
    /// Everything was sent.
    Done,
    Broken(String),
    /// The server does not want this stream.
    Refused(String),
}

/// Sends until the line is over. Runs on a thread of its own.
pub(crate) fn send(line: &Line, dial: &dyn Dial, address: &StreamAddress, key: &StreamKey) {
    let mut without = Instant::now();
    let mut worked = false;
    loop {
        let mut streamed = false;
        let end = connection(line, dial, address, key, &mut streamed);
        if streamed {
            (worked, without) = (true, Instant::now());
        }
        let (why, gives_up) = match end {
            End::Done => return,
            End::Broken(why) => (why, false),
            // Later it can mean that YouTube has not noticed yet that the old connection is gone.
            End::Refused(why) => (why, !worked),
        };
        // The key is not in it, see `Client::why`.
        eprintln!("The connection of the stream broke off: {why}");
        if line.is_over() {
            return;
        }
        if gives_up || without.elapsed() > GIVE_UP {
            line.is(Link::Lost(why));
            loop {
                let mut inside = lock(&line.0);
                if inside.over {
                    return;
                }
                if std::mem::take(&mut inside.again) {
                    inside.link = Link::Connecting;
                    break;
                }
                drop(inside);
                thread::sleep(Duration::from_millis(50));
            }
            without = Instant::now();
        } else {
            line.is(Link::Again(why));
            thread::sleep(AGAIN);
        }
    }
}

fn connection(
    line: &Line,
    dial: &dyn Dial,
    address: &StreamAddress,
    key: &StreamKey,
    streamed: &mut bool,
) -> End {
    let broken = |error: &io::Error| End::Broken(why(error));
    let mut wire = match dial.dial(address) {
        Ok(wire) => wire,
        Err(error) => return broken(&error),
    };
    let mut client = Client::new(address, key.clone());
    let (begun, mut moved) = (Instant::now(), Instant::now());
    let mut first = None;
    let mut steady = Steady::new(lock(&line.0).rate);
    let mut goodbye: Option<Instant> = None;
    let mut read = vec![0; 16 * 1024];
    loop {
        let mut idle = true;
        match wire.read(&mut read) {
            Ok(0) => return End::Broken("YouTube has closed the connection.".into()),
            Ok(count) => {
                idle = false;
                if let Err(why) = client.hears(&read[..count]) {
                    return End::Refused(why);
                }
            }
            Err(error) if waits(&error) => {}
            Err(error) => return broken(&error),
        }
        if client.streams() {
            if !*streamed {
                *streamed = true;
                let mut inside = lock(&line.0);
                inside.link = Link::Good;
                inside.broken = true;
            }
        } else if begun.elapsed() > ANSWER {
            return End::Broken("YouTube did not answer.".into());
        } else if line.is_over() {
            return End::Done;
        }
        while client.streams() && client.out().len() < AT_ONCE {
            let mut inside = lock(&line.0);
            let Some(tag) = inside.next() else {
                if inside.over && goodbye.is_none() {
                    goodbye = Some(Instant::now());
                    client.end();
                }
                break;
            };
            // Every connection counts from zero.
            let begins = *first.get_or_insert_with(|| {
                for tag in &inside.setup {
                    client.send(tag, 0);
                }
                tag.at
            });
            let others_wait = inside.span() > FULL;
            drop(inside);
            let at = u32::try_from(tag.at - begins).unwrap_or(0);
            let body = match tag.kind {
                Kind::Picture { .. } => steady.fill(&tag, others_wait),
                _ => tag.body.clone(),
            };
            client.send(&Tag { body, ..tag }, at);
        }
        if client.out().is_empty() {
            moved = Instant::now();
            // What is encrypted already can still wait here.
            match wire.flush() {
                Ok(()) if goodbye.is_some() => return End::Done,
                Err(error) if !waits(&error) => return broken(&error),
                _ => {}
            }
        } else {
            match wire.write(client.out()) {
                Ok(count) => {
                    idle = false;
                    moved = Instant::now();
                    client.out().drain(..count);
                    line.count(count);
                }
                Err(error) if waits(&error) => {}
                Err(error) => return broken(&error),
            }
        }
        if goodbye.is_some_and(|since| since.elapsed() > GOODBYE) {
            return End::Done;
        }
        if moved.elapsed() > STALLS {
            return End::Broken("Nothing more could be sent.".into());
        }
        if idle {
            thread::sleep(Duration::from_millis(4));
        }
    }
}

fn waits(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

/// For people to read. The key was never given to whatever fails here.
fn why(error: &io::Error) -> String {
    let inner = error.get_ref().and_then(|inner| inner.downcast_ref());
    if let Some(rustls::Error::InvalidCertificate(_)) = inner {
        return "The server could not prove that it is YouTube, so nothing was sent.".into();
    }
    format!("YouTube cannot be reached: {error}.")
}

#[cfg(test)]
pub(crate) mod youtube {
    //! A pretended YouTube on this computer.

    use std::net::{SocketAddr, TcpListener};
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::rtmp::Message;
    use crate::rtmp::server::{Mood, Server};

    pub const KEY: &str = "test-SECR-ETke-yabc-defg";

    pub fn address() -> StreamAddress {
        StreamAddress::new("rtmps://a.rtmps.youtube.com/live2").unwrap()
    }

    /// Without encryption, so that the tests can look at what is sent.
    pub struct Here(pub SocketAddr);

    impl Dial for Here {
        fn dial(&self, _: &StreamAddress) -> io::Result<Box<dyn Wire>> {
            let stream = TcpStream::connect_timeout(&self.0, ANSWER)?;
            stream.set_nonblocking(true)?;
            Ok(Box::new(stream))
        }
    }

    /// What each connection sent, and the commands in it.
    #[derive(Default, Clone)]
    pub struct Got {
        pub commands: Vec<String>,
        pub messages: Vec<Message>,
    }

    pub struct YouTube {
        pub address: SocketAddr,
        pub got: Arc<Mutex<Vec<Got>>>,
        pub mood: Arc<Mutex<Mood>>,
        /// Ends the connection, and takes no new one while it is set.
        pub gone: Arc<AtomicBool>,
        /// Reads nothing more.
        pub stuck: Arc<AtomicBool>,
    }

    impl YouTube {
        pub fn open() -> YouTube {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let youtube = YouTube {
                address: listener.local_addr().unwrap(),
                got: Arc::default(),
                mood: Arc::new(Mutex::new(Mood::Takes)),
                gone: Arc::default(),
                stuck: Arc::default(),
            };
            let (got, mood) = (youtube.got.clone(), youtube.mood.clone());
            let (gone, stuck) = (youtube.gone.clone(), youtube.stuck.clone());
            // It ends with the program.
            thread::spawn(move || {
                for stream in listener.incoming() {
                    let stream = stream.unwrap();
                    if !gone.load(Ordering::Relaxed) {
                        let server = Server::new(*lock(&mood));
                        let (got, gone, stuck) = (got.clone(), gone.clone(), stuck.clone());
                        thread::spawn(move || serve(stream, server, &got, &gone, &stuck));
                    }
                }
            });
            youtube
        }

        pub fn dial(&self) -> Arc<dyn Dial> {
            Arc::new(Here(self.address))
        }

        pub fn all(&self) -> Vec<Got> {
            lock(&self.got).clone()
        }
    }

    fn serve(
        mut stream: TcpStream,
        mut server: Server,
        got: &Mutex<Vec<Got>>,
        gone: &AtomicBool,
        stuck: &AtomicBool,
    ) {
        stream
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let number = {
            let mut got = lock(got);
            got.push(Got::default());
            got.len() - 1
        };
        let mut bytes = vec![0; 64 * 1024];
        while !gone.load(Ordering::Relaxed) {
            if stuck.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(20));
                continue;
            }
            match stream.read(&mut bytes) {
                Ok(0) => return,
                Ok(count) => server.hears(&bytes[..count]),
                Err(error) if waits(&error) || error.kind() == ErrorKind::TimedOut => continue,
                Err(_) => return,
            }
            let _ = stream.write_all(&std::mem::take(&mut server.out));
            let mut got = lock(got);
            let mine = &mut got[number];
            mine.messages.append(&mut server.got);
            mine.commands = server
                .commands
                .iter()
                .map(|(name, _)| name.clone())
                .collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::youtube::{KEY, YouTube, address};
    use super::*;
    use crate::rtmp::server::Mood;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn picture(number: i64, size: usize) -> Tag {
        let mut body = vec![0; size];
        body[..8].copy_from_slice(&number.to_le_bytes());
        Tag {
            kind: Kind::Picture {
                fresh: number % 10 == 0,
            },
            at: 5000 + number * 33,
            body: body.into(),
        }
    }

    fn number(body: &[u8]) -> i64 {
        i64::from_le_bytes(*body.first_chunk().unwrap())
    }

    /// A line whose setup can be recognized, and the thread that sends it.
    struct Trial {
        line: Arc<Line>,
        sends: thread::JoinHandle<()>,
    }

    impl Trial {
        /// Nothing is filled up, so the tests know every byte.
        fn new(dial: Arc<dyn Dial>) -> Trial {
            Trial::steady(dial, 0)
        }

        fn steady(dial: Arc<dyn Dial>, rate: u32) -> Trial {
            let setup = Tag {
                kind: Kind::PictureSetup,
                at: 0,
                body: [99; 8].into(),
            };
            let line = Arc::new(Line::new(vec![setup], rate));
            let sends = {
                let line = line.clone();
                let key = StreamKey::new(KEY).unwrap();
                thread::spawn(move || send(&line, &*dial, &address(), &key))
            };
            Trial { line, sends }
        }

        fn until(&self, is_so: impl Fn(&Link) -> bool) -> Link {
            for _ in 0..1500 {
                let link = self.line.health().link;
                if is_so(&link) {
                    return link;
                }
                thread::sleep(ms(10));
            }
            panic!("it did not happen: {:?}", self.line.health());
        }
    }

    #[test]
    fn liv_08_everything_is_sent_and_then_hobha_says_goodbye() {
        let youtube = YouTube::open();
        let trial = Trial::new(youtube.dial());
        trial.until(|link| *link == Link::Good);
        for n in 3..50 {
            trial.line.push(picture(n, 5000));
        }
        trial.line.finish();
        trial.sends.join().unwrap();
        thread::sleep(ms(100));
        let all = youtube.all();
        assert_eq!(all.len(), 1);
        let (first, rest) = all[0].messages.split_first().unwrap();
        assert_eq!(first.body, [99; 8], "players need this first");
        let numbers: Vec<i64> = rest.iter().map(|one| number(&one.body)).collect();
        // Those before the first fresh picture cannot be shown.
        assert_eq!(numbers, (10..50).collect::<Vec<_>>());
        assert_eq!((rest[0].at, rest[1].at), (0, 33));
        assert_eq!(all[0].commands.last().unwrap(), "deleteStream");
    }

    /// The sign above every screen shows this speed too.
    #[test]
    fn liv_05_small_pictures_arrive_as_large_as_the_stream_should_be() {
        let youtube = YouTube::open();
        let trial = Trial::steady(youtube.dial(), 8_000_000);
        trial.until(|link| *link == Link::Good);
        for n in 0..60 {
            trial.line.push(picture(n, 100));
            thread::sleep(ms(5));
        }
        thread::sleep(ms(300));
        let sizes: Vec<usize> = youtube.all()[0].messages[1..]
            .iter()
            .map(|one| one.body.len())
            .collect();
        assert_eq!(sizes.len(), 60);
        assert!(sizes[1..].iter().all(|size| *size == 33_000), "{sizes:?}");
        assert!(
            trial.line.health().speed > 5000,
            "{:?}",
            trial.line.health()
        );
    }

    /// Filling up would only push real pictures out.
    #[test]
    fn liv_08_while_much_waits_for_the_network_nothing_is_filled_up() {
        let youtube = YouTube::open();
        let trial = Trial::steady(youtube.dial(), 8_000_000);
        trial.until(|link| *link == Link::Good);
        // All at once, as after a time in which the network stood still.
        let pictures = (0..200).map(|n| picture(n, 100));
        lock(&trial.line.0).waiting.extend(pictures);
        thread::sleep(ms(500));
        let all = youtube.all();
        let sizes: Vec<usize> = all[0].messages[1..]
            .iter()
            .map(|one| one.body.len())
            .collect();
        assert_eq!(sizes.len(), 200);
        assert!(sizes[..180].iter().all(|size| *size == 100), "{sizes:?}");
        assert!(sizes[185..].iter().all(|size| *size == 33_000), "{sizes:?}");
    }

    #[test]
    fn liv_08_after_a_short_drop_it_goes_on_with_a_fresh_picture() {
        let youtube = YouTube::open();
        let trial = Trial::new(youtube.dial());
        trial.until(|link| *link == Link::Good);
        (0..25).for_each(|n| trial.line.push(picture(n, 1000)));
        thread::sleep(ms(300));
        youtube.gone.store(true, Ordering::Relaxed);
        let link = trial.until(|link| matches!(link, Link::Again(_)));
        (25..40).for_each(|n| trial.line.push(picture(n, 1000)));
        youtube.gone.store(false, Ordering::Relaxed);
        trial.until(|link| *link == Link::Good);
        (40..60).for_each(|n| trial.line.push(picture(n, 1000)));
        thread::sleep(ms(300));
        let all = youtube.all();
        let again = &all.last().unwrap().messages;
        assert!(all.len() > 1, "{link:?}");
        assert_eq!((&again[0].body[..], again[0].at), (&[99; 8][..], 0));
        assert_eq!((number(&again[1].body), again[1].at), (30, 0));
        assert_eq!(number(&again.last().unwrap().body), 59);
    }

    #[test]
    fn liv_08_without_a_server_hobha_gives_up_and_tries_again_when_asked() {
        let youtube = YouTube::open();
        youtube.gone.store(true, Ordering::Relaxed);
        let trial = Trial::new(youtube.dial());
        trial.until(|link| matches!(link, Link::Again(_)));
        trial.until(|link| matches!(link, Link::Lost(_)));
        youtube.gone.store(false, Ordering::Relaxed);
        thread::sleep(ms(400));
        assert!(matches!(trial.line.health().link, Link::Lost(_)));
        trial.line.try_again();
        trial.until(|link| *link == Link::Good);
    }

    #[test]
    fn sec_01_a_refused_key_ends_the_tries_at_once_and_is_not_repeated() {
        let youtube = YouTube::open();
        *lock(&youtube.mood) = Mood::Refuses;
        let trial = Trial::new(youtube.dial());
        let link = trial.until(|link| matches!(link, Link::Lost(_)));
        assert!(!format!("{link:?}").contains("SECR"), "{link:?}");
        thread::sleep(ms(500));
        assert_eq!(
            youtube.all().len(),
            1,
            "a wrong key is not sent again and again"
        );
    }

    /// Nobody waits for the network: neither the encoder nor the recording.
    #[test]
    fn liv_08_a_network_that_stands_still_holds_nobody_up() {
        let youtube = YouTube::open();
        let trial = Trial::new(youtube.dial());
        trial.until(|link| *link == Link::Good);
        youtube.stuck.store(true, Ordering::Relaxed);
        let begun = Instant::now();
        for n in 0..600 {
            trial.line.push(picture(n, 100_000)); // 60 MB, which is more than any network takes at once
        }
        assert!(begun.elapsed() < ms(1000));
        let waiting = lock(&trial.line.0).span();
        assert!(waiting <= TOO_MUCH, "{waiting}");
        assert_eq!(trial.line.health().link, Link::Slow);
        trial.until(|link| matches!(link, Link::Again(_)));
    }

    #[test]
    fn liv_07_a_cut_also_takes_back_what_waits_for_the_network() {
        let youtube = YouTube::open();
        let trial = Trial::new(youtube.dial());
        trial.until(|link| *link == Link::Good);
        youtube.stuck.store(true, Ordering::Relaxed);
        (0..200).for_each(|n| trial.line.push(picture(n, 200_000)));
        thread::sleep(ms(300));
        let first = trial.line.cut().unwrap();
        // The holding screen in the middle of its group, and then from its beginning.
        (1005..1030).for_each(|n| trial.line.push(picture(n, 1000)));
        youtube.stuck.store(false, Ordering::Relaxed);
        thread::sleep(ms(800));
        let all = youtube.all();
        let numbers: Vec<i64> = all[0].messages[1..]
            .iter()
            .map(|one| number(&one.body))
            .collect();
        let sent = numbers.iter().filter(|n| **n < 1000).max().unwrap();
        assert!(5000 + sent * 33 < first, "{sent} {first}");
        let after: Vec<i64> = numbers.into_iter().filter(|n| *n >= 1000).collect();
        assert_eq!(after, (1010..1030).collect::<Vec<_>>());
    }

    /// Somebody between Hobha and YouTube could read the key, if Hobha trusted every certificate.
    #[test]
    fn sec_01_a_server_that_cannot_prove_who_it_is_gets_nothing() {
        let own = rcgen::generate_simple_self_signed(vec!["a.rtmps.youtube.com".into()]).unwrap();
        let key = own.signing_key.serialize_der();
        let server = rustls::ServerConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![own.cert.der().clone()], key.try_into().unwrap())
            .unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let heard = Arc::new(Mutex::new(Vec::<u8>::new()));
        {
            let heard = heard.clone();
            thread::spawn(move || {
                for stream in listener.incoming() {
                    let secret = rustls::ServerConnection::new(Arc::new(server.clone())).unwrap();
                    let mut secret = StreamOwned::new(secret, stream.unwrap());
                    let mut bytes = [0; 4096];
                    while let Ok(count @ 1..) = secret.read(&mut bytes) {
                        lock(&heard).extend(&bytes[..count]);
                    }
                }
            });
        }
        /// The name is right, but the computer does not know who signed the certificate.
        struct ToHere(u16, Option<rustls::pki_types::CertificateDer<'static>>);
        impl Dial for ToHere {
            fn dial(&self, address: &StreamAddress) -> io::Result<Box<dyn Wire>> {
                let builder = ClientConfig::builder_with_provider(Arc::new(default_provider()))
                    .with_safe_default_protocol_versions()
                    .unwrap();
                let config = match &self.1 {
                    Some(trusted) => {
                        let mut roots = rustls::RootCertStore::empty();
                        roots.add(trusted.clone()).unwrap();
                        builder.with_root_certificates(roots)
                    }
                    None => builder.with_platform_verifier().unwrap(),
                };
                let config = config.with_no_client_auth();
                let name = ServerName::try_from(address.host().to_owned()).unwrap();
                let secret = ClientConnection::new(Arc::new(config), name).unwrap();
                let stream = TcpStream::connect(("127.0.0.1", self.0))?;
                stream.set_nonblocking(true)?;
                Ok(Box::new(StreamOwned::new(secret, stream)))
            }
        }
        let trial = Trial::new(Arc::new(ToHere(port, None)));
        let link = trial.until(|link| matches!(link, Link::Again(_) | Link::Lost(_)));
        let said = format!("{link:?}");
        assert!(
            said.contains("could not prove that it is YouTube"),
            "{said}"
        );
        trial.line.finish();
        trial.sends.join().unwrap();
        assert!(lock(&heard).is_empty());

        // The same server, once its certificate is trusted: then it gets the greeting. So the test above means something.
        let trusted = Trial::new(Arc::new(ToHere(port, Some(own.cert.der().clone()))));
        for _ in 0..200 {
            if lock(&heard).len() > 1000 {
                break;
            }
            thread::sleep(ms(10));
        }
        assert_eq!(lock(&heard)[0], 3);
        trusted.line.finish();
        trusted.sends.join().unwrap();
    }
}
