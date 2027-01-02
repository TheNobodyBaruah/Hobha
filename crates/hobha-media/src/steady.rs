//! Keeps a stream equally large all the time (LIV-05). YouTube warns if less arrives than it expects, and a picture that
//! stands still needs almost nothing. So Hobha fills a picture that is too small with bytes that every player skips.
//!
//! The encoders could do this themselves, but not all of them can, and AMD's does it wrongly.

use std::sync::Arc;

use crate::flv::Tag;

/// The type of a part that only takes up room. H.264 calls it "filler data".
const FILLER: u8 = 12;
/// The length, the type and the end of such a part. It cannot be smaller.
const SMALLEST: i64 = 6;
/// A longer time between two pictures is a gap, and nothing makes up for it.
const GAP: i64 = 100;

/// For one connection.
pub(crate) struct Steady {
    /// How many bits one second of pictures has.
    rate: i64,
    /// So many bytes were sent too early, because a picture was large. The next ones may be smaller for it.
    ahead: i64,
    /// Where the last picture was, in thousandths of a second.
    last: Option<i64>,
}

impl Steady {
    pub fn new(rate: u32) -> Steady {
        Steady {
            rate: rate.into(),
            ahead: 0,
            last: None,
        }
    }

    /// What is sent instead of this picture. If others wait already, it stays as it is: the network has enough to do.
    pub fn fill(&mut self, picture: &Tag, others_wait: bool) -> Arc<[u8]> {
        let size = picture.body.len() as i64;
        let Some(last) = self.last.replace(picture.at) else {
            return picture.body.clone(); // the first one, which is large in any case
        };
        let share = self.rate * (picture.at - last).clamp(0, GAP) / 8000;
        // At most one second is made up for.
        self.ahead = (self.ahead + size - share).min(self.rate / 8);
        let missing = -self.ahead;
        if missing > 0 && others_wait {
            self.ahead = 0;
        }
        if missing < SMALLEST || others_wait {
            return picture.body.clone();
        }
        self.ahead = 0;
        let length = u32::try_from(missing - 4).unwrap_or(0);
        let mut body = picture.body.to_vec();
        body.extend(length.to_be_bytes());
        body.push(FILLER);
        body.resize((size + missing - 1) as usize, 0xff);
        body.push(0x80);
        body.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flv::{Kind, read_tag};

    /// 1 Mbit/s, so 12,500 bytes in a tenth of a second.
    const RATE: u32 = 1_000_000;

    fn picture(at: i64, size: usize) -> Tag {
        let fresh = at % 2000 == 0;
        let length = u32::try_from(size - 9).unwrap().to_be_bytes();
        let mut body = vec![0x17, 1, 0, 0, 0];
        body.extend(length);
        body.push(if fresh { 0x65 } else { 0x41 });
        body.resize(size, 7);
        Tag {
            kind: Kind::Picture { fresh },
            at,
            body: body.into(),
        }
    }

    /// How many bytes come out if pictures of these sizes go in, 50 ms apart.
    fn sizes(sizes: &[usize]) -> Vec<usize> {
        let mut steady = Steady::new(RATE);
        let one = |(n, size): (usize, &usize)| {
            let picture = picture(n as i64 * 50, *size);
            steady.fill(&picture, false).len()
        };
        sizes.iter().enumerate().map(one).collect()
    }

    #[test]
    fn liv_05_a_picture_that_stands_still_is_filled_up() {
        let all = sizes(&[100; 41]);
        let sent: usize = all[1..].iter().sum();
        assert_eq!(sent, 250_000, "two seconds: {all:?}");
    }

    #[test]
    fn liv_05_after_a_large_picture_less_is_filled() {
        // 20,000 is enough for 160 ms, and a picture comes every 50 ms.
        let all = sizes(&[6250, 20_000, 100, 100, 100, 100]);
        assert_eq!(all[1..4], [20_000, 100, 100]);
        assert_eq!(all[1..].iter().sum::<usize>(), 5 * 6250, "{all:?}");
    }

    #[test]
    fn liv_05_a_picture_that_is_large_enough_stays_as_it_is() {
        assert_eq!(sizes(&[7000; 10]), [7000; 10]);
        // So little cannot be filled. The next picture makes up for it.
        let all = sizes(&[6250, 6247, 6000]);
        assert_eq!(all, [6250, 6247, 6253]);
    }

    /// One very large picture does not mean that nothing is filled for many seconds.
    #[test]
    fn liv_05_at_most_one_second_is_made_up_for() {
        let mut large = vec![100; 32];
        large[1] = 1_000_000;
        let all = sizes(&large);
        assert!(all[2..21].iter().all(|size| *size == 100), "{all:?}");
        assert!(all[23..].iter().all(|size| *size == 6250), "{all:?}");
    }

    #[test]
    fn liv_05_a_gap_is_not_filled() {
        let mut steady = Steady::new(RATE);
        steady.fill(&picture(0, 100), false);
        let after = steady.fill(&picture(60_000, 100), false);
        assert!(after.len() <= 12_500, "{}", after.len());
    }

    /// On a slow connection, filling up would only push real pictures out.
    #[test]
    fn liv_08_nothing_is_filled_while_others_wait() {
        let mut steady = Steady::new(RATE);
        for n in 0..50 {
            assert_eq!(steady.fill(&picture(n * 50, 100), true).len(), 100);
        }
        // And nothing is made up for afterwards.
        assert_eq!(steady.fill(&picture(2500, 100), false).len(), 6250);
    }

    #[test]
    fn liv_05_what_fills_is_a_whole_part_at_the_end() {
        let mut steady = Steady::new(RATE);
        let first = picture(1950, 100);
        assert_eq!(steady.fill(&first, false), first.body);
        for at in [2000, 2050] {
            let picture = picture(at, 100);
            let filled = steady.fill(&picture, false);
            let (before, part) = filled.split_at(100);
            assert_eq!(before, &*picture.body, "the picture itself is the same");
            let (length, part) = part.split_first_chunk::<4>().unwrap();
            assert_eq!(u32::from_be_bytes(*length) as usize, part.len());
            let [FILLER, inner @ .., 0x80] = part else {
                panic!("{:?}", &part[..8]);
            };
            assert!(inner.iter().all(|byte| *byte == 0xff));
            // Hobha itself still reads the same kind of picture.
            let mut bytes = Vec::new();
            let tag = Tag {
                body: filled.clone(),
                ..picture
            };
            tag.write(at as u32, &mut bytes);
            assert_eq!(read_tag(&mut &bytes[..]).unwrap(), Some(tag));
        }
    }
}
