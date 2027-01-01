//! What waits to be sent to YouTube (LIV-07). Everybody sees the stream a few seconds late, and until then it can be taken
//! back.
//!
//! Nothing here knows a clock. Every moment is the place in the stream, in thousandths of a second: whoever sends asks for
//! everything that is due until such a place. Where there is nothing, because it was taken back or has not begun, the
//! holding screen comes instead. Each picture keeps its own place, so the stream never gets shorter, longer or less late.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::ffmpeg::{FPS, STREAM_RATE};
use crate::flv::{Kind, Tag};

/// So many moments of sound are in one tag. That is how AAC works.
pub(crate) const SOUND_FRAMES: i64 = 1024;

/// If the encoder is slower than the delay, everything is sent so much later than it needs at the least.
const SPARE: i64 = 200;

/// A few seconds of the holding screen and of silence, from the same encoder as all the rest. So they can be put between any
/// two pictures.
#[derive(Clone)]
pub(crate) struct Holding {
    /// The first one needs no other picture, and each of the others only those before it.
    pub pictures: Vec<Arc<[u8]>>,
    pub silence: Arc<[u8]>,
}

pub(crate) struct Late {
    holding: Holding,
    /// Oldest first. If the holding screen is shown now, the first one is a fresh picture.
    waiting: VecDeque<Tag>,
    fill: Option<Fill>,
    /// Only a fresh picture from this place on may come next. Everything before it is thrown away.
    wanted: Option<i64>,
    /// Nothing from before this place goes on any more, whenever it arrives.
    from: i64,
    /// Where the last picture and the last sound were that were given away.
    picture: i64,
    sound: i64,
    /// So much later than wanted, because the encoder needs it.
    later: i64,
    /// Nothing more will come.
    over: bool,
}

/// The holding screen, since these places.
struct Fill {
    picture: i64,
    pictures: i64,
    sound: i64,
    sounds: i64,
}

impl Fill {
    fn next_picture(&self) -> i64 {
        self.picture + (self.pictures + 1) * 1000 / i64::from(FPS)
    }

    fn next_sound(&self) -> i64 {
        self.sound + (self.sounds + 1) * SOUND_FRAMES * 1000 / STREAM_RATE
    }
}

impl Late {
    /// The stream begins at this place, with the holding screen.
    pub fn new(holding: Holding, begins: i64) -> Late {
        let mut late = Late {
            holding,
            waiting: VecDeque::new(),
            fill: None,
            wanted: Some(i64::MIN),
            from: i64::MIN,
            picture: begins,
            sound: begins,
            later: 0,
            over: false,
        };
        late.fill();
        late
    }

    fn fill(&mut self) {
        let (picture, sound) = (self.picture, self.sound);
        self.fill.get_or_insert(Fill {
            picture,
            pictures: 0,
            sound,
            sounds: 0,
        });
    }

    /// The encoder has made this.
    pub fn push(&mut self, tag: Tag) {
        if let Some(wanted) = self.wanted {
            if tag.kind != (Kind::Picture { fresh: true }) || tag.at < wanted {
                return;
            }
            if tag.at <= self.picture {
                // Its place has the holding screen already. The next one has to come in time.
                self.later += self.picture - tag.at + SPARE;
                return;
            }
            self.wanted = None;
            self.from = tag.at;
        }
        if tag.at >= self.from {
            self.waiting.push_back(tag);
        }
    }

    /// Takes back everything that was not given away yet. `safe` is the first place that has nothing from before the click,
    /// neither in the picture nor in the sound: what comes before it is still in the encoder, and is thrown away as soon as
    /// it arrives. Says from which place on nobody has seen anything.
    pub fn cut(&mut self, safe: i64) -> i64 {
        self.waiting.clear();
        self.wanted = Some(self.wanted.map_or(safe, |wanted| wanted.max(safe)));
        self.fill();
        self.picture.min(self.sound)
    }

    /// Nothing more will come. What waits is still given away, and then the holding screen.
    pub fn end(&mut self) {
        self.over = true;
    }

