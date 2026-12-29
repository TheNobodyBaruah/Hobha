//! The sounds of a shot (ELM-07, ELM-14, VOI-13). Nothing is recorded: every sound is calculated here, so all of them
//! are Hobha's own (STG-15).
//!
//! Almost everything is made of two things. A [`Note`] is something that was struck and fades away, like a bell, a
//! stone or a drop. A [`Rush`] is air, water or leaves. How they are put together makes the character of a creature.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use hobha_domain::Avatar;

use crate::Shooter;
use crate::mixer::{Frame, RATE};

/// The moments of the scene, in seconds. They are the `BEATS` of `ui/src/stage/scene.ts`.
const JUMPS: f32 = 0.1;
const STANDS: f32 = 0.55;
const FIRES: f32 = 1.2;
const HITS: f32 = 1.7;
const DIZZY: f32 = 2.15;
const GONE: f32 = 2.95;
const SITS: f32 = 3.3;
/// How long the way down from the stool takes.
const DOWN: f32 = 0.45;
/// The whole scene.
const LASTS: f32 = 4.0;

/// Where a sound comes from: -1 is the left end of the table, and 1 the right end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side(pub f32);

/// The place that is kept clear around the user, in radians (`GAP` in `ui/src/stage/seats.ts`).
const GAP: f32 = 0.8;
/// Nobody is heard in one ear only.
const WIDTH: f32 = 0.6;

/// The side of the agent with this number, when so many sit at the table.
#[must_use]
pub fn side_of(seat: usize, count: usize) -> Side {
    let part = (seat as f32 + 0.5) / count.max(1) as f32;
    Side((PI + GAP / 2.0 + (TAU - GAP) * part).cos())
}

/// The user sits at the left end.
#[must_use]
pub fn user_side() -> Side {
    Side(-1.0)
}

/// How much of a sound from this side goes to the left and to the right ear. Both together are equally loud, wherever it
/// comes from.
#[must_use]
pub fn ears(side: Side) -> [f32; 2] {
    let angle = (side.0.clamp(-1.0, 1.0) * WIDTH + 1.0) * FRAC_PI_4;
    [angle.cos(), angle.sin()]
}

/// Everything that is heard in the scene of one shot.
#[must_use]
pub fn scene(shooter: Shooter, from: Side, to: Side) -> Vec<Frame> {
    let mut all = Track::new();
    jump(&mut all, from);
    let mut shot = Track::new();
    match shooter {
        Shooter::Agent(avatar) => bolt(&mut shot, avatar, from, to),
        Shooter::User => laser(&mut shot, from, to),
    }
    shot.make_as_loud_as(SHOT * to_our_ears(shooter));
    all.mix(&shot);
    hit(&mut all, to);
    let mut end = Track::new();
    breaks(&mut end, to);
    end.make_as_loud_as(BREAK);
    all.mix(&end);
    all.frames
}

/// How loud every shot is, so that no creature has a stronger blaster than the others.
const SHOT: f32 = 0.11;

/// The end of the target is the strongest moment of the scene.
const BREAK: f32 = 0.16;

/// Our ears hear high tones louder than low ones, and [`loudness`] does not know that. These numbers were measured
/// (ITU BS.1770).
fn to_our_ears(shooter: Shooter) -> f32 {
    match shooter {
        Shooter::Agent(Avatar::Frostpip) => 0.8,
        Shooter::Agent(Avatar::Voltkit) => 1.2,
        _ => 1.0,
    }
}

/// Up on the stool, and at the end down again. The way down is soft, so that the pieces of the target are still heard.
fn jump(track: &mut Track, side: Side) {
    for (at, lasts, hertz, bend, level) in [
        (JUMPS, STANDS - JUMPS, 230.0, 1.2, 1.0),
        (SITS, DOWN, 460.0, -1.2, 0.25),
    ] {
        let mut swing = Swing::default();
        track.add(at, lasts, [side; 2], 0.2 * level, |time| {
            let part = time / lasts;
            // It trembles a little, like a spring.
            let tremble = 0.08 * (time * 15.0 * TAU).sin() * (1.0 - part);
            swing.next(hertz * (bend * part + tremble).exp2()) * (PI * part).sin().sqrt()
        });
        let lands = Note::new(150.0, 0.04, WOOD);
        track.note(at + lasts, [side; 2], 0.25 * level, lands);
    }
}

