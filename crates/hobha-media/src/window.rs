//! Taking pictures of the app's own window (REC-01).
//!
//! [`WindowCapture`] is what a recording needs. [`AppWindow`] does it with `pinray`, on Windows and on a Mac. Nothing else
//! in Hobha knows that library.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::lock;
use crate::seen::{Picture, Seen};

/// How often a window that cannot be seen is looked at again.
const LOOK: Duration = Duration::from_millis(15);
/// A window whose edge is being pulled has a new size all the time. It must stay the same for so long.
const STEADY: Duration = Duration::from_millis(120);
/// Before trying again after a fault.
const PAUSE: Duration = Duration::from_millis(250);
/// After so long without a good picture, a new session may help. After a window was in the Dock, only that did.
const BROKEN: Duration = Duration::from_millis(700);

/// Why the window cannot be seen, in words for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CaptureProblem {
    #[error("Hobha is not allowed to record its window yet.")]
    NoPermission,
    #[error("Hobha cannot record its window on this system yet.")]
    Unsupported,
    #[error("Hobha could not take pictures of its window.")]
    Failed(String),
}

/// How the window looks to the user, also if it is covered by another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Minimised, or something like it.
    Away,
    /// With this size.
    Here(u32, u32),
}

/// Takes pictures of one window.
pub trait WindowCapture: Send + Sync {
    /// Puts every new picture into `seen`, until the answer is dropped.
    fn watch(&self, seen: Arc<Seen>) -> Result<Watching, CaptureProblem>;
}

/// While this lives, pictures are taken.
pub struct Watching(Arc<AtomicBool>);

impl Drop for Watching {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Watching {
    /// Gives `work` a thread of its own, and tells it when to stop.
    pub fn start(
        work: impl FnOnce(&AtomicBool) + Send + 'static,
    ) -> Result<Watching, CaptureProblem> {
        let stop = Arc::new(AtomicBool::new(false));
        let for_work = stop.clone();
        thread::Builder::new()
            .name("window pictures".into())
            .spawn(move || work(&for_work))
            .map_err(|error| CaptureProblem::Failed(error.to_string()))?;
        Ok(Watching(stop))
    }
}

/// Pictures of the window with one size. For another size it begins again, or there is a new one.
pub(crate) trait Session {
    /// The next picture, or nothing if none came in this time.
    fn next(&mut self, wait: Duration) -> Result<Option<Picture>, CaptureProblem>;

    /// Can it begin again for another size of the same window?
    fn stays(&self) -> bool;

    /// Begins again, with the size that the window has now. Only for one that [`stays`](Session::stays).
    fn again(&mut self) -> Result<(), CaptureProblem>;
}

/// Waits until the window has kept its size for a moment. Nothing if it is away.
fn steady(shown: &dyn Fn() -> Shown, stop: &AtomicBool) -> Option<Shown> {
    let (mut size, mut since) = (shown(), Instant::now());
    while !stop.load(Ordering::Relaxed) {
        if size == Shown::Away {
            return None;
        }
        if since.elapsed() >= STEADY {
            return Some(size);
        }
        thread::sleep(LOOK);
        let now = shown();
        if now != size {
            (size, since) = (now, Instant::now());
        }
    }
    None
}

/// Takes pictures until `stop`. While the window is away or changes its size, the last good picture stays.
pub(crate) fn look<S: Session>(
    open: impl Fn() -> Result<S, CaptureProblem>,
    shown: &dyn Fn() -> Shown,
    seen: &Seen,
    stop: &AtomicBool,
) {
    let mut first = true;
    // Opening a session can take seconds on a busy computer, and the picture stands still meanwhile. So one that works stays.
    let mut kept: Option<S> = None;
    let mut last = None;
    while !stop.load(Ordering::Relaxed) {
        let here = if first {
            Some(shown())
        } else {
            steady(shown, stop)
        };
        first = false;
        let Some(here @ Shown::Here(..)) = here else {
            thread::sleep(LOOK);
            continue;
        };
        let begun = if let Some(mut session) = kept.take() {
            session.again().map(|()| session)
        } else {
            last = None;
            open()
        };
        let ended = begun.and_then(|mut session| {
            while_here(&mut session, here, &mut last, shown, seen, stop)?;
            Ok(session)
        });
        match ended {
            Ok(session) => kept = Some(session).filter(S::stays),
            Err(problem) => {
                seen.fail(problem);
                thread::sleep(PAUSE);
            }
        }
        if shown() == Shown::Away {
            seen.put_away(Instant::now());
        }
    }
}

/// How the window looked at a picture, and the width and height of that picture. They are not equal: the size of a window
/// also counts an edge that nobody sees.
type Taken = (Shown, (u32, u32));

/// One session, until the window looks different. `last` is the last good picture that this session gave.
fn while_here(
    session: &mut impl Session,
    here: Shown,
    last: &mut Option<Taken>,
    shown: &dyn Fn() -> Shown,
    seen: &Seen,
    stop: &AtomicBool,
) -> Result<(), CaptureProblem> {
    let mut broken = None;
    while !stop.load(Ordering::Relaxed) && shown() == here {
        // A page that stands still sends nothing, and that is no fault.
        let Some(picture) = session.next(LOOK)? else {
            continue;
        };
        let now = Instant::now();
        let size = (picture.width, picture.height);
        if last.is_some_and(|(looked, before)| looked != here && before == size) {
            return Err(CaptureProblem::Failed(
                "the pictures kept the old size".into(),
            ));
        }
        if picture.is_black() || (cfg!(target_os = "macos") && picture.has_holes()) {
            if broken.is_none() {
                seen.put_away(now); // the pictures just before it may be broken too
            }
            if now >= *broken.get_or_insert(now) + BROKEN {
                return Err(CaptureProblem::Failed("only black pictures came".into()));
            }
        } else if shown() == here {
            // Asked again, because the window may have shrunk while this picture was on its way.
            broken = None;
            *last = Some((here, size));
            seen.show(picture, now);
        }
    }
    Ok(())
}

/// The size of the window with its title bar, as the app was told last.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Size {
    pixels: (u32, u32),
    /// How many pixels a point has in each direction. A Mac counts in points: 2 of them on a Retina screen.
    scale: f64,
}

