//! Where a stream goes: the address of YouTube's server, and the key of the user (LIV-01).

use std::fmt;

/// What every address begins with. Without encryption, others could read the key on its way.
const SCHEME: &str = "rtmps://";

/// A server of YouTube, as YouTube Studio shows it. It holds nothing secret, so it can be saved with the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamAddress {
    host: String,
    /// The part after the host, which the protocol calls the "app".
    app: String,
}

/// Why an address is not used. None of these repeats it, because somebody may have pasted the key with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadAddress {
    #[error(
        "This address is not encrypted, so others could read your stream key. Click the lock beside “Stream URL” in YouTube \
         Studio, and copy the address that begins with rtmps."
    )]
    NotEncrypted,
    #[error(
        "This is not the address of a YouTube server. Copy the “Stream URL” from YouTube Studio, without the stream key. It \
         begins with rtmps."
    )]
    NotYouTube,
}

impl StreamAddress {
    /// Takes only what can be nothing else than YouTube's own address. Whatever else is in it could be the key.
    pub fn new(text: &str) -> Result<StreamAddress, BadAddress> {
        let text = text.trim();
        let begins = |with: &str| {
            let start = text.get(..with.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(with))
        };
        if begins("rtmp://") {
            return Err(BadAddress::NotEncrypted);
        }
        if !begins(SCHEME) {
            return Err(BadAddress::NotYouTube);
        }
        let rest = &text[SCHEME.len()..];
        let (host, app) = rest.split_once('/').ok_or(BadAddress::NotYouTube)?;
        let host = host.strip_suffix(":443").unwrap_or(host);
        let host = host.to_ascii_lowercase();
        let app = app.strip_suffix('/').unwrap_or(app);
        let plain = |letter: char| letter.is_ascii_alphanumeric();
        let is_youtube = host.ends_with(".youtube.com")
            && host
                .chars()
                .all(|letter| plain(letter) || ".-".contains(letter));
        // A key has "-" in it and is longer, so it can never pass as this.
        let is_app = (1..=10).contains(&app.len()) && app.chars().all(plain);
        if is_youtube && is_app {
            let app = app.to_owned();
            Ok(StreamAddress { host, app })
        } else {
            Err(BadAddress::NotYouTube)
        }
    }

    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    pub(crate) fn app(&self) -> &str {
        &self.app
    }
}

impl fmt::Display for StreamAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{SCHEME}{}/{}", self.host, self.app)
    }
}

/// The stream key of the user (SEC-01). Whoever has it can stream to their channel. It has no `Debug` and no `Display`, so a
/// program that tries to print it cannot even be built.
#[derive(Clone)]
pub struct StreamKey(String);

impl StreamKey {
    /// As it was pasted. Nothing if this cannot be a key.
    #[must_use]
    pub fn new(text: &str) -> Option<StreamKey> {
        let text = text.trim();
        let allowed = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
        let is_key = (8..=128).contains(&text.len()) && text.chars().all(allowed);
        is_key.then(|| StreamKey(text.to_owned()))
    }

    /// Only for the keychain and for the encrypted connection to YouTube.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// A server can repeat the key in what it answers.
    pub(crate) fn hide_in(&self, text: &str) -> String {
        text.replace(&self.0, "[your stream key]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "test-SECR-ETke-yabc-defg";

    #[test]
    fn liv_01_only_an_encrypted_address_of_youtube_is_taken() {
        let address = StreamAddress::new(" rtmps://a.rtmps.youtube.com/live2\n").unwrap();
        assert_eq!(address.to_string(), "rtmps://a.rtmps.youtube.com/live2");
        for same in [
            "RTMPS://A.rtmps.YouTube.com:443/live2",
            "rtmps://a.rtmps.youtube.com/live2/",
        ] {
            assert_eq!(StreamAddress::new(same).unwrap(), address);
        }
        for (plain, why) in [
            ("rtmp://a.rtmp.youtube.com/live2", BadAddress::NotEncrypted),
            ("https://a.rtmps.youtube.com/live2", BadAddress::NotYouTube),
            ("", BadAddress::NotYouTube),
            ("rtmps://", BadAddress::NotYouTube),
            ("rtmps://a.rtmps.youtube.com", BadAddress::NotYouTube),
            ("rtmps://a.rtmps.youtube.com/", BadAddress::NotYouTube),
            (
                "rtmps://youtube.com.example.com/live2",
                BadAddress::NotYouTube,
            ),
            ("rtmps://notyoutube.com/live2", BadAddress::NotYouTube),
            ("rtmps://localhost/live2", BadAddress::NotYouTube),
            (
                "rtmps://a.rtmps.youtube.com:1935/live2",
                BadAddress::NotYouTube,
            ),
            (
                "rtmps://example.com#.youtube.com/live2",
                BadAddress::NotYouTube,
            ),
            ("rtmps://é.youtube.com/live2", BadAddress::NotYouTube),
        ] {
            assert_eq!(StreamAddress::new(plain), Err(why), "{plain}");
        }
    }

    /// The address is saved in the database, so a key may never get into it (SEC-01).
    #[test]
    fn sec_01_an_address_with_the_key_in_it_is_refused_and_not_repeated() {
        for with_key in [
            format!("rtmps://a.rtmps.youtube.com/live2/{KEY}"),
            format!("rtmps://a.rtmps.youtube.com/{KEY}"),
            format!("rtmps://a.rtmps.youtube.com/live2?key={KEY}"),
            format!("rtmps://a.rtmps.youtube.com/live2#{KEY}"),
            format!("rtmps://{KEY}@a.rtmps.youtube.com/live2"),
            format!("rtmps://me:{KEY}@a.rtmps.youtube.com/live2"),
            format!("rtmps://a.rtmps.youtube.com/live2 {KEY}"),
            format!("rtmps://a.rtmps.youtube.com/live2\n{KEY}"),
            KEY.to_owned(),
        ] {
            let refused = StreamAddress::new(&with_key).unwrap_err();
            let words = format!("{refused} {refused:?}");
            assert!(!words.contains("SECR"), "{words}");
        }
    }

    #[test]
    fn sec_01_what_cannot_be_a_key_is_refused() {
        assert_eq!(StreamKey::new(&format!(" {KEY}\n")).unwrap().expose(), KEY);
        for wrong in [
            "",
            "short",
            "test-SECR ETke-yabc",
            "test-SECR-éTke-yabc",
            "rtmps://a.rtmps.youtube.com/live2",
            "live2/test-SECR-ETke",
            &"a".repeat(129),
        ] {
            assert!(StreamKey::new(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn sec_01_a_key_that_a_server_repeats_is_hidden() {
        let key = StreamKey::new(KEY).unwrap();
        let hidden = key.hide_in(&format!("Stream {KEY} is unknown: '{KEY}'"));
        assert_eq!(
            hidden,
            "Stream [your stream key] is unknown: '[your stream key]'"
        );
    }
}
