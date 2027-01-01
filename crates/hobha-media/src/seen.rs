//! What a recording may show of the window (LIV-06, REC-06).
//!
//! It starts covered. Only when the page says that the recorded conversation is on the screen, and the picture has had
//! time to follow, the window is seen. So a mistake shows too little, and never too much.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::lock;
use crate::window::CaptureProblem;

/// Pictures come later than the window changes: by 90 ms on Windows. This is more than any of them needed.
const SETTLE: Duration = Duration::from_millis(400);

/// When a window is put away, its last pictures show how it shrinks. So the one from before that is used.
const SHRINKS: Duration = Duration::from_millis(300);

/// One picture of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Four bytes for each pixel: blue, green, red, and how solid it is. Only a Mac uses the last one.
    pub bgra: Vec<u8>,
}

impl Picture {
    /// Hobha is never completely black, so such a picture is a fault of the capture. Looks at every 97th pixel.
    pub(crate) fn is_black(&self) -> bool {
        let mut pixels = self.bgra.as_chunks::<4>().0.iter().step_by(97);
        pixels.all(|pixel| pixel[..3].iter().all(|colour| *colour < 12))
    }

    /// How many pixels are empty at the left, in the middle of the height.
    pub(crate) fn empty_edge(&self) -> usize {
        let width = self.width as usize;
        let row = self.height as usize / 2 * width;
        let empty = |x: &usize| self.bgra.get((row + x) * 4 + 3) == Some(&0);
        (0..width).take_while(empty).count()
    }

    /// Is there nothing where the window should be? A Mac draws a window that it is putting away small and tilted, in a
    /// picture of the usual size. The round corners of a window are empty, and its outermost pixels can be too. So this
    /// looks at the middle of each side, a little further in.
    pub(crate) fn has_holes(&self) -> bool {
        let (width, height) = (self.width as usize, self.height as usize);
        let empty = |x: usize, y: usize| self.bgra.get((y * width + x) * 4 + 3) == Some(&0);
        let (x, y) = (width / 30, height / 30);
        let (right, below) = (width.saturating_sub(x + 1), height.saturating_sub(y + 1));
        let sides = [
            (x, height / 2),
            (right, height / 2),
            (width / 2, y),
            (width / 2, below),
        ];
        sides.into_iter().any(|(x, y)| empty(x, y))
    }
}

/// A picture, and when it came.
#[derive(Clone)]
pub(crate) struct Came {
    pub at: Instant,
    pub picture: Arc<Picture>,
}

/// The newest picture of the window, between those who take it and those who record it.
#[derive(Default)]
pub struct Seen(Mutex<Inside>);

#[derive(Default)]
struct Inside {
    newest: Option<Came>,
    /// Two older ones, for a window that is put away.
    older: [Option<Came>; 2],
    /// Since when the recorded conversation is on the screen.
    open: Option<Instant>,
    problem: Option<CaptureProblem>,
    /// How many pictures came.
    count: u64,
}

impl Inside {
    fn visible(&self, now: Instant) -> Option<&Came> {
        let open = self.open?;
        let newest = self.newest.as_ref()?;
        // A page that stands still sends no more pictures. So the newest one counts as soon as it had time to come.
        (now >= open + SETTLE && newest.at > open).then_some(newest)
    }
}

impl Seen {
    /// A new picture came.
    pub fn show(&self, picture: Picture, at: Instant) {
        let picture = Arc::new(picture);
        let mut inside = lock(&self.0);
        if let Some(before) = inside.visible(at).cloned() {
            let [last, _] = &inside.older;
            if last
                .as_ref()
                .is_none_or(|last| before.at >= last.at + SHRINKS)
            {
                inside.older = [Some(before), inside.older[0].take()];
            }
        }
        inside.newest = Some(Came { at, picture });
        inside.problem = None;
        inside.count += 1;
    }

    /// The window was put away. What stays is how it looked before it began to shrink. If nobody knows that, it is
    /// covered until it comes back.
    pub(crate) fn put_away(&self, now: Instant) {
        let mut inside = lock(&self.0);
        let [last, before] = std::mem::take(&mut inside.older);
        let known = [inside.newest.take(), last, before];
        inside.newest = known
            .into_iter()
            .flatten()
            .find(|came| now >= came.at + SHRINKS);
    }

    /// No picture comes, for this reason. The last one stays.
    pub(crate) fn fail(&self, problem: CaptureProblem) {
        lock(&self.0).problem = Some(problem);
    }

    /// Why no picture comes at the moment.
    pub fn problem(&self) -> Option<CaptureProblem> {
        lock(&self.0).problem.clone()
    }

    pub(crate) fn count(&self) -> u64 {
        lock(&self.0).count
    }

    /// Something else will be on the screen. When this returns, nothing that comes from now on is recorded.
    pub fn cover(&self) {
        lock(&self.0).open = None;
    }

    /// The recorded conversation is on the screen since `at`.
    pub fn uncover(&self, at: Instant) {
        lock(&self.0).open.get_or_insert(at);
    }