/// Compares the size a Mac shows with the one the window has. While its edge is pulled, one of them can be a little late.
#[cfg(any(test, target_os = "macos"))]
fn is_shrunk(listed: Option<(f64, f64)>, size: Size) -> Shown {
    let (width, height) = size.pixels;
    let own = f64::from(width) * f64::from(height) / (size.scale * size.scale);
    if listed.is_some_and(|(wide, high)| wide * high < own / 2.0) {
        Shown::Away
    } else {
        Shown::Here(width, height)
    }
}

/// The window of the app. It is not there yet when Hobha starts, see [`AppWindow::opened`].
///
/// Nothing here may ask the window itself: the app does that on its main thread, which waits for the recording when Hobha
/// is closed.
#[derive(Default)]
pub struct AppWindow(Arc<Mutex<Option<Place>>>);

/// What is known about the window.
#[derive(Clone, Copy)]
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
struct Place {
    /// The number that the system has for it.
    id: isize,
    size: Size,
}

impl AppWindow {
    /// `id` is the window handle on Windows, and the window number on a Mac. The size is the one with the title bar, and
    /// `scale` is the window's own scale factor.
    pub fn opened(&self, id: isize, pixels: (u32, u32), scale: f64) {
        let size = Size { pixels, scale };
        *lock(&self.0) = Some(Place { id, size });
    }

