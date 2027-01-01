//! The form in which ffmpeg gives an encoded video to Hobha, and in which YouTube wants it: FLV, a row of "tags". Each tag is
//! one picture or a short piece of sound, and has the moment at which it is seen or heard.

use std::io::{self, Read};
use std::sync::Arc;

/// Nothing that ffmpeg makes here is so large. So a fault cannot fill the memory.
const MOST: usize = 8_000_000;

/// How a file begins: "FLV", version 1, with pictures and sound, and no tag before the first one.
pub(crate) const HEADER: [u8; 13] = [b'F', b'L', b'V', 1, 5, 0, 0, 0, 9, 0, 0, 0, 0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// What every player has to know before the first picture or sound.
    PictureSetup,
    SoundSetup,
    /// Numbers such as the size of the picture.
    Info,
    Picture {
        /// It needs no picture before it, and nothing after it needs one from before it.
        fresh: bool,
    },
    Sound,
}

impl Kind {
    /// The number that FLV and YouTube use.
    pub fn number(self) -> u8 {
        match self {
            Kind::SoundSetup | Kind::Sound => 8,
            Kind::PictureSetup | Kind::Picture { .. } => 9,
            Kind::Info => 18,
        }
    }
}

/// A copy of this is cheap, because the bytes are shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tag {
    pub kind: Kind,
    /// In thousandths of a second.
    pub at: i64,
    pub body: Arc<[u8]>,
}

impl Tag {
    /// As it stands in a file, `at` this moment.
    pub fn write(&self, at: u32, out: &mut Vec<u8>) {
        let length = u32::try_from(self.body.len()).unwrap_or(0);
        out.push(self.kind.number());
        out.extend(&length.to_be_bytes()[1..]);
        let [highest, rest @ ..] = at.to_be_bytes();
        out.extend(rest);
        out.extend([highest, 0, 0, 0]);
        out.extend(&*self.body);
        out.extend((length + 11).to_be_bytes());
    }
}

/// Skips the beginning of the file. After it come the tags.
pub(crate) fn read_header(from: &mut impl Read) -> io::Result<()> {
    let mut header = [0; HEADER.len()];
    from.read_exact(&mut header)?;
    if header.starts_with(b"FLV") {
        Ok(())
    } else {
        Err(io::Error::other("this is not an FLV"))
    }
}

/// The next tag that matters, or nothing at the end.
pub(crate) fn read_tag(from: &mut impl Read) -> io::Result<Option<Tag>> {
    loop {
        let mut head = [0; 11];
        match from.read_exact(&mut head) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(error),
        }
        let [number, a, b, c, d, e, f, highest, ..] = head;
        let length = u32::from_be_bytes([0, a, b, c]) as usize;
        if length > MOST {
            return Err(io::Error::other("a tag is too long"));
        }
        let at = i64::from(u32::from_be_bytes([highest, d, e, f]));
        let mut body = vec![0; length + 4]; // and its length once more, which nobody needs
        from.read_exact(&mut body)?;
        body.truncate(length);
        if let Some(kind) = kind(number, &body) {
            return Ok(Some(Tag {
                kind,
                at,
                body: body.into(),
            }));
        }
    }
}

fn kind(number: u8, body: &[u8]) -> Option<Kind> {
    match (number, body) {
        (18, _) => Some(Kind::Info),
        (8, [_, 0, ..]) => Some(Kind::SoundSetup),
        (8, [_, 1, ..]) => Some(Kind::Sound),
        (9, [_, 0, ..]) => Some(Kind::PictureSetup),
        (9, [_, 1, _, _, _, parts @ ..]) => Some(Kind::Picture {
            fresh: is_fresh(parts),
        }),
        _ => None, // such as the mark of the end
    }
}

/// A picture has several parts, each with its length before it. Only a part of type 5 says that nothing after it needs
/// anything from before. The mark for a keyframe in FLV is not enough, because encoders also set it for weaker ones.
fn is_fresh(mut parts: &[u8]) -> bool {
    while let Some((length, rest)) = parts.split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*length) as usize;
        let Some((part, others)) = rest.split_at_checked(length) else {
            return false;
        };
        if part.first().is_some_and(|first| first & 0x1f == 5) {
            return true;
        }
        parts = others;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(number: u8) -> Vec<u8> {
        vec![0, 0, 0, 2, number, 7]
    }

    fn picture(parts: &[Vec<u8>]) -> Arc<[u8]> {
        [vec![0x17, 1, 0, 0, 0], parts.concat()].concat().into()
    }

    #[test]
    fn liv_05_what_is_written_can_be_read_again() {
        let tags = [
            (Kind::Info, vec![2, 0]),
            (Kind::PictureSetup, vec![0x17, 0, 0, 0, 0, 1]),
            (Kind::SoundSetup, vec![0xaf, 0, 0x12]),
            (Kind::Sound, vec![0xaf, 1, 3, 4]),
        ];
        let mut bytes = HEADER.to_vec();
        let mut written = Vec::new();
        for (n, (kind, body)) in tags.into_iter().enumerate() {
            // Also longer than 4.6 hours, where the moment needs its fourth byte.
            let at = n as u32 * 20_000_000;
            let tag = Tag {
                kind,
                at: i64::from(at),
                body: body.into(),
            };
            tag.write(at, &mut bytes);
            written.push(tag);
        }
        let mut from = &bytes[..];
        read_header(&mut from).unwrap();
        let mut read = Vec::new();
        while let Some(tag) = read_tag(&mut from).unwrap() {
            read.push(tag);
        }
        assert_eq!(read, written);
        assert!(read_header(&mut &b"something that is no FLV"[..]).is_err());
    }

    #[test]
    fn liv_07_only_a_picture_that_needs_nothing_before_it_is_fresh() {
        // 7 and 8 describe the video, 6 is a remark, 5 is a fresh picture, and 1 is any other.
        assert!(is_fresh(
            &picture(&[part(6), part(7), part(8), part(0x65)])[5..]
        ));
        assert!(!is_fresh(&picture(&[part(6), part(0x41)])[5..]));
        assert!(!is_fresh(&[0, 0, 0, 9, 5]), "broken off");
        // It has the mark of a keyframe, but it is a weaker one.
        assert_eq!(
            kind(9, &picture(&[part(0x41)])),
            Some(Kind::Picture { fresh: false })
        );
    }
}