    /// Is only the holding screen left?
    pub fn is_over(&self) -> bool {
        self.over && self.waiting.is_empty()
    }

    /// Everything that is due until this place, in its order.
    pub fn take(&mut self, due: i64) -> Vec<Tag> {
        let due = due - self.later;
        let mut taken = Vec::new();
        loop {
            if self.fill.is_none() && self.over && self.waiting.is_empty() {
                self.fill();
            }
            let next = match &mut self.fill {
                None => self.waiting.pop_front_if(|tag| tag.at <= due),
                Some(fill) => {
                    let (picture, sound) = (fill.next_picture(), fill.next_sound());
                    let back = self.waiting.front().map_or(i64::MAX, |tag| tag.at);
                    // None comes so near before the first real picture that both would be in the same place.
                    let has_picture = picture <= due && picture + 16 < back;
                    let has_sound = sound <= due && sound + 10 < back;
                    if has_picture && (picture <= sound || !has_sound) {
                        let number = fill.pictures as usize % self.holding.pictures.len();
                        fill.pictures += 1;
                        Some(Tag {
                            kind: Kind::Picture { fresh: number == 0 },
                            at: picture,
                            body: self.holding.pictures[number].clone(),
                        })
                    } else if has_sound {
                        fill.sounds += 1;
                        Some(Tag {
                            kind: Kind::Sound,
                            at: sound,
                            body: self.holding.silence.clone(),
                        })
                    } else if back <= due {
                        self.fill = None;
                        continue;
                    } else {
                        None
                    }
                }
            };
            let Some(tag) = next else {
                return taken;
            };
            match tag.kind {
                Kind::Picture { .. } => self.picture = tag.at,
                _ => self.sound = self.sound.max(tag.at),
            }
            taken.push(tag);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How late the trials are, as in the app.
    const DELAY: i64 = 10_000;
    /// A keyframe comes after so many pictures.
    const GROUP: i64 = 60;

    fn place(picture: i64) -> i64 {
        picture * 1000 / 30
    }

    /// What is in a tag. Each of the trial says when it was seen or heard by the user.
    fn body(what: &str) -> Arc<[u8]> {
        what.as_bytes().into()
    }

    fn words(tag: &Tag) -> &str {
        std::str::from_utf8(&tag.body).unwrap()
    }

    /// An encoder that needs its time, and somebody who sends. It goes on in steps of one picture.
    struct Trial {
        late: Late,
        delay: i64,
        /// How many pictures the encoder is behind.
        slow: i64,
        /// The picture that the window shows next.
        now: i64,
        /// What the window shows.
        shows: &'static str,
        /// What was put into the encoder, by picture.
        fed: Vec<&'static str>,
        sounds: i64,
        sent: Vec<Tag>,
    }

    impl Trial {
        fn new(delay: i64, slow: i64) -> Trial {
            let pictures = (0..GROUP).map(|n| body(&format!("hold{n}"))).collect();
            let holding = Holding {
                pictures,
                silence: body("silence"),
            };
            Trial {
                late: Late::new(holding, -delay),
                delay,
                slow,
                now: 0,
                shows: "first",
                fed: Vec::new(),
                sounds: 0,
                sent: Vec::new(),
            }
        }

        fn runs(&mut self, pictures: i64) {
            for _ in 0..pictures {
                self.fed.push(self.shows);
                let made = self.now - self.slow;
                if made >= 0 {
                    let what = self.fed[made as usize];
                    while self.sounds * 1024 * 1000 / STREAM_RATE <= place(made) {
                        let at = self.sounds * 1024 * 1000 / STREAM_RATE;
                        let heard = self.fed[(at * 30 / 1000) as usize];
                        self.sounds += 1;
                        self.late.push(Tag {
                            kind: Kind::Sound,
                            at,
                            body: body(heard),
                        });
                    }
                    self.late.push(Tag {
                        kind: Kind::Picture {
                            fresh: made % GROUP == 0,
                        },
                        at: place(made),
                        body: body(what),
                    });
                }
                self.now += 1;
                let due = place(self.now) - self.delay;
                self.sent.extend(self.late.take(due));
            }
        }

        /// As the recorder does it: one picture can be on its way at the click.
        fn cut(&mut self) -> i64 {
            self.shows = "held";
            self.late.cut(place(self.now + 1))
        }

        fn all(&self) -> Vec<&str> {
            self.sent.iter().map(words).collect()
        }

        fn has(&self, what: &str) -> bool {
            self.all().contains(&what)
        }

        /// What every stream needs: no picture is missing or comes twice, and every one of them can be shown.
        fn is_whole(&self) {
            let pictures: Vec<&Tag> = self
                .sent
                .iter()
                .filter(|tag| matches!(tag.kind, Kind::Picture { .. }))
                .collect();
            for two in pictures.windows(2) {
                let apart = two[1].at - two[0].at;
                assert!(
                    (15..=52).contains(&apart),
                    "{apart} ms between two pictures"
                );
                let is_held = |tag: &Tag| words(tag).starts_with("hold");
                if is_held(two[0]) != is_held(two[1]) {
                    let fresh = two[1].kind == Kind::Picture { fresh: true };
                    assert!(fresh, "{} after {}", words(two[1]), words(two[0]));
                }
            }
            assert!(pictures[0].kind == Kind::Picture { fresh: true });
            let longest = pictures
                .split(|tag| tag.kind == Kind::Picture { fresh: true })
                .map(<[_]>::len);
            assert!(longest.max().unwrap() < 60, "YouTube wants one every 2 s");
            let sounds: Vec<i64> = self
                .sent
                .iter()
                .filter(|tag| tag.kind == Kind::Sound)
                .map(|tag| tag.at)
                .collect();
            for two in sounds.windows(2) {
                let apart = two[1] - two[0];
                // Where the real sound comes back, one piece can be missing. Nobody hears that.
                assert!((8..=57).contains(&apart), "{apart} ms between two sounds");
            }
        }

        /// How many seconds after the window the last picture was sent.
        fn is_late(&self) -> f64 {
            (place(self.now) - self.sent.last().unwrap().at) as f64 / 1000.0
        }
    }

    #[test]
    fn liv_07_a_stream_begins_with_the_holding_screen_and_is_10_seconds_late() {
        let mut trial = Trial::new(DELAY, 5);
        trial.runs(299);
        assert!(!trial.has("first") && trial.has("hold59"));
        trial.runs(300);
        assert!(trial.has("first"));
        trial.is_whole();
        let late = trial.is_late();
        assert!((9.9..10.1).contains(&late), "{late}");
    }

    /// The most important test of streaming. At the click, the newest pictures are still in the encoder, and come out of it
    /// only afterwards.
    #[test]
    fn liv_07_nothing_from_before_the_click_is_sent_after_it() {
        // Also a fast encoder, and one that is nearly as slow as the delay. And at every place between two keyframes.
        for slow in [0, 1, 7, 45, 250] {
            for at in [600, 601, 629, 658, 659, 660] {
                let mut trial = Trial::new(DELAY, slow);
                trial.runs(at);
                trial.shows = "secret";
                trial.runs(90);
                trial.cut();
                // The picture that is on its way at the click still shows it.
                trial.fed.push("secret");
                trial.now += 1;
                trial.runs(900);
                assert!(!trial.has("secret"), "{slow} {at}");
                assert!(trial.has("first") && trial.has("held"), "{slow} {at}");
                let late = trial.is_late();
                assert!((9.9..10.1).contains(&late), "{late} {slow} {at}");
                trial.is_whole();
            }
        }
    }

    #[test]
    fn liv_07_what_was_sent_before_the_click_is_known() {
        let mut trial = Trial::new(DELAY, 5);
        trial.runs(900);
        let unseen = trial.cut();
        assert_eq!(unseen / 100, 199, "{unseen}"); // 20 seconds, because the last 10 wait
    }

    /// Going back to the conversation must not use up the delay.
    #[test]
    fn liv_07_a_second_cut_soon_after_the_first_takes_back_10_seconds_too() {
        let mut trial = Trial::new(DELAY, 5);
        trial.runs(600);
        trial.cut();
        trial.runs(100);
        trial.shows = "back";
        trial.runs(380); // it is seen for 2 seconds by now
        assert!(trial.has("back"));
        trial.shows = "secret";
        trial.runs(290);
        trial.cut();
        trial.runs(900);
        assert!(!trial.has("secret"));
        trial.is_whole();
    }

    #[test]
    fn liv_07_back_at_once_neither_hangs_nor_shows_what_was_before() {
        let mut trial = Trial::new(DELAY, 20);
        trial.runs(600);
        trial.shows = "secret";
        trial.runs(50);
        trial.cut();
        trial.cut(); // pressed twice
        trial.runs(1);
        trial.shows = "back";
        trial.runs(600);
        assert!(!trial.has("secret") && trial.has("back"));
        trial.is_whole();
    }

    #[test]
    fn liv_07_a_cut_before_anything_was_sent_leaves_only_the_holding_screen() {
        let mut trial = Trial::new(DELAY, 5);
        trial.shows = "secret";
        trial.runs(200);
        trial.cut();
        trial.runs(400);
        assert!(!trial.has("secret"));
        trial.is_whole();
    }

    /// Without the long delay there is still a short one. An encoder that is slower than that makes the stream later, once.
    #[test]
    fn liv_07_a_slow_encoder_cannot_keep_the_holding_screen_for_ever() {
        for slow in [5, 29, 45, 75] {
            let mut trial = Trial::new(1000, slow);
            trial.runs(600);
            assert!(trial.has("first"), "{slow}");
            trial.shows = "secret";
            trial.runs(20);
            trial.cut();
            // With only 1 second, a part of it was sent before the click.
            let before = trial.sent.len();
            trial.runs(600);
            let after: Vec<&str> = trial.sent[before..].iter().map(words).collect();
            assert!(
                !after.contains(&"secret") && after.contains(&"held"),
                "{slow}"
            );
        }
    }

    #[test]
    fn liv_03_a_stream_ends_with_what_waits_and_then_the_holding_screen() {
        let mut trial = Trial::new(DELAY, 0);
        trial.runs(600);
        trial.shows = "last";
        trial.runs(30);
        trial.late.end();
        for more in 0..390 {
            let due = place(trial.now + more) - DELAY;
            trial.sent.extend(trial.late.take(due));
        }
        assert!(trial.has("last") && trial.late.is_over());
        let end = trial
            .all()
            .iter()
            .rposition(|what| *what == "last")
            .unwrap();
        assert!(trial.all()[end + 1..].contains(&"hold30"));
        trial.is_whole();
    }

    /// Nobody can take something back that was sent, so a cut also counts while the stream ends.
    /// The encoder mixes each piece of sound with the one before it, and gives some of them away after a later picture.
    #[test]
    fn liv_07_a_sound_from_before_the_cut_is_not_sent_if_it_arrives_late() {
        let mut trial = Trial::new(1000, 0);
        trial.runs(90);
        trial.late.cut(3900);
        for (kind, at, what) in [
            (Kind::Sound, 3910, "before its picture"),
            (Kind::Picture { fresh: true }, 4000, "after"),
            (Kind::Sound, 3880, "secret"),
            (Kind::Sound, 4010, "after"),
        ] {
            let body = body(what);
            trial.late.push(Tag { kind, at, body });
        }
        trial.sent.extend(trial.late.take(5000));
        assert!(trial.has("after") && !trial.has("secret"));
    }

    #[test]
    fn liv_07_a_cut_works_while_a_stream_ends() {
        let mut trial = Trial::new(DELAY, 0);
        trial.runs(600);
        trial.shows = "secret";
        trial.runs(100);
        trial.late.end();
        trial.cut();
        for more in 0..390 {
            let due = place(trial.now + more) - DELAY;
            trial.sent.extend(trial.late.take(due));
        }
        assert!(!trial.has("secret"));
        trial.is_whole();
    }
}
