//! RTMP, the language in which YouTube takes a stream (LIV-01). Only the few sentences that are needed to send one.
//!
//! Nothing here knows a network: [`Client`] says which bytes have to be sent, and is told which bytes came. Written after
//! <https://rtmp.veriskope.com/docs/spec/>, with the commands in the same order as ffmpeg.

use std::collections::HashMap;
use std::io;

use crate::flv::{Kind, Tag};
use crate::{StreamAddress, StreamKey};

/// Every message is cut into pieces, so that a large picture does not hold up the sound. This is how large ours are.
const PIECE: usize = 4096;
/// Nothing that a server says to us is longer.
const MOST: usize = 1_000_000;
/// What both sides send first, apart from one byte with the version.
const GREETING: usize = 1536;

// Kinds of messages.
const SET_PIECE: u8 = 1;
const RECEIVED: u8 = 3;
const CONTROL: u8 = 4;
const WINDOW: u8 = 5;
const INFO: u8 = 18;
const COMMAND: u8 = 20;

/// The numbers that we give to our commands. Their answers have the same ones.
const CONNECT: f64 = 1.0;
const CREATE: f64 = 4.0;

/// The values of AMF0, in which commands are written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    Is(bool),
    Text(String),
    Object(Vec<(String, Value)>),
    Nothing,
}

impl Value {
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// A field of an object.
    fn field(&self, name: &str) -> Option<&str> {
        let Value::Object(fields) = self else {
            return None;
        };
        fields.iter().find(|(key, _)| key == name)?.1.text()
    }

    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Value::Number(number) => {
                out.push(0);
                out.extend(number.to_be_bytes());
            }
            Value::Is(is) => out.extend([1, u8::from(*is)]),
            Value::Text(text) => {
                out.push(2);
                write_name(text, out);
            }
            Value::Object(fields) => {
                out.push(3);
                for (name, value) in fields {
                    write_name(name, out);
                    value.write(out);
                }
                out.extend([0, 0, 9]);
            }
            Value::Nothing => out.push(5),
        }
    }

    /// `deep`: how many more objects may be inside of each other.
    fn read(from: &mut &[u8], deep: u8) -> Option<Value> {
        match take(from, 1)?[0] {
            0 => Some(Value::Number(f64::from_be_bytes(
                take(from, 8)?.try_into().ok()?,
            ))),
            1 => Some(Value::Is(take(from, 1)?[0] != 0)),
            2 => Some(Value::Text(read_name(from)?)),
            kind @ (3 | 8) => {
                if kind == 8 {
                    take(from, 4)?; // how many there are, which is not always true
                }
                let mut fields = Vec::new();
                loop {
                    let name = read_name(from)?;
                    if name.is_empty() && from.first() == Some(&9) {
                        take(from, 1)?;
                        return Some(Value::Object(fields));
                    }
                    fields.push((name, Value::read(from, deep.checked_sub(1)?)?));
                }
            }
            5 | 6 => Some(Value::Nothing),
            _ => None,
        }
    }
}

fn take<'a>(from: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (first, rest) = from.split_at_checked(count)?;
    *from = rest;
    Some(first)
}

fn write_name(text: &str, out: &mut Vec<u8>) {
    let length = u16::try_from(text.len()).unwrap_or(0);
    out.extend(length.to_be_bytes());
    out.extend(&text.as_bytes()[..length.into()]);
}

fn read_name(from: &mut &[u8]) -> Option<String> {
    let length = u16::from_be_bytes(take(from, 2)?.try_into().ok()?);
    Some(String::from_utf8_lossy(take(from, length.into())?).into_owned())
}

/// The values of a command.
pub(crate) fn read_values(mut from: &[u8]) -> Vec<Value> {
    std::iter::from_fn(|| Value::read(&mut from, 8)).collect()
}

pub(crate) fn values(values: &[Value]) -> Vec<u8> {
    let mut out = Vec::new();
    for value in values {
        value.write(&mut out);
    }
    out
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

/// A whole message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Message {
    pub kind: u8,
    pub at: u32,
    pub stream: u32,
    pub body: Vec<u8>,
}