/// Soft and round, like a rubber ball. Nobody is hurt.
fn hit(track: &mut Track, side: Side) {
    let here = [side; 2];
    track.note(HITS, here, 0.3, Note::new(340.0, 0.1, WOOD).bent(-1.0));
    track.note(HITS, here, 0.25, Note::new(130.0, 0.09, PURE).bent(-0.5));
}

/// When it breaks, a moment before the picture shows only pieces.
const BREAKS: f32 = GONE - 0.05;

/// The target breaks: a hard crack, and many sharp pieces, like a thick plate on a stone floor. There is no melody in
/// it, because this is not a prize (the owner's decision).
fn breaks(track: &mut Track, side: Side) {
    let mut chance = Noise(43);
    track.blast(BREAKS, 0.5, side, 0.9, (9000.0, 900.0), 0.07);
    track.blast(BREAKS + 0.05, 0.5, side, 0.45, (6000.0, 1500.0), 0.12);
    track.note(
        BREAKS,
        [side; 2],
        0.6,
        Note::new(180.0, 0.07, WOOD).bent(-1.2),
    );
    for i in 0..46 {
        let part = i as f32 / 46.0;
        let time = 0.02 + 0.8 * part * part + chance.up_to(0.02);
        let far = Side(side.0 + chance.next() * 0.7);
        // No two pieces fit together, so nobody hears a tune.
        let piece = Note::new(
            1100.0 + chance.up_to(4200.0),
            0.01 + chance.up_to(0.022),
            METAL,
        );
        track.note(
            BREAKS + time,
            [far; 2],
            (0.36 - 0.24 * part) * (0.4 + chance.up_to(0.6)),
            piece,
        );
    }
}