    /// What the recording shows now, or nothing if it has to be covered.
    pub(crate) fn visible(&self, now: Instant) -> Option<Came> {
        lock(&self.0).visible(now).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// A picture that can be told from others by its first byte.
    fn picture(number: u8) -> Picture {
        Picture {
            width: 1,
            height: 1,
            bgra: vec![number; 4],
        }
    }

    fn shown(seen: &Seen, now: Instant) -> Option<u8> {
        seen.visible(now).map(|came| came.picture.bgra[0])
    }

    #[test]
    fn liv_06_a_recording_is_covered_until_the_page_says_otherwise() {
        let (seen, start) = (Seen::default(), Instant::now());
        for n in 0..100 {
            seen.show(picture(1), start + ms(n * 33));
            assert_eq!(shown(&seen, start + ms(n * 33)), None);
        }
    }

    #[test]
    fn liv_06_a_picture_from_before_the_conversation_is_never_shown() {
        let (seen, start) = (Seen::default(), Instant::now());
        seen.show(picture(66), start);
        seen.uncover(start + ms(10));
        seen.show(picture(66), start + ms(60)); // still on its way when the page changed
        assert_eq!(shown(&seen, start + ms(60)), None);
        seen.show(picture(1), start + ms(110));
        assert_eq!(shown(&seen, start + ms(409)), None);
        // The page stands still now, so this one is the last.
        assert_eq!(shown(&seen, start + ms(410)), Some(1));
        assert_eq!(shown(&seen, start + ms(9999)), Some(1));
    }

    #[test]
    fn liv_06_nothing_new_came_so_it_stays_covered() {
        let (seen, start) = (Seen::default(), Instant::now());
        seen.show(picture(66), start);
        seen.uncover(start + ms(10));
        assert_eq!(shown(&seen, start + ms(5000)), None);
    }

    #[test]
    fn liv_06_covering_works_at_once() {
        let (seen, start) = (Seen::default(), Instant::now());
        seen.uncover(start);
        seen.show(picture(1), start + ms(500));
        assert_eq!(shown(&seen, start + ms(500)), Some(1));
        seen.cover();
        assert_eq!(shown(&seen, start + ms(500)), None);
        seen.show(picture(66), start + ms(600));
        assert_eq!(shown(&seen, start + ms(5000)), None);
        // And it takes the same time again.
        seen.uncover(start + ms(5000));
        seen.show(picture(2), start + ms(5100));
        assert_eq!(shown(&seen, start + ms(5399)), None);
        assert_eq!(shown(&seen, start + ms(5400)), Some(2));
    }

    #[test]
    fn liv_06_saying_it_twice_does_not_cover_again() {
        let (seen, start) = (Seen::default(), Instant::now());
        seen.uncover(start);
        seen.show(picture(1), start + ms(500));
        seen.uncover(start + ms(510));
        assert_eq!(shown(&seen, start + ms(520)), Some(1));
    }

    #[test]
    fn rec_06_a_window_that_shrinks_in_its_picture_is_noticed() {
        let mut picture = Picture {
            width: 100,
            height: 80,
            bgra: vec![200; 100 * 80 * 4],
        };
        assert!(!picture.has_holes());
        let mut clear = |x: usize, y: usize| picture.bgra[(y * 100 + x) * 4 + 3] = 0;
        // The round corners, and the outermost pixels, which are lost when a size is rounded.
        for (x, y) in (0..100).flat_map(|x| [(x, 0), (x, 79)]) {
            clear(x, y);
        }
        for (x, y) in (0..80).flat_map(|y| [(0, y), (99, y)]) {
            clear(x, y);
        }
        assert!(!picture.has_holes());
        assert_eq!(picture.empty_edge(), 1);
        for (x, y) in [(3, 40), (96, 40), (50, 2), (50, 77)] {
            let mut shrunk = picture.clone();
            shrunk.bgra[(y * 100 + x) * 4 + 3] = 0;
            assert!(shrunk.has_holes(), "at {x}, {y}");
        }
    }

    #[test]
    fn rec_06_a_window_that_is_put_away_leaves_the_picture_from_before() {
        let (seen, start) = (Seen::default(), Instant::now());
        seen.uncover(start);
        for n in 0..60 {
            seen.show(picture(n), start + ms(u64::from(n) * 33));
        }
        let now = start + ms(59 * 33 + 10);
        seen.put_away(now);
        let stays = shown(&seen, now).expect("something is shown");
        let age = 59 * 33 + 10 - u64::from(stays) * 33;
        assert!((300..=700).contains(&age), "{age} ms old");
        assert_eq!(shown(&seen, now + ms(60_000)), Some(stays));
    }

    #[test]
    fn rec_06_a_still_window_that_is_put_away_keeps_its_picture() {
        let (seen, start) = (Seen::default(), Instant::now());
        seen.uncover(start);
        seen.show(picture(7), start + ms(100));
        seen.put_away(start + ms(5000));
        assert_eq!(shown(&seen, start + ms(5000)), Some(7));
    }

    #[test]
    fn liv_06_the_picture_from_before_is_never_one_of_another_screen() {
        let (seen, start) = (Seen::default(), Instant::now());
        for n in 0..60 {
            seen.show(picture(66), start + ms(n * 33)); // another screen
        }
        let open = start + ms(60 * 33);
        seen.uncover(open);
        for n in 0..16 {
            seen.show(picture(1), open + ms(n * 33 + 1));
        }
        seen.put_away(open + ms(500));
        for later in [500, 1000, 60_000] {
            assert_ne!(shown(&seen, open + ms(later)), Some(66), "after {later} ms");
        }
        // The same after a look at another screen.
        seen.cover();
        seen.put_away(open + ms(900));
        assert_eq!(shown(&seen, open + ms(5000)), None);
    }
}