/// Cuts a message into pieces. `way` is from 2 to 63: messages with the same one never mix.
pub(crate) fn write_message(way: u8, message: &Message, out: &mut Vec<u8>) {
    let Message {
        kind,
        at,
        stream,
        body,
    } = message;
    // A moment after 4.6 hours does not fit into three bytes. It then stands behind the head of every piece.
    let long = *at >= 0xff_ffff;
    out.push(way);
    out.extend(&(*at).min(0xff_ffff).to_be_bytes()[1..]);
    out.extend(&u32::try_from(body.len()).unwrap_or(0).to_be_bytes()[1..]);
    out.push(*kind);
    out.extend(stream.to_le_bytes());
    if long {
        out.extend(at.to_be_bytes());
    }
    for (number, piece) in body.chunks(PIECE).enumerate() {
        if number > 0 {
            out.push(0xc0 | way);
            if long {
                out.extend(at.to_be_bytes());
            }
        }
        out.extend(piece);
    }
}

/// Puts the pieces together that the other side sends.
pub(crate) struct Pieces {
    piece: usize,
    ways: HashMap<u32, Way>,
    unread: Vec<u8>,
}

#[derive(Default)]
struct Way {
    at: u32,
    /// How much later each message is than the one before it.
    step: u32,
    long: bool,
    length: usize,
    kind: u8,
    stream: u32,
    body: Vec<u8>,
}

impl Default for Pieces {
    fn default() -> Pieces {
        Pieces {
            piece: 128, // until the other side says something else
            ways: HashMap::new(),
            unread: Vec::new(),
        }
    }
}

impl Pieces {
    /// The messages that are whole now.
    pub fn read(&mut self, bytes: &[u8]) -> io::Result<Vec<Message>> {
        self.unread.extend(bytes);
        let mut messages = Vec::new();
        let unread = std::mem::take(&mut self.unread);
        let mut rest = &unread[..];
        loop {
            let mut from = rest;
            let Some(whole) = self.read_piece(&mut from)? else {
                self.unread = rest.to_vec(); // the end of it has not come yet
                return Ok(messages);
            };
            rest = from;
            let Some(message) = whole else {
                continue;
            };
            if let (SET_PIECE, Some(size)) = (message.kind, number(&message.body)) {
                self.piece = (size as usize).clamp(1, MOST);
            }
            messages.push(message);
        }
    }

    /// Nothing if it is not all there. Then nothing has changed.
    fn read_piece(&mut self, from: &mut &[u8]) -> io::Result<Option<Option<Message>>> {
        let Some((form, number, head, long)) = read_head(from) else {
            return Ok(None);
        };
        let way = self.ways.entry(number).or_default();
        let is_new = way.body.is_empty();
        let length = match form {
            0 | 1 => u32::from_be_bytes([0, head[3], head[4], head[5]]) as usize,
            _ => way.length,
        };
        if length > MOST {
            return Err(io::Error::other(
                "the server sent a message that is too long",
            ));
        }
        // Whether a moment stands behind a short head depends on the one before it.
        let has_long = if form == 3 { way.long } else { long };
        let extra = if has_long {
            let Some(extra) = take(from, 4) else {
                return Ok(None);
            };
            Some(u32::from_be_bytes([extra[0], extra[1], extra[2], extra[3]]))
        } else {
            None
        };
        let count = self.piece.min(length - way.body.len().min(length));
        let Some(part) = take(from, count) else {
            return Ok(None);
        };
        if form < 3 {
            let short = u32::from_be_bytes([0, head[0], head[1], head[2]]);
            way.step = extra.unwrap_or(short);
            way.long = long;
        }
        if form < 2 {
            way.length = length;
            way.kind = head[6];
        }
        if form == 0 {
            way.stream = u32::from_le_bytes([head[7], head[8], head[9], head[10]]);
            way.at = way.step;
        } else if is_new {
            way.at = way.at.wrapping_add(way.step);
        }
        way.body.extend(part);
        if way.body.len() < way.length {
            return Ok(Some(None));
        }
        Ok(Some(Some(Message {
            kind: way.kind,
            at: way.at,
            stream: way.stream,
            body: std::mem::take(&mut way.body),
        })))
    }
}