/// The blaster, the way of the bolt and what it does when it hits. See `ui/src/stage/bolts.ts` for how each one looks.
fn bolt(track: &mut Track, avatar: Avatar, from: Side, to: Side) {
    let (here, way, there) = ([from; 2], [from, to], [to; 2]);
    let flies = HITS - FIRES;
    // Where something is that left the blaster and flies along, this long after the shot.
    let along = |time: f32| [Side(from.0 + (to.0 - from.0) * time / flies); 2];
    let mut chance = Noise(avatar as u32 + 1);
    // Every toy blaster goes "pop".
    let pop = |hertz| Note::new(hertz, 0.06, PURE).bent(-1.3);
    match avatar {
        // Glowing coals that crackle.
        Avatar::Emberling => {
            track.note(FIRES, here, 0.5, pop(420.0));
            track.rush(FIRES, flies, way, 1.0, Rush::new(350.0, 1000.0, 17.0));
            track.rush(HITS, 0.6, there, 1.0, Rush::new(300.0, 1400.0, 13.0));
            for i in 0..34 {
                let time = 0.04 * i as f32 + chance.up_to(0.03);
                let hertz = 1400.0 + chance.up_to(2600.0);
                let side = along(time.min(flies));
                let crackle = Note::new(hertz, 0.004, WOOD);
                track.note(FIRES + time, side, 0.2 + chance.up_to(0.5), crackle);
            }
        }
        // Bubbles, and then drops that fall down again.
        Avatar::Dewdrop => {
            track.note(FIRES, here, 0.6, Note::new(300.0, 0.06, PURE).bent(1.3));
            for i in 0..6 {
                let time = 0.05 + 0.075 * i as f32;
                let bubble = Note::new(420.0 + chance.up_to(420.0), 0.045, PURE).bent(1.0);
                track.note(FIRES + time, along(time), 0.5, bubble);
            }
            track.rush(HITS, 0.45, there, 1.2, Rush::new(2600.0, 700.0, 0.0));
            for i in 0..11 {
                let time = 0.1 + 0.075 * i as f32 + chance.up_to(0.04);
                let drop = Note::new(700.0 + chance.up_to(900.0), 0.035, PURE).bent(0.8);
                track.note(HITS + time, there, 0.5 - 0.03 * i as f32, drop);
            }
        }
        // Leaves in a spiral, and the wooden tone of a flute.
        Avatar::Sproutkin => {
            track.note(FIRES, here, 0.4, pop(520.0));
            track.rush(FIRES, flies, way, 1.0, Rush::new(1500.0, 2600.0, 8.0));
            track.note(FIRES, way, 0.4, Note::new(523.3, 0.3, FLUTE).bent(0.6));
            track.rush(HITS, 0.95, there, 1.0, Rush::new(2600.0, 1100.0, 9.0));
            for (i, hertz) in [784.0, 659.3, 523.3].into_iter().enumerate() {
                let at = HITS + 0.08 + 0.14 * i as f32;
                track.note(at, there, 0.35, Note::new(hertz, 0.14, FLUTE));
            }
        }
        // A buzz with sharp corners, and sparks.
        Avatar::Voltkit => {
            track.note(FIRES, here, 0.5, pop(900.0));
            let mut swing = Swing::default();
            track.add(FIRES, flies, way, 0.5, |time| {
                let zigzag = 4.0 * ((time * 5.0).fract() - 0.5).abs() - 1.0; // the same corners as its way
                (swing.next(560.0 * zigzag.exp2()) * 3.0).tanh() * (1.0 - time)
            });
            let mut swing = Swing::default();
            track.add(HITS, 0.3, there, 0.5, |time| {
                (swing.next(1200.0 * (-6.0 * time).exp2()) * 3.0).tanh() * (1.0 - time / 0.3)
            });
            for i in 0..16 {
                let time = 0.04 * i as f32 + chance.up_to(0.03);
                let spark = Note::new(2400.0 + chance.up_to(2600.0), 0.012, METAL);
                track.note(HITS + time, there, 0.4 - 0.02 * i as f32, spark);
            }
        }
        // One large stone that breaks into pebbles.
        Avatar::Pebblepuff => {
            track.note(FIRES, here, 0.8, Note::new(190.0, 0.08, WOOD).bent(-0.6));
            for i in 0..5 {
                let time = 0.08 + 0.085 * i as f32;
                let tock = Note::new(300.0 + chance.up_to(120.0), 0.03, WOOD);
                track.note(FIRES + time, along(time), 0.5, tock);
            }
            track.note(HITS, there, 0.9, Note::new(150.0, 0.1, WOOD).bent(-0.5));
            for i in 0..13 {
                let time = 0.05 + 0.07 * i as f32 + chance.up_to(0.04);
                let pebble = Note::new(420.0 + chance.up_to(700.0), 0.022, WOOD);
                track.note(HITS + time, there, 0.6 - 0.035 * i as f32, pebble);
            }
        }
        // Thin ice and glass.
        Avatar::Frostpip => {
            track.note(FIRES, here, 0.4, Note::new(1568.0, 0.12, GLASS));
            track.rush(FIRES, flies, way, 0.35, Rush::new(4200.0, 5600.0, 0.0));
            for i in 0..6 {
                let time = 0.05 + 0.075 * i as f32;
                let flake = Note::new(1700.0 + chance.up_to(1500.0), 0.08, GLASS);
                track.note(FIRES + time, along(time), 0.3, flake);
            }
            for i in 0..12 {
                // They float down.
                let hertz = 3300.0 * (-0.11 * i as f32).exp2() + chance.up_to(120.0);
                let at = HITS + 0.07 * i as f32;
                track.note(at, there, 0.4, Note::new(hertz, 0.16, GLASS));
            }
        }
        // A small ghost that sings, and wavers from side to side.
        Avatar::Wispling => {
            track.rush(FIRES, flies, way, 0.4, Rush::new(700.0, 1000.0, 3.0));
            let mut swing = Swing::default();
            let lasts = GONE - FIRES;
            track.add(FIRES, lasts, [from, to], 0.8, |time| {
                let part = time / lasts;
                let wavers = 0.3 * (time * 2.2 * TAU).sin() + 0.04 * (time * 7.0 * TAU).sin();
                swing.next(620.0 * (wavers - 0.7 * part).exp2()) * (PI * part).sin().sqrt()
            });
        }
        // A harp: up with the petals, and down in a shower.
        Avatar::Petalmoth => {
            let tones = [587.3, 659.3, 784.0, 880.0, 1046.5, 1174.7, 1318.5, 1568.0];
            track.rush(FIRES, flies, way, 0.3, Rush::new(1000.0, 1500.0, 21.0));
            for (i, hertz) in tones.into_iter().enumerate() {
                let time = 0.06 * i as f32;
                track.note(FIRES + time, along(time), 0.4, Note::new(hertz, 0.16, HARP));
            }
            for i in 0..11 {
                let hertz = tones[(7 - i * 2 / 3) - i % 2];
                let at = HITS + 0.085 * i as f32;
                track.note(
                    at,
                    there,
                    0.4 - 0.02 * i as f32,
                    Note::new(hertz, 0.14, HARP),
                );
            }
        }
        // A wheel that ticks, a clang, and nuts that fall on the table.
        Avatar::Clankcub => {
            track.note(FIRES, here, 0.6, Note::new(330.0, 0.07, METAL));
            for i in 0..14 {
                let time = 0.035 * i as f32;
                let tick = Note::new(if i % 2 == 0 { 880.0 } else { 990.0 }, 0.012, METAL);
                track.note(FIRES + time, along(time), 0.45, tick);
            }
            track.note(HITS, there, 0.7, Note::new(415.0, 0.25, METAL));
            for i in 0..9 {
                let time = 0.12 + 0.09 * i as f32 + chance.up_to(0.04);
                let nut = Note::new(1200.0 + chance.up_to(900.0), 0.04, METAL);
                track.note(HITS + time, there, 0.4 - 0.03 * i as f32, nut);
            }
        }
        // One long tone that falls from the sky, with small bells behind it.
        Avatar::Starlet => {
            track.note(FIRES, way, 0.7, Note::new(2300.0, 0.4, FLUTE).bent(-1.5));
            for i in 0..8 {
                let time = 0.03 + 0.06 * i as f32;
                let hertz = 2800.0 * (-0.14 * i as f32).exp2();
                track.note(FIRES + time, along(time), 0.2, Note::new(hertz, 0.07, BELL));
            }
            for (i, hertz) in [784.0, 987.8, 1174.7, 1568.0].into_iter().enumerate() {
                let at = HITS + 0.07 * i as f32;
                track.note(at, there, 0.5, Note::new(hertz, 0.25, BELL));
            }
        }
    }
}