    /// The window has a new size, or is on a screen with another scale. On Windows, a minimised one has no size.
    pub fn resized(&self, pixels: (u32, u32), scale: f64) {
        if let Some(place) = &mut *lock(&self.0) {
            place.size = Size { pixels, scale };
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl WindowCapture for AppWindow {
    fn watch(&self, _: Arc<Seen>) -> Result<Watching, CaptureProblem> {
        Err(CaptureProblem::Unsupported)
    }
}

#[cfg(any(windows, target_os = "macos"))]
impl WindowCapture for AppWindow {
    fn watch(&self, seen: Arc<Seen>) -> Result<Watching, CaptureProblem> {
        let place = self.0.clone();
        let no_window = || CaptureProblem::Failed("there is no window yet".into());
        let Place { id, .. } = lock(&place).ok_or_else(no_window)?;
        Watching::start(move |stop| {
            // It never goes back to nothing.
            let gone = Size {
                pixels: (0, 0),
                scale: 1.0,
            };
            let shown = || system::shown(id, lock(&place).map_or(gone, |place| place.size));
            look(|| system::Pinray::open(id), &shown, &seen, stop);
        })
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod system {
    use pinray::{
        BackendPreference, CaptureEvent, CaptureSession, CursorMode, PinrayError, PixelFormat,
        SourceId, VideoCaptureTarget,
    };

    use super::*;

    pub struct Pinray(CaptureSession);

    /// A window in the Dock is noticed by its pictures, which are black or empty.
    #[cfg(target_os = "macos")]
    pub fn shown(id: isize, size: Size) -> Shown {
        is_shrunk(crate::mac::size_in_list(id), size)
    }

    impl Pinray {
        pub fn open(id: isize) -> Result<Pinray, CaptureProblem> {
            let (backend, id) = if cfg!(windows) {
                (BackendPreference::WindowsWgc, format!("window:{id}"))
            } else {
                (BackendPreference::MacScreenCaptureKit, id.to_string())
            };
            let mut session = CaptureSession::builder()
                .backend_preference(backend)
                .video_target(VideoCaptureTarget::Window(SourceId::new(id)))
                .pixel_format(PixelFormat::Bgra8888)
                .cursor_mode(CursorMode::Hidden)
                // Twice as many as the recording needs, so that none of its pictures is much older than it has to be.
                .frame_rate(Some(60))
                .build()
                .map_err(problem)?;
            session.start().map_err(problem)?;
            Ok(Pinray(session))
        }
    }

    impl Session for Pinray {
        fn next(&mut self, wait: Duration) -> Result<Option<Picture>, CaptureProblem> {
            match self.0.next_event(Some(wait)) {
                Ok(CaptureEvent::Video(frame)) => {
                    let (width, height) = (frame.width, frame.height);
                    let bgra = frame.to_tight_bytes().ok_or_else(|| {
                        CaptureProblem::Failed("the picture is not in the memory".into())
                    })?;
                    Ok(Some(Picture {
                        width,
                        height,
                        bgra,
                    }))
                }
                Ok(CaptureEvent::End) => Err(CaptureProblem::Failed("the system ended it".into())),
                Ok(_) | Err(PinrayError::Timeout(_)) => Ok(None),
                Err(error) => Err(problem(error)),
            }
        }

        /// On Windows, it asks for the size of the window whenever it starts. On a Mac it keeps the first one.
        fn stays(&self) -> bool {
            cfg!(windows)
        }

        fn again(&mut self) -> Result<(), CaptureProblem> {
            self.0.stop().map_err(problem)?;
            self.0.start().map_err(problem)
        }
    }

    fn problem(error: PinrayError) -> CaptureProblem {
        let text = error.to_string();
        // It has no kind of its own for this.
        if text.contains("denied screen recording") {
            CaptureProblem::NoPermission
        } else {
            CaptureProblem::Failed(text)
        }
    }

    #[cfg(windows)]
    pub fn shown(_: isize, size: Size) -> Shown {
        let (width, height) = size.pixels;
        if width == 0 || height == 0 {
            Shown::Away
        } else {
            Shown::Here(width, height)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    use super::*;

    fn picture(colour: u8) -> Picture {
        wide(2, colour)
    }

    fn wide(width: u32, colour: u8) -> Picture {
        Picture {
            width,
            height: 1,
            bgra: vec![colour; width as usize * 4],
        }
    }

    type Pictures = VecDeque<Result<Picture, CaptureProblem>>;

    /// Gives one picture after the other, and then nothing more. Each time it begins, it takes the next list.
    struct Pretended<'a> {
        lists: &'a RefCell<VecDeque<Pictures>>,
        now: Pictures,
        stays: bool,
    }

    impl Session for Pretended<'_> {
        fn next(&mut self, wait: Duration) -> Result<Option<Picture>, CaptureProblem> {
            thread::sleep(wait.min(Duration::from_millis(2)));
            self.now.pop_front().transpose()
        }

        fn stays(&self) -> bool {
            self.stays
        }

        fn again(&mut self) -> Result<(), CaptureProblem> {
            assert!(self.stays, "it cannot begin again");
            self.now = self.lists.borrow_mut().pop_front().unwrap_or_default();
            Ok(())
        }
    }

    /// The time in these tests. If the computer stands still, only `MOST` of that counts. GitHub's Mac once did so for a
    /// while, and a test was over before it could finish.
    struct Time {
        last: Cell<Instant>,
        counted: Cell<Duration>,
    }

    impl Time {
        /// Shorter than anything that a window does in these tests, so that nothing of it is skipped.
        const MOST: Duration = Duration::from_millis(50);

        fn start() -> Self {
            Self {
                last: Cell::new(Instant::now()),
                counted: Cell::default(),
            }
        }

        fn now(&self) -> Duration {
            let now = Instant::now();
            let passed = now - self.last.replace(now);
            self.counted
                .set(self.counted.get() + passed.min(Self::MOST));
            self.counted.get()
        }
    }

    /// Runs `look` with one list of pictures for each session, and a window that looks as `shown` says after so much
    /// time. Gives back how many sessions there were.
    fn run(
        seen: &Seen,
        sessions: Vec<Vec<Result<Picture, CaptureProblem>>>,
        shown: impl Fn(Duration) -> Shown,
        most: Duration,
    ) -> usize {
        run_with(false, seen, sessions, shown, most)
    }

    /// The same, with sessions that can stay for another size or not.
    fn run_with(
        stays: bool,
        seen: &Seen,
        sessions: Vec<Vec<Result<Picture, CaptureProblem>>>,
        shown: impl Fn(Duration) -> Shown,
        most: Duration,
    ) -> usize {
        let (stop, time, opened) = (AtomicBool::new(false), Time::start(), Cell::new(0));
        let lists: VecDeque<_> = sessions.into_iter().map(Pictures::from).collect();
        let lists = RefCell::new(lists);
        let open = || {
            opened.set(opened.get() + 1);
            let now = lists.borrow_mut().pop_front().unwrap_or_default();
            let lists = &lists;
            Ok(Pretended { lists, now, stays })
        };
        let shown = || {
            let now = time.now();
            if now > most {
                stop.store(true, Ordering::Relaxed);
            }
            shown(now)
        };
        look(open, &shown, seen, &stop);
        opened.get()
    }

    fn open_long_ago() -> Seen {
        let seen = Seen::default();
        seen.uncover(Instant::now() - Duration::from_secs(1));
        seen
    }

    fn now(seen: &Seen) -> Option<u8> {
        seen.visible(Instant::now())
            .map(|came| came.picture.bgra[0])
    }

    const HERE: Shown = Shown::Here(800, 600);

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn rec_06_the_strip_of_stage_manager_counts_as_away() {
        let size = |pixels, scale| Size { pixels, scale };
        // As GitHub's Mac said it, where a point is a pixel.
        let github = size((864, 677), 1.0);
        assert_eq!(is_shrunk(Some((75.0, 109.0)), github), Shown::Away);
        let here = Shown::Here(864, 677);
        assert_eq!(is_shrunk(Some((864.0, 677.0)), github), here);
        assert_eq!(is_shrunk(Some((850.0, 660.0)), github), here);
        assert_eq!(is_shrunk(None, github), here);
        // And the owner's Mac, with four pixels in each point.
        let retina = size((2498, 1600), 2.0);
        assert_eq!(is_shrunk(Some((137.0, 151.0)), retina), Shown::Away);
        assert_eq!(
            is_shrunk(Some((1249.0, 800.0)), retina),
            Shown::Here(2498, 1600)
        );
    }

    #[test]
    fn rec_01_a_page_that_stands_still_is_no_fault() {
        let seen = open_long_ago();
        let sessions = run(&seen, vec![vec![Ok(picture(50))]], |_| HERE, ms(2500));
        assert_eq!((sessions, now(&seen)), (1, Some(50)));
        assert_eq!(seen.problem(), None);
    }

    #[test]
    fn rec_01_a_new_size_needs_a_new_session_after_the_last_change() {
        let seen = open_long_ago();
        let pulled = |time: Duration| match time.as_millis() as u32 {
            time @ 100..300 => Shown::Here(800 + time, 600),
            time if time < 100 => HERE,
            _ => Shown::Here(1100, 600),
        };
        let pictures = vec![vec![Ok(picture(50))], vec![Ok(picture(60))]];
        let sessions = run(&seen, pictures, pulled, ms(800));
        assert_eq!((sessions, now(&seen)), (2, Some(60)));
    }

    /// At first 800 wide, and 1100 after 200 ms.
    fn larger(time: Duration) -> Shown {
        if time < ms(200) {
            HERE
        } else {
            Shown::Here(1100, 600)
        }
    }

    #[test]
    fn rec_01_a_session_that_can_stay_is_not_opened_again_for_a_new_size() {
        // Opening one took up to 0.6 s while agents spoke, and seconds on a very busy computer.
        let seen = open_long_ago();
        let pictures = vec![vec![Ok(wide(2, 50))], vec![Ok(wide(3, 60))]];
        let opened = run_with(true, &seen, pictures, larger, ms(600));
        assert_eq!((opened, now(&seen)), (1, Some(60)));

        // The same after the window was away, also with the size from before.
        let seen = open_long_ago();
        let away = |time: Duration| match time.as_millis() {
            400..500 => Shown::Away,
            _ => HERE,
        };
        let pictures = vec![vec![Ok(picture(50))], vec![Ok(picture(60))]];
        let opened = run_with(true, &seen, pictures, away, ms(900));
        assert_eq!((opened, now(&seen)), (1, Some(60)));
    }

    #[test]
    fn rec_01_a_session_that_stays_with_the_old_size_is_replaced() {
        let seen = open_long_ago();
        let old_size = vec![Ok(wide(2, 99))];
        let pictures = vec![vec![Ok(wide(2, 50))], old_size, vec![Ok(wide(3, 60))]];
        let opened = run_with(true, &seen, pictures, larger, ms(1000));
        assert_eq!((opened, now(&seen), seen.problem()), (2, Some(60), None));
        assert_eq!(seen.count(), 2); // the wrong one was never shown
    }

    #[test]
    fn rec_01_these_tests_do_not_fail_when_the_computer_stands_still() {
        let seen = open_long_ago();
        let old_size = vec![Ok(wide(2, 99))];
        let pictures = vec![vec![Ok(wide(2, 50))], old_size, vec![Ok(wide(3, 60))]];
        let stood = Cell::new(false);
        let shown = |time: Duration| {
            if time >= ms(200) && !stood.replace(true) {
                thread::sleep(ms(1500));
            }
            larger(time)
        };
        let opened = run_with(true, &seen, pictures, shown, ms(1000));
        assert_eq!((opened, now(&seen), seen.problem()), (2, Some(60), None));
    }

    #[test]
    fn rec_01_a_session_with_a_fault_is_never_used_again() {
        let seen = open_long_ago();
        let fault = Err(CaptureProblem::Failed("a fault".into()));
        let pictures = vec![vec![Ok(picture(50)), fault], vec![Ok(picture(60))]];
        let opened = run_with(true, &seen, pictures, |_| HERE, ms(700));
        assert_eq!((opened, now(&seen)), (2, Some(60)));
    }

    #[test]
    fn rec_06_nothing_is_taken_of_a_window_that_is_away() {
        let seen = open_long_ago();
        let away = |time: Duration| match time.as_millis() {
            400..700 => Shown::Away,
            _ => HERE,
        };
        let sessions = run(&seen, vec![vec![Ok(picture(50))]], away, ms(600));
        assert_eq!((sessions, now(&seen)), (1, Some(50)));

        let seen = open_long_ago();
        let pictures = vec![vec![Ok(picture(50))], vec![Ok(picture(60))]];
        assert_eq!(run(&seen, pictures, away, ms(1100)), 2);
        assert_eq!(now(&seen), Some(60));
    }

    #[test]
    fn rec_01_black_pictures_are_not_used_and_end_the_session() {
        let seen = open_long_ago();
        // The good ones come for at least 400 ms, because those just before a black one are not trusted.
        let mut first: Vec<_> = (0..200).map(|_| Ok(picture(50))).collect();
        first.extend((0..600).map(|_| Ok(picture(0))));
        let sessions = run(&seen, vec![first], |_| HERE, ms(900));
        assert_eq!((sessions, now(&seen)), (1, Some(50)));

        // A window that goes into the Dock: first it looks strange for a moment, and then it is black.
        let seen = open_long_ago();
        let mut dock: Vec<_> = (0..300).map(|_| Ok(picture(50))).collect();
        dock.extend((0..40).map(|_| Ok(picture(99))));
        dock.extend((0..600).map(|_| Ok(picture(0))));
        run(&seen, vec![dock], |_| HERE, ms(1200));
        assert_eq!(now(&seen), Some(50));

        let black = (0..600).map(|_| Ok(picture(0))).collect();
        let sessions = run(
            &seen,
            vec![black, vec![Ok(picture(60))]],
            |_| HERE,
            ms(1800),
        );
        assert_eq!((sessions, now(&seen)), (2, Some(60)));
    }

    #[test]
    fn rec_01_a_fault_is_told_and_tried_again() {
        let seen = open_long_ago();
        let fault = || Err(CaptureProblem::Failed("a fault".into()));
        run(
            &seen,
            vec![vec![Ok(picture(50)), fault()]],
            |_| HERE,
            ms(100),
        );
        assert_eq!(seen.problem(), fault().err());
        assert_eq!(now(&seen), Some(50));

        let sessions = run(
            &seen,
            vec![vec![fault()], vec![Ok(picture(60))]],
            |_| HERE,
            ms(700),
        );
        assert_eq!((sessions, now(&seen), seen.problem()), (2, Some(60), None));
    }
}
