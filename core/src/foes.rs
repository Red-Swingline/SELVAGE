//! Things in the dark, as plain data. `lib.rs` moves them.
use crate::life::{DASHED, PULSED};
use alloc::vec::Vec;

/// Blind scissors. They go to noise.
pub struct Snip {
    pub x: f32,
    pub y: f32,
    pub home: (f32, f32),
    pub goal: (f32, f32),
    pub angle: f32,
    pub alert: f32,
    pub wait: f32,
    pub chop: f32,
    pub stun: f32,
    /// Above 0.22 winding up, above 0 leaping, below 0 recovering.
    pub lunge: f32,
    pub dead: bool,
}

/// Wears the shape of an echo. Its eyes are open.
pub struct Mimic {
    pub x: f32,
    pub y: f32,
    pub home: (f32, f32),
    /// Seconds of hunting left.
    pub wake: f32,
    /// Shudders before it runs.
    pub warn: f32,
    pub stun: f32,
    pub dead: bool,
}

/// Eats light. Loses you when yours is out.
pub struct Moth {
    pub x: f32,
    pub y: f32,
    pub home: (f32, f32),
    pub dead: bool,
}

/// A spinning blade on a fixed thread. Cannot be stopped.
pub struct Shear {
    pub a: (f32, f32),
    pub b: (f32, f32),
    pub period: f32,
    pub x: f32,
    pub y: f32,
}

/// The same blade, off its thread. It goes to the last thing it heard.
pub struct Stalker {
    pub a: (f32, f32),
    pub b: (f32, f32),
    /// Where along the rail, 0 to 1, and where it wants to be.
    pub k: f32,
    pub goal: f32,
    pub v: f32,
    /// Seconds before it gives up and paces.
    pub alert: f32,
}

impl Stalker {
    pub fn at(&self) -> (f32, f32) {
        (self.a.0 + (self.b.0 - self.a.0) * self.k, self.a.1 + (self.b.1 - self.a.1) * self.k)
    }
}

pub const JAW: f32 = 62.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bite {
    Open,
    Wind(f32),
    Snap(f32),
    Shut(f32),
}
pub struct Jaw {
    pub x: f32,
    pub y: f32,
    pub bite: Bite,
    /// How long you have been standing in it.
    pub taste: f32,
}

/// A long blade turning about a pin. Loud noise turns it back.
pub struct Hand {
    pub x: f32,
    pub y: f32,
    pub reach: f32,
    pub angle: f32,
    pub speed: f32,
    pub want: f32,
    pub rest: f32,
}

/// Your reflection.
pub struct Twin {
    pub x: f32,
    pub y: f32,
    pub stun: f32,
    pub seated: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hunt {
    Hover(f32),
    /// Lines up a cut. The line locks before the end.
    Aim(f32),
    Cut(f32),
    /// Buried in the wall, with its pin showing.
    Stuck(f32),
}
pub const MAW_HP: u32 = 5;
/// The great shears.
pub struct Maw {
    pub x: f32,
    pub y: f32,
    pub dir: (f32, f32),
    pub from: (f32, f32),
    pub hp: u32,
    pub hunt: Hunt,
    pub chain: u32,
    pub flash: f32,
}
/// Where it has cut the cloth.
pub struct Scar {
    pub a: (f32, f32),
    pub b: (f32, f32),
    pub age: f32,
}
pub const SCAR: f32 = 7.0;

/// A rooted needle that shoots at whatever it hears.
pub struct Needle {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    /// Counts down to the shot while above zero.
    pub aim: f32,
    pub rest: f32,
    pub dead: bool,
}

pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub dead: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Drift(f32),
    /// Winding up: seconds left, action.
    Wind(f32, u8),
    Dash(f32),
    /// Spent, and open to a hit.
    Spent(f32),
}

/// Your first life. It moves to the rhythm you once moved to.
pub struct First {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub dir: (f32, f32),
    pub hp: u32,
    pub mood: Mood,
    pub moves: Vec<(f32, u8)>,
    pub next: usize,
    pub flash: f32,
    /// Dashes still to come in this chain.
    pub chain: u32,
}

/// What the First leaves behind: its last few seconds, over and over.
pub struct Shade {
    /// Where it was, 30 times a second, and whether it was dashing.
    pub path: Vec<(f32, f32, bool)>,
    /// Seconds into the path. Below zero it is gathering itself.
    pub t: f32,
}

impl Shade {
    pub fn at(&self) -> (f32, f32, bool) {
        self.path[((self.t.max(0.0) * 30.0) as usize).min(self.path.len() - 1)]
    }
}

pub const FIRST_HP: u32 = 14;

impl First {
    pub fn new(x: f32, y: f32, moves: Vec<(f32, u8)>) -> Self {
        First {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            dir: (-1.0, 0.0),
            hp: FIRST_HP,
            mood: Mood::Drift(2.2),
            moves,
            next: 0,
            flash: 0.0,
            chain: 0,
        }
    }
    /// 0, 1, 2 as it comes undone.
    pub fn phase(&self) -> u32 {
        match self.hp {
            10.. => 0,
            5..=9 => 1,
            _ => 2,
        }
    }
    /// Take the next remembered action.
    pub fn recall(&mut self) -> u8 {
        let kind = self.moves[self.next % self.moves.len()].1;
        self.next += 1;
        if kind & PULSED != 0 { PULSED } else { DASHED }
    }
    pub fn pause(&self) -> f32 {
        let gap = self.moves[self.next % self.moves.len()].0;
        gap * [0.75, 0.5, 0.32][self.phase() as usize]
    }
}