/// The eyes begin to glow, and then there is one steady tone. It never flickers, like the light.
fn laser(track: &mut Track, from: Side, to: Side) {
    let ends = DIZZY + 0.6;
    let over = |time: f32| 1.0 - soft(time, DIZZY + 0.15, ends);
    let mut hum = Swing::default();
    track.add(STANDS, ends - STANDS, [from; 2], 0.25, |time| {
        let time = STANDS + time;
        let glows = soft(time, STANDS, FIRES);
        hum.next(196.0 * (glows - 1.0).exp2()) * glows * over(time)
    });
    for (begins, side) in [(FIRES, from), (HITS, to)] {
        // One tone and those above it, each softer than the one below.
        let mut tones: [Swing; 7] = Default::default();
        track.add(begins, ends - begins, [side; 2], 0.3, |time| {
            let level = soft(time, 0.0, 0.2) * over(begins + time);
            let sum = tones.iter_mut().enumerate().map(|(i, tone)| {
                let over_it = (i + 1) as f32;
                tone.next(196.0 * over_it) / over_it
            });
            sum.sum::<f32>() * level
        });
    }
    track.rush(
        HITS,
        ends - HITS,
        [to; 2],
        0.12,
        Rush::new(3000.0, 3000.0, 0.0),
    );
}