/// The form of a piece, its way, its head, and whether its moment is a long one.
fn read_head<'a>(from: &mut &'a [u8]) -> Option<(u8, u32, &'a [u8], bool)> {
    let first = take(from, 1)?[0];
    let number = match first & 0x3f {
        0 => u32::from(take(from, 1)?[0]) + 64,
        1 => {
            let two = take(from, 2)?;
            u32::from(two[1]) * 256 + u32::from(two[0]) + 64
        }
        number => u32::from(number),
    };
    let form = first >> 6;
    let head = take(from, [11, 7, 3, 0][usize::from(form)])?;
    Some((form, number, head, head.starts_with(&[0xff; 3])))
}

fn number(bytes: &[u8]) -> Option<u32> {
    let four = bytes.first_chunk::<4>()?;
    Some(u32::from_be_bytes(*four))
}

/// How far the conversation with the server is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Greets,
    Connects,
    Creates,
    Asks,
    Streams,
}

pub(crate) struct Client {
    app: String,
    address: String,
    key: StreamKey,
    step: Step,
    /// The number that the server gave to our stream.
    stream: u32,
    greeting: Vec<u8>,
    pieces: Pieces,
    out: Vec<u8>,
    /// The server wants to hear each time so many bytes have come.
    window: u64,
    received: u64,
    told: u64,
}

impl Client {
    pub fn new(address: &StreamAddress, key: StreamKey) -> Client {
        // "3" is the version. The rest may be anything, and then the server repeats it.
        let mut out = vec![3];
        out.extend([0; GREETING]);
        Client {
            app: address.app().into(),
            address: format!("rtmps://{}:443/{}", address.host(), address.app()),
            key,
            step: Step::Greets,
            stream: 0,
            greeting: Vec::new(),
            pieces: Pieces::default(),
            out,
            window: u64::MAX,
            received: 0,
            told: 0,
        }
    }

    /// What has to be sent now.
    pub fn out(&mut self) -> &mut Vec<u8> {
        &mut self.out
    }

    /// The server takes pictures and sounds.
    pub fn streams(&self) -> bool {
        self.step == Step::Streams
    }

    /// These bytes came. If the server refuses the stream, this fails with its words, but never with the key in them.
    pub fn hears(&mut self, mut bytes: &[u8]) -> Result<(), String> {
        self.received += bytes.len() as u64;
        if self.step == Step::Greets {
            // Its version, its greeting, and a copy of ours.
            let missing = 1 + 2 * GREETING - self.greeting.len();
            let (first, rest) = bytes.split_at(missing.min(bytes.len()));
            self.greeting.extend(first);
            if first.len() < missing {
                return Ok(());
            }
            if self.greeting[0] != 3 {
                return Err("The server does not speak RTMP.".into());
            }
            bytes = rest;
            self.out.extend(&self.greeting[1..=GREETING]);
            self.greeting = Vec::new();
            self.connect();
        }
        let messages = self.pieces.read(bytes).map_err(|error| error.to_string())?;
        for message in messages {
            self.take(&message)?;
        }
        if self.received - self.told >= self.window {
            self.told = self.received;
            let count = (self.received % (1 << 32)) as u32;
            self.say(2, 0, RECEIVED, count.to_be_bytes().into());
        }
        Ok(())
    }

    fn say(&mut self, way: u8, stream: u32, kind: u8, body: Vec<u8>) {
        let message = Message {
            kind,
            at: 0,
            stream,
            body,
        };
        write_message(way, &message, &mut self.out);
    }

    fn command(&mut self, stream: u32, words: &[Value]) {
        self.say(3, stream, COMMAND, values(words));
    }

    fn connect(&mut self) {
        self.step = Step::Connects;
        self.say(2, 0, SET_PIECE, (PIECE as u32).to_be_bytes().into());
        let about = [
            ("app", self.app.as_str()),
            ("type", "nonprivate"),
            ("flashVer", "FMLE/3.0 (compatible; Hobha)"),
            ("tcUrl", &self.address),
        ];
        let about = about.map(|(name, value)| (name.to_owned(), text(value)));
        let words = [
            text("connect"),
            Value::Number(CONNECT),
            Value::Object(about.into()),
        ];
        self.command(0, &words);
    }