/// From 0 to 1 between two moments. It begins and ends slowly.
fn soft(time: f32, from: f32, to: f32) -> f32 {
    let part = ((time - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How a struck thing sounds: its tones, compared with the lowest one, and how loud each is.
type Tones = &'static [(f32, f32)];
const PURE: Tones = &[(1.0, 1.0)];
const FLUTE: Tones = &[(1.0, 1.0), (2.0, 0.18), (3.0, 0.08)];
const HARP: Tones = &[(1.0, 1.0), (2.0, 0.4), (3.0, 0.15), (4.0, 0.08)];
const WOOD: Tones = &[(1.0, 1.0), (2.4, 0.35), (4.1, 0.12)];
const BELL: Tones = &[(1.0, 1.0), (2.76, 0.35), (5.4, 0.12)];
const GLASS: Tones = &[(1.0, 1.0), (2.32, 0.4), (4.25, 0.15)];
const METAL: Tones = &[(1.0, 1.0), (1.47, 0.7), (2.09, 0.5), (3.31, 0.35)];

/// Something that was struck.
struct Note {
    hertz: f32,
    /// After this many seconds, about a third is left of it.
    fall: f32,
    tones: Tones,
    /// How many octaves it goes up or down.
    bend: f32,
}

impl Note {
    fn new(hertz: f32, fall: f32, tones: Tones) -> Note {
        Note {
            hertz,
            fall,
            tones,
            bend: 0.0,
        }
    }

    fn bent(self, bend: f32) -> Note {
        Note { bend, ..self }
    }
}

/// Air, water or leaves that rush by: noise, of which only one height is left.
struct Rush {
    /// Its height at the beginning and at the end.
    from: f32,
    to: f32,
    /// How often in a second it gets louder and softer. 0 for never.
    flutters: f32,
}

impl Rush {
    fn new(from: f32, to: f32, flutters: f32) -> Rush {
        Rush { from, to, flutters }
    }
}

/// The scene while it is being made.
struct Track {
    frames: Vec<Frame>,
}

/// Every sound begins and ends within this many seconds, and never at once, because that would click.
const EDGE: f32 = 0.002;

impl Track {
    fn new() -> Track {
        Track {
            frames: vec![[0.0; 2]; (LASTS * RATE as f32) as usize],
        }
    }

    /// Adds one sound. `sound` gets the seconds since it began, and is asked for one frame after the other.
    /// Meanwhile it moves from the first side to the second.
    fn add(
        &mut self,
        at: f32,
        lasts: f32,
        way: [Side; 2],
        level: f32,
        mut sound: impl FnMut(f32) -> f32,
    ) {
        let first = (at * RATE as f32) as usize;
        let count = (lasts * RATE as f32) as usize;
        for (i, frame) in self.frames.iter_mut().skip(first).take(count).enumerate() {
            let time = i as f32 / RATE as f32;
            let edge = (time.min(lasts - time) / EDGE).clamp(0.0, 1.0);
            let one = sound(time) * edge * level;
            let side = way[0].0 + (way[1].0 - way[0].0) * time / lasts;
            let [left, right] = ears(Side(side));
            frame[0] += one * left;
            frame[1] += one * right;
        }
    }

    fn note(&mut self, at: f32, way: [Side; 2], level: f32, note: Note) {
        let mut swings = vec![Swing::default(); note.tones.len()];
        // After six times `fall`, nobody hears it any more.
        self.add(at, note.fall * 6.0, way, level, |time| {
            let left = (-time / note.fall).exp();
            let hertz = note.hertz * (note.bend * (1.0 - left)).exp2();
            let tones = swings.iter_mut().zip(note.tones);
            let sum = tones.map(|(swing, (above, loud))| swing.next(hertz * above) * loud);
            sum.sum::<f32>() * left
        });
    }

    fn rush(&mut self, at: f32, lasts: f32, way: [Side; 2], level: f32, rush: Rush) {
        let (mut noise, mut only) = (Noise(7), Only::default());
        self.add(at, lasts, way, level, |time| {
            let part = time / lasts;
            let hertz = rush.from + (rush.to - rush.from) * part;
            let flutter = 1.0 - 0.45 * (1.0 - (time * rush.flutters * TAU).cos());
            // Quickly there, and slowly gone.
            let loud = (part / 0.15).min(1.0) * (1.0 - part);
            only.next(noise.next(), hertz) * flutter * loud
        });
    }

    /// Something that bursts: noise that is there at once, and gets duller while it fades. `hertz` is the highest tone
    /// that is left of it, at the beginning and at the end.
    fn blast(&mut self, at: f32, lasts: f32, side: Side, level: f32, hertz: (f32, f32), fall: f32) {
        let (mut noise, mut only) = (Noise((at * 1e6) as u32 | 1), Only::default());
        self.add(at, lasts, [side; 2], level, |time| {
            let left = (-time / fall).exp();
            only.next(noise.next(), hertz.1 + (hertz.0 - hertz.1) * left);
            (only.low * 2.5).tanh() * left * (1.0 - time / lasts)
        });
    }

    fn mix(&mut self, other: &Track) {
        for (frame, more) in self.frames.iter_mut().zip(&other.frames) {
            frame[0] += more[0];
            frame[1] += more[1];
        }
    }

    /// Makes everything louder or softer by the same amount.
    fn make_as_loud_as(&mut self, wanted: f32) {
        let factor = wanted / loudness(&self.frames).max(0.001);
        for one in self.frames.iter_mut().flatten() {
            *one *= factor;
        }
    }
}

/// How loud something is on average, without the quiet moments between the sounds.
fn loudness(frames: &[Frame]) -> f32 {
    let power = |frames: &[Frame]| {
        let sum: f32 = frames.iter().flatten().map(|one| one * one).sum();
        sum / frames.len() as f32
    };
    let mut parts: Vec<f32> = frames.chunks(RATE / 20).map(power).collect();
    let loudest = parts.iter().copied().fold(0.0, f32::max);
    parts.retain(|part| *part > loudest / 30.0);
    (parts.iter().sum::<f32>() / parts.len().max(1) as f32).sqrt()
}

/// One pure tone. It remembers how far it has swung, so that its height can change without a click.
#[derive(Clone, Default)]
struct Swing(f32);

impl Swing {
    fn next(&mut self, hertz: f32) -> f32 {
        self.0 = (self.0 + hertz / RATE as f32).fract();
        (self.0 * TAU).sin()
    }
}

/// Numbers without any order, from -1 to 1. They are the same every time, so a sound never changes.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        // "Xorshift": a few shifts mix the bits so well that no pattern is heard.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// From 0 to `most`.
    fn up_to(&mut self, most: f32) -> f32 {
        (self.next() + 1.0) / 2.0 * most
    }
}

/// Lets only the tones near one height through.
#[derive(Default)]
struct Only {
    low: f32,
    near: f32,
}

impl Only {
    fn next(&mut self, one: f32, hertz: f32) -> f32 {
        let step = 2.0 * (PI * hertz / RATE as f32).sin();
        self.low += step * self.near;
        let high = one - self.low - 0.6 * self.near;
        self.near += step * high;
        self.near
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Side = Side(-1.0);
    const RIGHT: Side = Side(1.0);

    /// All eleven, from the left to the right.
    fn all() -> Vec<(Shooter, Vec<Frame>)> {
        let agents = Avatar::ALL.into_iter().map(Shooter::Agent);
        let shooters = agents.chain([Shooter::User]);
        shooters
            .map(|shooter| (shooter, scene(shooter, LEFT, RIGHT)))
            .collect()
    }

    fn between(frames: &[Frame], from: f32, to: f32) -> &[Frame] {
        &frames[(from * RATE as f32) as usize..(to * RATE as f32) as usize]
    }

    fn peak(frames: &[Frame]) -> f32 {
        frames
            .iter()
            .flatten()
            .fold(0.0, |most, one| most.max(one.abs()))
    }

    /// The page shows the scene, and this file makes its sound. Both have to know the same moments.
    #[test]
    fn elm_07_the_sounds_have_the_times_of_the_picture() {
        let page = include_str!("../../../ui/src/stage/scene.ts");
        for (name, time) in [
            ("stands", STANDS),
            ("fires", FIRES),
            ("hits", HITS),
            ("dizzy", DIZZY),
            ("gone", GONE),
            ("sits", SITS),
        ] {
            assert!(page.contains(&format!("  {name}: {time},")), "{name}");
        }
        assert!(page.contains(&format!("SCENE = {}\n", LASTS * 1000.0).replace('\n', "")));
        assert!(page.contains(&format!("const down = sits + {DOWN}")));
        assert!(page.contains(&format!("soft(time, {JUMPS}, stands)")));
    }

    #[test]
    fn voi_05_sounds_come_from_the_seats_of_the_picture() {
        let page = include_str!("../../../ui/src/stage/seats.ts");
        assert!(page.contains(&format!("const GAP = {GAP}")));
        assert!(page.contains("Math.PI + GAP / 2 + ((2 * Math.PI - GAP) * (i + 0.5)) / count"));
        assert!(page.contains("x: LONG * Math.cos(angle)"));
        // Two agents: across from each other. Three: the second one sits at the right end.
        assert!((side_of(0, 2).0 - side_of(1, 2).0).abs() < 0.001);
        assert!(side_of(1, 3).0 > 0.999);
        assert!(side_of(0, 10).0 < -0.7 && side_of(4, 10).0 > 0.9);
    }

    #[test]
    fn voi_13_every_scene_begins_and_ends_silent_and_is_never_too_loud() {
        for (shooter, frames) in all() {
            assert_eq!(frames.len(), 4 * RATE);
            assert!(frames.iter().flatten().all(|one| one.is_finite()));
            assert_eq!(peak(between(&frames, 0.0, JUMPS)), 0.0, "{shooter:?}");
            assert!(peak(between(&frames, 3.98, 4.0)) < 0.01, "{shooter:?}");
            let peak = peak(&frames);
            assert!((0.2..0.95).contains(&peak), "{shooter:?}: {peak}");
        }
    }

    #[test]
    fn voi_13_the_ten_blasters_and_the_laser_are_different_and_equally_loud() {
        let all = all();
        for (i, (shooter, frames)) in all.iter().enumerate() {
            let shot = between(frames, FIRES, GONE - 0.05);
            let loud = loudness(shot);
            assert!((0.07..0.16).contains(&loud), "{shooter:?}: {loud}");
            for (other, others) in &all[..i] {
                assert_ne!(shot, between(others, FIRES, GONE - 0.05), "{other:?}");
            }
        }
    }

    #[test]
    fn voi_05_the_shot_flies_from_one_side_to_the_other() {
        let power = |frames: &[Frame], ear: usize| -> f32 {
            frames.iter().map(|frame| frame[ear] * frame[ear]).sum()
        };
        for (shooter, frames) in all() {
            let jump = between(&frames, JUMPS, STANDS);
            assert!(power(jump, 0) > 4.0 * power(jump, 1), "{shooter:?}");
            let hit = between(&frames, HITS, HITS + 0.1);
            assert!(power(hit, 1) > power(hit, 0), "{shooter:?}");
            let burst = between(&frames, GONE, GONE + 0.3);
            assert!(power(burst, 1) > 2.0 * power(burst, 0), "{shooter:?}");
        }
    }
}