    fn take(&mut self, message: &Message) -> Result<(), String> {
        match message.kind {
            WINDOW => self.window = number(&message.body).unwrap_or(u32::MAX).max(1).into(),
            // "Are you there?", and the answer is the same number.
            CONTROL if message.body.starts_with(&[0, 6]) => {
                let answer = [&[0, 7], &message.body[2..]].concat();
                self.say(2, 0, CONTROL, answer);
            }
            COMMAND => return self.hear(&read_values(&message.body)),
            _ => {}
        }
        Ok(())
    }

    fn hear(&mut self, words: &[Value]) -> Result<(), String> {
        let name = words.first().and_then(Value::text).unwrap_or_default();
        let answers = |to: f64| words.get(1) == Some(&Value::Number(to));
        match (name, self.step) {
            ("_result", Step::Connects) if answers(CONNECT) => {
                self.step = Step::Creates;
                let key = text(self.key.expose());
                for (number, name) in [(2.0, "releaseStream"), (3.0, "FCPublish")] {
                    let words = [
                        text(name),
                        Value::Number(number),
                        Value::Nothing,
                        key.clone(),
                    ];
                    self.command(0, &words);
                }
                let words = [text("createStream"), Value::Number(CREATE), Value::Nothing];
                self.command(0, &words);
            }
            ("_result", Step::Creates) if answers(CREATE) => {
                let Some(Value::Number(stream)) = words.get(3) else {
                    return Err("The server gave no stream.".into());
                };
                self.stream = *stream as u32;
                self.step = Step::Asks;
                let words = [
                    text("publish"),
                    Value::Number(5.0),
                    Value::Nothing,
                    text(self.key.expose()),
                    text("live"),
                ];
                self.command(self.stream, &words);
            }
            // Many servers do not know `releaseStream` and `FCPublish`, and that does not matter.
            ("_error", _) if answers(CONNECT) || answers(CREATE) => {
                return Err(self.why(words.get(3)));
            }
            ("onStatus", _) => {
                let about = words.get(3);
                let code = about.and_then(|about| about.field("code"));
                let level = about.and_then(|about| about.field("level"));
                if level == Some("error") {
                    return Err(self.why(about));
                }
                if code == Some("NetStream.Publish.Start") {
                    self.step = Step::Streams;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The words of the server. They come from outside, so they are short, on one line and without the key (SEC-01).
    fn why(&self, about: Option<&Value>) -> String {
        let field = |name| about.and_then(|about| about.field(name));
        let words = field("description").or_else(|| field("code"));
        let words = self.key.hide_in(words.unwrap_or("It did not say why."));
        let plain = words
            .chars()
            .map(|letter| if letter.is_control() { ' ' } else { letter });
        plain.take(200).collect()
    }

    /// Only after [`Client::streams`].
    pub fn send(&mut self, tag: &Tag, at: u32) {
        let (way, body) = match tag.kind {
            Kind::Info => {
                let mut body = values(&[text("@setDataFrame")]);
                body.extend(&*tag.body);
                (4, body)
            }
            Kind::Sound | Kind::SoundSetup => (4, tag.body.to_vec()),
            Kind::Picture { .. } | Kind::PictureSetup => (6, tag.body.to_vec()),
        };
        let message = Message {
            kind: tag.kind.number(),
            at,
            stream: self.stream,
            body,
        };
        write_message(way, &message, &mut self.out);
    }

    /// Says goodbye, so that YouTube knows that this was no accident.
    pub fn end(&mut self) {
        if self.step == Step::Streams {
            let words = [
                text("FCUnpublish"),
                Value::Number(6.0),
                Value::Nothing,
                text(self.key.expose()),
            ];
            self.command(0, &words);
            let stream = Value::Number(self.stream.into());
            let words = [
                text("deleteStream"),
                Value::Number(7.0),
                Value::Nothing,
                stream,
            ];
            self.command(0, &words);
        }
    }
}

const _: () = assert!(INFO == 18); // the same as `Kind::Info`

/// The other side, for tests. It writes down what it was sent.
#[cfg(test)]
pub(crate) mod server {
    use super::*;

    /// What a pretended YouTube does when somebody wants to stream.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Mood {
        Takes,
        /// Repeats the key in its answer, as some servers do.
        Refuses,
    }

    pub struct Server {
        mood: Mood,
        greeted: usize,
        pieces: Pieces,
        pub out: Vec<u8>,
        /// The names of the commands, and the last text in each of them.
        pub commands: Vec<(String, String)>,
        /// Pictures, sounds and all that belongs to them.
        pub got: Vec<Message>,
        /// Such as the answers to "Are you there?".
        pub controls: Vec<Vec<u8>>,
    }

    impl Server {
        pub fn new(mood: Mood) -> Server {
            Server {
                mood,
                greeted: 0,
                pieces: Pieces::default(),
                out: Vec::new(),
                commands: Vec::new(),
                got: Vec::new(),
                controls: Vec::new(),
            }
        }

        fn say(&mut self, kind: u8, body: Vec<u8>) {
            let message = Message {
                kind,
                at: 0,
                stream: 0,
                body,
            };
            write_message(3, &message, &mut self.out);
        }

        pub fn hears(&mut self, mut bytes: &[u8]) {
            let hello = 1 + 2 * GREETING;
            if self.greeted < hello {
                if self.greeted == 0 {
                    self.out.push(3);
                    self.out.extend([7; 2 * GREETING]);
                    self.say(SET_PIECE, (PIECE as u32).to_be_bytes().into());
                    self.say(WINDOW, 3000_u32.to_be_bytes().into());
                }
                let count = bytes.len().min(hello - self.greeted);
                self.greeted += count;
                bytes = &bytes[count..];
            }
            for message in self.pieces.read(bytes).unwrap() {
                match message.kind {
                    COMMAND => self.answer(&read_values(&message.body)),
                    8 | 9 | INFO => self.got.push(message),
                    CONTROL => self.controls.push(message.body),
                    _ => {}
                }
            }
        }

        fn answer(&mut self, words: &[Value]) {
            let name = words[0].text().unwrap().to_owned();
            let last = words.iter().filter_map(Value::text).next_back().unwrap();
            self.commands.push((name.clone(), last.into()));
            let status = |level: &str, code: &str, more: &str| {
                let fields = [("level", level), ("code", code), ("description", more)];
                Value::Object(
                    fields
                        .map(|(name, value)| (name.into(), text(value)))
                        .into(),
                )
            };
            let result =
                |more: Value| values(&[text("_result"), words[1].clone(), Value::Nothing, more]);
            match name.as_str() {
                "connect" => {
                    self.say(CONTROL, vec![0, 6, 1, 2, 3, 4]);
                    let yes = status("status", "NetConnection.Connect.Success", "");
                    self.say(COMMAND, result(yes));
                }
                "releaseStream" => {
                    // It knows no such stream yet, which is no reason to give up.
                    let no = status("error", "NetConnection.Call.Failed", "");
                    let words = [text("_error"), words[1].clone(), Value::Nothing, no];
                    self.say(COMMAND, values(&words));
                }
                "createStream" => self.say(COMMAND, result(Value::Number(1.0))),
                "publish" => {
                    let key = words[3].text().unwrap();
                    let about = match self.mood {
                        Mood::Takes => status("status", "NetStream.Publish.Start", key),
                        Mood::Refuses => status(
                            "error",
                            "NetStream.Publish.BadName",
                            &format!("Nobody has\nthe key {key}."),
                        ),
                    };
                    let words = [text("onStatus"), Value::Number(0.0), Value::Nothing, about];
                    self.say(COMMAND, values(&words));
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::server::{Mood, Server};
    use super::*;

    const KEY: &str = "test-SECR-ETke-yabc-defg";

    fn client() -> Client {
        let address = StreamAddress::new("rtmps://a.rtmps.youtube.com/live2").unwrap();
        Client::new(&address, StreamKey::new(KEY).unwrap())
    }

    /// Lets them talk, with never more than `most` bytes at once, until nobody says anything.
    fn talk(client: &mut Client, server: &mut Server, most: usize) -> Result<(), String> {
        loop {
            let said = std::mem::take(client.out());
            for part in said.chunks(most) {
                server.hears(part);
            }
            let answered = std::mem::take(&mut server.out);
            for part in answered.chunks(most) {
                client.hears(part)?;
            }
            if said.is_empty() && answered.is_empty() {
                return Ok(());
            }
        }
    }

    fn tag(kind: Kind, size: usize) -> Tag {
        let body: Vec<u8> = (0..size).map(|n| n as u8).collect();
        Tag {
            kind,
            at: 0,
            body: body.into(),
        }
    }

    #[test]
    fn liv_01_a_stream_arrives_as_it_was_sent() {
        // A network can cut it anywhere.
        for most in [1, 7, 1000, 100_000] {
            let (mut client, mut server) = (client(), Server::new(Mood::Takes));
            talk(&mut client, &mut server, most).unwrap();
            assert!(client.streams());
            let names: Vec<&str> = server.commands.iter().map(|(name, _)| &**name).collect();
            let wanted = [
                "connect",
                "releaseStream",
                "FCPublish",
                "createStream",
                "publish",
            ];
            assert_eq!(names, wanted);
            assert_eq!(server.commands[1].1, KEY);
            // Whoever does not answer "Are you there?" is cut off after a while.
            assert_eq!(server.controls, [[0, 7, 1, 2, 3, 4]]);

            let sent = [
                (tag(Kind::PictureSetup, 40), 0),
                (tag(Kind::Picture { fresh: true }, 20_000), 0),
                (tag(Kind::Sound, 4096), 23),
                (tag(Kind::Picture { fresh: false }, 4097), 33),
                // After 4.6 hours, a moment needs a fourth byte.
                (tag(Kind::Picture { fresh: false }, 9000), 0xff_ffff),
                (tag(Kind::Sound, 10), 20_000_000),
            ];
            for (tag, at) in &sent {
                client.send(tag, *at);
            }
            talk(&mut client, &mut server, most).unwrap();
            let got: Vec<_> = server
                .got
                .iter()
                .map(|one| (one.kind, one.at, &one.body[..]))
                .collect();
            let wanted: Vec<_> = sent
                .iter()
                .map(|(tag, at)| (tag.kind.number(), *at, &*tag.body))
                .collect();
            assert!(got == wanted, "{most}");
            client.end();
            talk(&mut client, &mut server, most).unwrap();
            let last: Vec<&str> = server.commands[5..]
                .iter()
                .map(|(name, _)| &**name)
                .collect();
            assert_eq!(last, ["FCUnpublish", "deleteStream"]);
        }
    }

    #[test]
    fn sec_01_a_server_that_refuses_and_repeats_the_key_does_not_show_it() {
        let (mut client, mut server) = (client(), Server::new(Mood::Refuses));
        let why = talk(&mut client, &mut server, 1000).unwrap_err();
        assert_eq!(why, "Nobody has the key [your stream key].");
        assert!(!client.streams());
    }

    /// What comes from outside can be anything.
    #[test]
    fn sec_03_nonsense_from_a_server_ends_the_connection_and_nothing_else() {
        let (mut client, mut server) = (client(), Server::new(Mood::Takes));
        server.hears(&std::mem::take(client.out()));
        client.hears(&server.out).unwrap();
        // A message of 16 MB.
        let long = [3, 0, 0, 0, 0xff, 0xff, 0xff, 20, 0, 0, 0, 0];
        assert!(client.hears(&long).is_err());
        // Objects inside of objects, without an end, and a text that is longer than what comes.
        let deep = [3, 0, 1, b'a'].repeat(1000);
        assert!(read_values(&deep).is_empty());
        assert!(read_values(&[2, 0xff, 0xff, b'a']).is_empty());
    }
}
