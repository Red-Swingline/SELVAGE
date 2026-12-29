//! SELVAGE. All rules, visuals and sound. No OS, no SDL: input goes in;
//! triangles, samples and save data come out.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod art;
pub mod audio;
mod draw;
mod foes;
pub mod font;
pub mod gfx;
mod grid;
pub mod life;
pub mod rooms;
pub mod tongue;
#[cfg(test)]
mod tests;

use alloc::{vec, vec::Vec};
use audio::{Sfx, Synth};
use foes::{Bite, First, Hand, Hunt, Jaw, Maw, Mimic, Mood, Moth, Needle, Scar, Shade, Shear, Shot, Snip, Stalker, Twin, JAW, MAW_HP, SCAR};
use gfx::{Color, Frame};
use grid::Grid;
use libm::{atan2f, cosf, expf, sinf, sqrtf};
use life::{Life, Run, Save, DASHED, PULSED};
use rooms::{at, Law, COLS, PLAIN, ROWS, TILE, TOP};

pub const WIDTH: f32 = 1280.0;
pub const HEIGHT: f32 = 720.0;

const STEP: f32 = 1.0 / 120.0;
/// Half the player's body, in pixels.
const HALF: f32 = 15.0;
const RUN: f32 = 300.0;
const SNEAK: f32 = 135.0;
const DASH: f32 = 1150.0;
const DASH_TIME: f32 = 0.15;
const DASH_WAIT: f32 = 0.42;
const PULSE_COST: f32 = 12.0;
/// How far a pulse stuns, unties and shatters.
const PULSE_REACH: f32 = 170.0;
const PULSE_WAIT: f32 = 0.6;
/// Seconds of stillness before the light starts to go.
const STILL: f32 = 1.4;
/// Seconds in the dark before it reaches you.
const REACHED: f32 = 14.0;
/// Seconds for trodden cloth to give way, and to knit again.
const FRAY: f32 = 0.8;
const KNIT: f32 = 6.0;
/// How long a husk stands.
const HUSK: f32 = 9.0;
pub const MEND_AT: (f32, f32) = (330.0, 560.0);
pub const CUT_AT: (f32, f32) = (950.0, 560.0);
/// Where a life put down is waiting.
pub const ON_AT: (f32, f32) = (640.0, 462.0);
/// How long everything stops when you fall, so you can see what did it.
const HALT: f32 = 0.55;
/// Below this she can hardly hear you; above the other she knows where you are.
const QUIET: f32 = 0.3;
const LOUD: f32 = 0.65;
/// The first room she can reach.
const REACHES: usize = 11;
/// How long to lie on a mark before you stay there.
const LIE: f32 = 2.2;
/// How long a scrap can be read.
const READ: f32 = 9.0;
const FULL: f32 = 100.0;
/// How much of the thread each fall costs. The last one ends the life.
const QUARTER: f32 = 25.0;
const TRAIL: usize = 26;
const MAX_SPARKS: usize = 300;

/// `move_y` is positive downwards. Buttons are "held"; the core finds presses.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub move_x: f32,
    pub move_y: f32,
    pub dash: u32,
    pub pulse: u32,
    pub sneak: u32,
    pub pause: u32,
    /// What is being held, so the controls can be named: one of the below.
    pub device: u32,
}
pub const KEYBOARD: u32 = 0;
pub const GAMEPAD: u32 = 1;
pub const SWITCH: u32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scene {
    Title,
    Play,
    Dying(f32),
    /// The First is down; pick a seam.
    Choice,
    Ending { mend: bool, t: f32 },
}

#[derive(Clone, Copy, PartialEq)]
enum Voice {
    Own,
    Echo,
    /// Hurts the player.
    First,
}

struct Wave {
    x: f32,
    y: f32,
    age: f32,
    power: f32,
    voice: Voice,
    spent: bool,
}

impl Wave {
    const LIFE: f32 = 0.95;
    fn radius(&self) -> f32 {
        16.0 + self.age * if self.voice == Voice::First { 430.0 } else { 820.0 }
    }
    fn strength(&self) -> f32 {
        let left = (1.0 - self.age / Self::LIFE).max(0.0);
        self.power * left * left
    }
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    total: f32,
    color: Color,
}

struct Mote {
    x: f32,
    y: f32,
    light: f32,
}

/// A past life walking this room again.
struct Echo {
    /// Index into `save.recent`.
    life: usize,
    x: f32,
    y: f32,
    at: usize,
    dash: f32,
    gone: bool,
}

struct Player {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    dir: (f32, f32),
    light: f32,
    dash_left: f32,
    dash_wait: f32,
    pulse_wait: f32,
    safe: f32,
    stretch: f32,
    stretch_v: f32,
    tilt: f32,
    look: (f32, f32),
    blink: f32,
    flash: f32,
    step: f32,
    still: f32,
    /// Flame, 0 to 1. At 0 it goes out until struck again.
    ember: f32,
    out: bool,
    /// How close a dead flame is to catching, 0 to 1.
    heat: f32,
    /// Seconds spent in the dark. Something is counting them.
    dread: f32,
    /// Getting up after a fall.
    dazed: f32,
}

pub struct Game {
    pub scene: Scene,
    pub save: Save,
    /// Set when `save` changed; the platform writes it and clears this.
    pub save_dirty: bool,
    /// The player asked to leave.
    pub quit: bool,
    /// The path walked this life: cutter, or mender.
    pub cut: bool,
    /// Show the buttons during play, to follow someone else's hands.
    pub show_hands: bool,
    pub synth: Synth,
    pub frame: Frame,
    paused: bool,
    p: Player,
    /// The most light this life can still hold.
    cap: f32,
    /// Spools carried: each takes the next fall for you.
    spare: u32,
    /// Spools used up in this life, one bit a room.
    taken: u32,
    spool: Option<(f32, f32)>,
    /// Seconds left of watching the lost piece drop.
    lost: f32,
    room: usize,
    /// Which layout of the room this is; see `rooms::lay`.
    place: usize,
    /// Two of you have stood here together.
    unlaced: bool,
    /// Which seats of the nook are taken, and for how long both have been.
    sat: [bool; 2],
    together: f32,
    /// The scrap being read, and for how long.
    reading: Option<(usize, f32)>,
    /// What brought you down.
    killer: Option<(f32, f32)>,
    /// Noise made in this room, and how loud you have been lately, 0 to 1.
    din: f32,
    ear: f32,
    /// Where she feels for you, and where you were last heard.
    her: (f32, f32),
    heard: (f32, f32),
    hum: f32,
    /// Seconds to the next heartbeat.
    beat: f32,
    /// How hard the controller shakes: slow, and fast.
    thud: (f32, f32),
    /// The setting under the cursor, and whether the stick is still leaning.
    row: usize,
    /// The system's own language.
    home: usize,
    leaning: bool,
    life: Life,
    flags: u8,
    ticks: u32,
    solid: Vec<bool>,
    lit: Vec<f32>,
    grid: Grid,
    waves: Vec<Wave>,
    sparks: Vec<Spark>,
    trail: Vec<(f32, f32)>,
    motes: Vec<Mote>,
    echoes: Vec<Echo>,
    snips: Vec<Snip>,
    shears: Vec<Shear>,
    needles: Vec<Needle>,
    mimics: Vec<Mimic>,
    moths: Vec<Moth>,
    knots: Vec<(f32, f32)>,
    /// The same, all of them, in the order this life has to take them.
    tied: Vec<(f32, f32)>,
    /// Seconds into the knots' song.
    song: f32,
    /// How long you have been lying on a mark.
    lying: f32,
    irons: Vec<(f32, f32)>,
    stalkers: Vec<Stalker>,
    jaws: Vec<Jaw>,
    hands: Vec<Hand>,
    twin: Option<Twin>,
    maw: Option<Maw>,
    scars: Vec<Scar>,
    /// What a pulse left standing, and for how long.
    husk: Option<(f32, f32, f32)>,
    gap: Vec<bool>,
    /// Seconds since each tile was trodden, or 0.
    fray: Vec<f32>,
    /// Last firm ground.
    firm: (f32, f32),
    /// How far the loom has pulled, for drawing.
    blown: (f32, f32),
    balk: f32,
    shots: Vec<Shot>,
    first: Option<First>,
    /// Where the First has just been, and what it left there.
    wake: Vec<(f32, f32, bool)>,
    shades: Vec<Shade>,
    door: f32,
    pressed: bool,
    shake: f32,
    /// Fades in at each room and scene change.
    fade: f32,
    time: f32,
    room_time: f32,
    pending: f32,
    held: [bool; 3],
    /// The latest input, for showing the controls.
    last: Input,
    /// Buttons tried in the first room, one bit each: move, dash, pulse, sneak.
    /// Kept until the game closes, so nobody is taught twice.
    tried: u8,
    /// Seconds spent walking, and sneaking.
    practice: [f32; 2],
    /// The last one learned, and how long it still glows.
    learned: (usize, f32),
    rng: u32,
    /// Tests only: take no damage.
    immortal: bool,
    #[cfg(test)]
    tape: Vec<Input>,
}

fn length(x: f32, y: f32) -> f32 {
    sqrtf(x * x + y * y)
}

fn toward(a: (f32, f32), b: (f32, f32)) -> ((f32, f32), f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = length(dx, dy);
    if d < 0.001 { ((1.0, 0.0), 0.0) } else { ((dx / d, dy / d), d) }
}

fn ease(k: f32) -> f32 {
    1.0 - expf(-k * STEP)
}

fn pan(x: f32) -> f32 {
    x / WIDTH * 2.0 - 1.0
}

impl Default for Game {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Game {
    /// `save` is whatever was last written; damaged data starts fresh.
    pub fn new(save: Option<&[u8]>) -> Self {
        let mut g = Game {
            scene: Scene::Title,
            save: save.and_then(Save::from_bytes).unwrap_or_default(),
            save_dirty: false,
            quit: false,
            show_hands: false,
            cut: false,
            synth: Synth::new(),
            frame: Frame::default(),
            paused: false,
            p: Player {
                x: WIDTH / 2.0,
                y: HEIGHT / 2.0,
                vx: 0.0,
                vy: 0.0,
                dir: (1.0, 0.0),
                light: FULL,
                dash_left: -1.0,
                dash_wait: 0.0,
                pulse_wait: 0.0,
                safe: 0.0,
                stretch: 0.0,
                stretch_v: 0.0,
                tilt: 0.0,
                look: (0.0, 0.0),
                blink: 2.0,
                flash: 0.0,
                step: 0.0,
                still: 0.0,
                ember: 1.0,
                out: false,
                heat: 0.0,
                dread: 0.0,
                dazed: 0.0,
            },
            cap: FULL,
            spare: 0,
            taken: 0,
            spool: None,
            lost: 0.0,
            room: 0,
            place: 0,
            unlaced: false,
            sat: [false; 2],
            together: 0.0,
            reading: None,
            killer: None,
            din: 0.0,
            ear: 0.45,
            her: (0.0, 0.0),
            heard: (0.0, 0.0),
            hum: 0.0,
            beat: 0.0,
            thud: (0.0, 0.0),
            row: 0,
            home: 0,
            leaning: false,
            life: Life::default(),
            flags: 0,
            ticks: 0,
            solid: vec![false; COLS * ROWS],
            lit: vec![0.0; COLS * ROWS],
            grid: Grid::new(),
            waves: Vec::new(),
            sparks: Vec::with_capacity(MAX_SPARKS),
            trail: vec![(0.0, 0.0); TRAIL],
            motes: Vec::new(),
            echoes: Vec::new(),
            snips: Vec::new(),
            shears: Vec::new(),
            needles: Vec::new(),
            mimics: Vec::new(),
            moths: Vec::new(),
            knots: Vec::new(),
            tied: Vec::new(),
            song: 0.0,
            lying: 0.0,
            irons: Vec::new(),
            stalkers: Vec::new(),
            jaws: Vec::new(),
            hands: Vec::new(),
            twin: None,
            maw: None,
            scars: Vec::new(),
            husk: None,
            gap: vec![false; COLS * ROWS],
            fray: vec![0.0; COLS * ROWS],
            firm: (0.0, 0.0),
            blown: (0.0, 0.0),
            balk: 0.0,
            shots: Vec::new(),
            first: None,
            wake: Vec::new(),
            shades: Vec::new(),
            door: 0.0,
            pressed: false,
            shake: 0.0,
            fade: 1.0,
            time: 0.0,
            room_time: 0.0,
            pending: 0.0,
            held: [false; 3],
            last: Input::default(),
            tried: 0,
            practice: [0.0; 2],
            learned: (0, 0.0),
            rng: 0x9E37_79B9,
            immortal: false,
            #[cfg(test)]
            tape: Vec::new(),
        };
        g.to_title();
        g
    }

    pub fn position(&self) -> (f32, f32) {
        (self.p.x, self.p.y)
    }

    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    // ---- scenes ----

    fn clear_room(&mut self) {
        self.waves.clear();
        self.sparks.clear();
        self.motes.clear();
        self.echoes.clear();
        self.snips.clear();
        self.shears.clear();
        self.needles.clear();
        self.mimics.clear();
        self.moths.clear();
        self.knots.clear();
        self.song = -1.5;
        self.lying = 0.0;
        self.irons.clear();
        self.stalkers.clear();
        self.jaws.clear();
        self.hands.clear();
        self.twin = None;
        self.maw = None;
        self.scars.clear();
        self.husk = None;
        self.gap.fill(false);
        self.fray.fill(0.0);
        self.p.still = 0.0;
        self.p.ember = 1.0;
        self.p.out = false;
        self.p.heat = 0.0;
        self.p.dread = 0.0;
        self.p.dazed = 0.0;
        self.shots.clear();
        self.first = None;
        self.wake.clear();
        self.shades.clear();
        self.spool = None;
        self.unlaced = false;
        self.sat = [false; 2];
        self.together = 0.0;
        self.reading = None;
        self.killer = None;
        self.hum = 5.0;
        self.lit.fill(0.0);
        self.door = 0.0;
        self.pressed = false;
        self.room_time = 0.0;
        self.ticks = 0;
        self.fade = 1.0;
    }

    fn to_title(&mut self) {
        self.scene = Scene::Title;
        self.clear_room();
        self.solid.fill(false);
        // Start clear of whatever is waiting to be picked up.
        (self.p.x, self.p.y) = (WIDTH / 2.0, if self.save.run.is_some() { 610.0 } else { 560.0 });
        (self.p.vx, self.p.vy) = (0.0, 0.0);
        self.p.light = FULL;
        self.trail.fill((self.p.x, self.p.y));
    }

    /// Begin a life from the beginning. Other rooms are for development only;
    /// past the last one come the rooms that can be woven another way.
    pub fn start(&mut self, room: usize) {
        self.scene = Scene::Play;
        let place = room.min(rooms::LAYOUTS - 1);
        let mut woven = rooms::weave(self.save.lives);
        let room = if place < rooms::ALL.len() { place } else { rooms::OTHERS[place - rooms::ALL.len()].0 };
        if room > 0 {
            woven = if place == room { 0 } else { 1 << room };
        }
        self.life = Life { rooms: Vec::new(), woven };
        self.cap = FULL;
        self.spare = 0;
        self.taken = 0;
        self.din = 0.0;
        self.ear = 0.45;
        self.lost = 0.0;
        // A cutter starts with less, and takes the rest.
        self.p.light = if self.cut { 80.0 } else { FULL };
        self.p.safe = 0.0;
        self.synth.play(Sfx::Bell, 0.0);
        self.enter(room);
        self.keep(self.p.light);
    }

    /// Put this life down at the door of this room.
    fn keep(&mut self, light: f32) {
        let mut life = self.life.clone();
        life.rooms.truncate(self.room);
        // Rooms skipped in development still have to be counted.
        life.rooms.resize(self.room, Vec::new());
        let (room, spare) = (self.room as u8, self.spare as u8);
        self.save.run = Some(Run { cut: self.cut, room, spare, cap: self.cap, light, ear: self.ear, taken: self.taken, life });
        self.save_dirty = true;
    }

    /// Pick a life up where it was put down.
    fn resume(&mut self) {
        let Some(run) = self.save.run.clone() else { return };
        self.scene = Scene::Play;
        (self.cut, self.cap, self.spare) = (run.cut, run.cap, run.spare as u32);
        (self.taken, self.ear, self.din) = (run.taken, run.ear, 0.0);
        self.life = run.life;
        self.lost = 0.0;
        self.synth.play(Sfx::Bell, 0.0);
        self.enter(run.room as usize);
        self.p.light = run.light.clamp(1.0, self.cap);
        self.p.safe = 1.0;
    }

    /// She makes up her mind about you, one room at a time.
    fn listen(&mut self) {
        let def = rooms::lay(self.place);
        // What the room itself made you shout is not held against you.
        let asked = def.knots.len() + def.irons.len() + def.law.husk.is_some() as usize + 2 * def.law.clock as usize + if def.law.maw { MAW_HP as usize } else { 0 };
        // Noise a second, so that being slow is not the same as being loud:
        // plain running is hardly heard, a needless shout every five is.
        let rate = (self.din - asked as f32).max(0.0) / self.room_time.max(4.0);
        let was = ((rate - 0.06) / 0.4).clamp(0.0, 1.0);
        self.ear += (was - self.ear) * 0.3;
        self.din = 0.0;
    }

    fn loud(&self) -> bool {
        self.room >= REACHES && self.ear > LOUD
    }

    fn quiet(&self) -> bool {
        self.room >= REACHES && self.ear < QUIET
    }

    /// Get up in the same room, with a shorter thread.
    fn rise(&mut self) {
        self.scene = Scene::Play;
        // The attempt that failed is an echo now, not part of this life.
        self.life.rooms.pop();
        self.listen();
        self.enter(self.room);
        self.p.light = self.cap;
        self.p.safe = 1.0;
        self.keep(self.cap);
        self.synth.play(Sfx::Bell, 0.0);
    }

    fn enter(&mut self, room: usize) {
        self.clear_room();
        self.room = room;
        self.place = rooms::place(room, self.life.woven);
        let def = rooms::lay(self.place);
        for row in 0..ROWS {
            for col in 0..COLS {
                self.solid[row * COLS + col] = rooms::is_wall(def, col, row);
                self.gap[row * COLS + col] = def.gaps.iter().any(|&g| rooms::inside(g, col, row));
            }
        }
        (self.p.x, self.p.y) = at(def.spawn);
        (self.p.vx, self.p.vy) = (0.0, 0.0);
        self.firm = at(def.spawn);
        self.p.dash_left = -1.0;
        self.trail.fill((self.p.x, self.p.y));
        self.life.rooms.push(Vec::new());
        self.flags = 0;
        (self.her, self.heard) = (at(def.spawn), at(def.spawn));
        // What has been read stays open.
        self.unlaced = def.nook.as_ref().is_some_and(|n| self.save.scraps >> n.scrap & 1 == 1);
        self.spool = def.spool.filter(|_| self.taken >> room & 1 == 0).map(at);

        for &m in def.motes {
            let (x, y) = at(m);
            self.motes.push(Mote { x, y, light: 16.0 });
        }
        for &s in def.snips {
            let (x, y) = at(s);
            let angle = self.random() * 6.28;
            let home = (x, y);
            self.snips.push(Snip { x, y, home, goal: home, angle, alert: 0.0, wait: 1.0, chop: 0.0, stun: 0.0, lunge: -1.0, dead: false });
        }
        for &(a, b, period) in def.shears {
            let (a, b) = (at(a), at(b));
            self.shears.push(Shear { a, b, period, x: a.0, y: a.1 });
        }
        for &n in def.needles {
            let (x, y) = at(n);
            self.needles.push(Needle { x, y, angle: 1.57, aim: 0.0, rest: 0.0, dead: false });
        }
        for &m in def.mimics {
            let (x, y) = at(m);
            self.mimics.push(Mimic { x, y, home: (x, y), wake: 0.0, warn: 0.0, stun: 0.0, dead: false });
        }
        for &m in def.moths {
            let (x, y) = at(m);
            self.moths.push(Moth { x, y, home: (x, y), dead: false });
        }
        self.tied = def.knots.iter().map(|&k| at(k)).collect();
        if def.law.song {
            // A different song every time.
            for i in (1..self.tied.len()).rev() {
                let j = (self.random() * (i + 1) as f32) as usize;
                self.tied.swap(i, j.min(i));
            }
        }
        self.knots = self.tied.clone();
        if def.law.linked {
            // Tangled by at least three pulses, so it takes as many to undo.
            let spared = (self.random() * 4.99) as usize;
            self.knots.clear();
            for i in (0..self.tied.len()).filter(|&i| i != spared) {
                self.turn_over(i);
            }
        }
        self.irons.extend(def.irons.iter().map(|&k| at(k)));
        for &(a, b) in def.stalkers {
            self.stalkers.push(Stalker { a: at(a), b: at(b), k: 0.0, goal: 1.0, v: 0.0, alert: 0.0 });
        }
        for &j in def.jaws {
            let (x, y) = at(j);
            self.jaws.push(Jaw { x, y, bite: Bite::Open, taste: 0.0 });
        }
        for &(p, reach, want) in def.hands {
            let (x, y) = at(p);
            self.hands.push(Hand { x, y, reach: reach * TILE, angle: 1.57, speed: 0.0, want, rest: 0.0 });
        }
        if def.law.mirror.is_some() {
            self.twin = Some(Twin { x: WIDTH - self.p.x, y: self.p.y, stun: 0.0, seated: false });
        }
        if def.law.maw {
            let (x, y) = at((31, 11));
            self.maw = Some(Maw { x, y, dir: (-1.0, 0.0), from: (x, y), hp: MAW_HP, hunt: Hunt::Hover(2.0), chain: 0, flash: 0.0 });
        }
        // Only the last to come this way. A crowd is no company.
        for (life, l) in self.save.recent.iter().enumerate().rev() {
            // Whoever walked it when it was woven otherwise is not here.
            let same = rooms::place(room, l.woven) == self.place;
            if let Some(s) = l.rooms.get(room).and_then(|r| r.first()).filter(|_| same) {
                self.echoes.push(Echo { life, x: s.x as f32, y: s.y as f32, at: 0, dash: 0.0, gone: false });
                break;
            }
        }
        if def.exit.is_none() {
            // Reach the end on your very first life, and it is this one.
            let moves = self.save.first.as_ref().unwrap_or(&self.life).moves();
            let (x, y) = at((33, 11));
            self.first = Some(First::new(x, y, moves));
            self.echoes.clear();
        }
        if self.quiet() {
            // Nothing much is awake to meet you.
            if self.snips.pop().is_none() {
                self.moths.pop();
            }
        }
        if self.loud() && def.law.tide == 0.0 && def.law.mirror.is_none() {
            if let Some((x, y)) = self.ambush(def) {
                self.snips.push(Snip { x, y, home: (x, y), goal: (x, y), angle: 3.14, alert: 0.0, wait: 1.0, chop: 0.0, stun: 0.0, lunge: -1.0, dead: false });
            }
        }
    }

    /// Somewhere to wait: near the way out, never on top of it or of you.
    fn ambush(&self, def: &rooms::Room) -> Option<(f32, f32)> {
        let (exit, spawn) = (at(def.exit?), at(def.spawn));
        let mut best = None;
        let mut least = f32::MAX;
        for i in 0..COLS * ROWS {
            let (x, y) = at(((i % COLS) as u8, (i / COLS) as u8));
            let far = length(x - exit.0, y - exit.1);
            let r = HALF;
            let bare = [(-r, -r), (r, -r), (-r, r), (r, r)].iter().any(|d| self.hole(x + d.0, y + d.1));
            if far > 130.0 && far < least && length(x - spawn.0, y - spawn.1) > 400.0 && !bare && !self.box_blocked(x, y, r) {
                (best, least) = (Some((x, y)), far);
            }
        }
        best
    }

    fn die(&mut self, by: (f32, f32)) {
        self.scene = Scene::Dying(0.0);
        self.killer = Some(by);
        self.thud = (1.0, 0.8);
        self.life.record(self.p.x, self.p.y, self.flags);
        if self.spare > 0 {
            // The spool goes instead of you.
            self.spare -= 1;
        } else {
            self.cap -= QUARTER;
            self.lost = 1.8 + 1.5;
        }
        let life = if self.cap > 0.0 {
            // Only a fall: whoever fell stays behind in this room alone.
            let mut rooms = vec![Vec::new(); self.room];
            rooms.push(self.life.rooms.last().cloned().unwrap_or_default());
            self.keep(self.cap);
            Life { rooms, woven: self.life.woven }
        } else {
            self.save.run = None;
            let life = core::mem::take(&mut self.life);
            if self.save.first.is_none() {
                self.save.first = Some(life.clone());
            }
            self.save.lives += 1;
            life
        };
        if self.save.recent.len() >= life::MAX_RECENT {
            // Echo indices are not used again before the room is remade.
            self.save.recent.remove(0);
        }
        self.save.recent.push(life);
        self.save_dirty = true;
        self.synth.play(Sfx::Death, pan(self.p.x));
        self.shake = 16.0;
        for i in 0..90 {
            let (a, s) = (i as f32 * 2.4, 40.0 + self.random() * 520.0);
            let life = 0.6 + self.random() * 1.2;
            self.spark(self.p.x, self.p.y, a, s, life, draw::CORAL.mix(draw::GOLD, 0.5));
        }
    }

    fn end(&mut self, mend: bool) {
        self.scene = Scene::Ending { mend, t: 0.0 };
        self.save.seen |= 1 << (self.cut as u8 * 2 + !mend as u8);
        self.save.wins += 1;
        self.save.lives += 1;
        self.save.recent.clear();
        self.save.run = None;
        self.echoes.clear();
        if !mend {
            // The next First is whoever got this far.
            self.save.first = Some(core::mem::take(&mut self.life));
        }
        self.save_dirty = true;
        self.fade = 1.0;
        self.synth.play(Sfx::Seam, 0.0);
        self.synth.play(Sfx::Bell, 0.0);
    }

    // ---- effects ----

    fn spark(&mut self, x: f32, y: f32, angle: f32, speed: f32, life: f32, color: Color) {
        if self.sparks.len() < MAX_SPARKS {
            let (vx, vy) = (cosf(angle) * speed, sinf(angle) * speed);
            self.sparks.push(Spark { x, y, vx, vy, life, total: life, color });
        }
    }

    fn burst(&mut self, x: f32, y: f32, n: u32, speed: f32, color: Color) {
        for i in 0..n {
            let a = i as f32 * 2.4 + self.random();
            let s = speed * (0.25 + self.random() * 0.75);
            let life = 0.25 + self.random() * 0.5;
            let c = color.mix(draw::WHITE, self.random() * 0.6);
            self.spark(x, y, a, s, life, c);
        }
    }

    fn wave(&mut self, x: f32, y: f32, power: f32, voice: Voice) {
        if self.waves.len() >= 8 {
            self.waves.remove(0);
        }
        self.waves.push(Wave { x, y, age: 0.0, power, voice, spent: false });
    }

    /// Everything in the dark within `reach` turns to listen.
    fn noise(&mut self, x: f32, y: f32, reach: f32) {
        if self.scene == Scene::Play {
            // One shout is worth thirty steps.
            self.din += (reach / 760.0) * (reach / 760.0);
            self.heard = (x, y);
        }
        let reach = reach * if self.loud() { 1.15 } else if self.quiet() { 0.88 } else { 1.0 };
        let mut heard = false;
        for s in &mut self.snips {
            if length(s.x - x, s.y - y) < reach {
                heard |= s.alert <= 0.0;
                s.goal = (x, y);
                s.alert = 3.2;
            }
        }
        let mut aimed = false;
        for n in &mut self.needles {
            if n.aim <= 0.0 && n.rest <= 0.0 && length(n.x - x, n.y - y) < reach {
                n.angle = atan2f(y - n.y, x - n.x);
                n.aim = 0.62;
                aimed = true;
            }
        }
        for s in &mut self.stalkers {
            let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
            let k = (((x - s.a.0) * dx + (y - s.a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            // Blades feel it down the rail, further than ears would.
            if length(s.a.0 + dx * k - x, s.a.1 + dy * k - y) < reach + 170.0 {
                heard |= s.alert <= 0.0;
                (s.goal, s.alert) = (k, 2.6);
            }
        }
        for j in &mut self.jaws {
            if j.bite == Bite::Open && length(j.x - x, j.y - y) < reach.min(150.0) {
                j.bite = Bite::Wind(0.26);
                aimed = true;
            }
        }
        if heard {
            self.synth.play(Sfx::Alert, pan(x));
        }
        if aimed {
            self.synth.play(Sfx::Aim, pan(x));
        }
    }

    fn hurt(&mut self, amount: f32, from: (f32, f32)) {
        if self.p.safe > 0.0 || self.p.dash_left > 0.0 || self.immortal || self.scene != Scene::Play {
            return;
        }
        self.p.light -= amount;
        self.p.safe = 1.0;
        self.p.stretch_v -= 12.0;
        self.shake = self.shake.max(12.0);
        self.thud = (0.8, 0.6);
        let (away, _) = toward(from, (self.p.x, self.p.y));
        (self.p.vx, self.p.vy) = (away.0 * 620.0, away.1 * 620.0);
        self.burst(self.p.x, self.p.y, 26, 480.0, draw::CORAL);
        self.synth.play(Sfx::Hurt, pan(self.p.x));
        if self.p.light <= 0.0 {
            self.p.light = 0.0;
            self.die(from);
        }
    }

    // ---- space ----

    fn door_shut(&self) -> bool {
        self.door <= 0.0 && self.scene != Scene::Title
    }

    fn blocked(&self, x: f32, y: f32) -> bool {
        let (col, row) = ((x / TILE) as i32, libm::floorf((y - TOP) / TILE) as i32);
        if col < 0 || row < 0 || col >= COLS as i32 || row >= ROWS as i32 {
            return true;
        }
        let (col, row) = (col as usize, row as usize);
        self.solid[row * COLS + col]
            || (self.scene != Scene::Title && !self.unlaced && rooms::lay(self.place).nook.as_ref().is_some_and(|n| n.lace(col, row)))
            || (self.door_shut() && self.room_door().is_some_and(|d| rooms::inside(d, col, row)))
    }

    fn room_door(&self) -> Option<(u8, u8, u8, u8)> {
        if self.scene == Scene::Title { None } else { rooms::lay(self.place).door }
    }

    fn box_blocked(&self, x: f32, y: f32, h: f32) -> bool {
        self.blocked(x - h, y - h) || self.blocked(x + h, y - h) || self.blocked(x - h, y + h) || self.blocked(x + h, y + h)
    }

    /// Slide a box through the room. Returns the new spot and which axes hit.
    fn slide(&self, x: f32, y: f32, dx: f32, dy: f32, half: f32) -> (f32, f32, bool, bool) {
        let n = (dx.abs().max(dy.abs()) as i32 + 1).min(24);
        let (sx, sy) = (dx / n as f32, dy / n as f32);
        let (mut x, mut y, mut hx, mut hy) = (x, y, false, false);
        for _ in 0..n {
            if !hx {
                if self.box_blocked(x + sx, y, half) { hx = true } else { x += sx }
            }
            if !hy {
                if self.box_blocked(x, y + sy, half) { hy = true } else { y += sy }
            }
        }
        (x, y, hx, hy)
    }

    fn law(&self) -> Law {
        if self.scene == Scene::Title { PLAIN } else { rooms::lay(self.place).law }
    }

    /// Is there nothing here to stand on?
    fn hole(&self, x: f32, y: f32) -> bool {
        let (col, row) = ((x / TILE) as i32, libm::floorf((y - TOP) / TILE) as i32);
        if col < 0 || row < 0 || col >= COLS as i32 || row >= ROWS as i32 {
            return false;
        }
        let i = row as usize * COLS + col as usize;
        self.gap[i] || self.fray[i] > FRAY
    }

    /// Where the loom is pulling right now.
    fn wind(&self) -> (f32, f32) {
        let force = self.law().drift;
        if force == 0.0 {
            return (0.0, 0.0);
        }
        let t = self.room_time / 3.0;
        let (turn, part) = (libm::floorf(t), t - libm::floorf(t));
        let swell = (sinf(part * core::f32::consts::PI) * 1.7).min(1.0) * force;
        let a = turn * 2.2;
        (cosf(a) * swell, sinf(a) * swell)
    }

    /// Where the dark has got to.
    fn tide(&self) -> f32 {
        let speed = self.law().tide;
        if speed == 0.0 { -1000.0 } else { self.room_time * speed - 260.0 }
    }

    fn laced(&self) -> bool {
        !self.knots.is_empty() || !self.irons.is_empty() || self.maw.is_some()
    }

    fn sight(&self) -> f32 {
        if self.p.out {
            // Each spark shows the room for an instant.
            return 26.0 + 210.0 * self.p.flash;
        }
        let blind = if self.law().blind { 0.4 } else { 1.0 };
        (95.0 + self.p.light * 1.15) * (0.2 + 0.8 * self.p.ember) * blind
    }

    /// How visible a point is, 0 to 1: near the player, or recently touched.
    fn seen(&self, x: f32, y: f32) -> f32 {
        let r = self.sight();
        let near = (1.35 * (1.0 - length(x - self.p.x, y - self.p.y) / r)).clamp(0.0, 1.0);
        let (col, row) = ((x / TILE).clamp(0.0, 39.0) as usize, ((y - TOP) / TILE).clamp(0.0, 21.0) as usize);
        // The First gives off its own cold light.
        let cold = self.first.as_ref().map_or(0.0, |f| 0.7 * (1.0 - length(x - f.x, y - f.y) / 200.0));
        let shown = match (self.scene, self.killer) {
            (Scene::Dying(_), Some(k)) => 1.6 * (1.0 - length(x - k.0, y - k.1) / 170.0),
            _ => 0.0,
        };
        near.max(self.lit[row * COLS + col]).max(cold).max(shown).min(1.0)
    }

    // ---- time ----

    pub fn update(&mut self, dt: f32, input: &Input) {
        #[cfg(test)]
        self.tape.push(*input);
        let now = [input.dash != 0, input.pulse != 0, input.pause != 0];
        let hit = [now[0] && !self.held[0], now[1] && !self.held[1], now[2] && !self.held[2]];
        self.held = now;
        self.last = *input;

        if hit[2] {
            self.paused = !self.paused;
        } else if self.paused {
            self.tune(input);
            if hit[0] {
                self.paused = false;
            } else if hit[1] {
                self.paused = false;
                if self.scene == Scene::Title {
                    self.quit = true;
                } else {
                    if self.scene == Scene::Play {
                        self.keep(self.p.light.max(1.0));
                    }
                    self.to_title();
                }
            }
        } else {
            self.act(hit[0], hit[1], input);
        }
        self.synth.level = if self.paused { 0.35 } else { 1.0 } * (1.0 - self.save.hush.min(10) as f32 / 10.0);
        if self.paused {
            return;
        }

        let clean = |v: f32| if v.is_finite() { v } else { 0.0 };
        let (mut mx, mut my) = (clean(input.move_x), clean(input.move_y));
        let len = length(mx, my);
        if len < 0.16 {
            (mx, my) = (0.0, 0.0);
        } else {
            let want = ((len - 0.16) / 0.8).min(1.0);
            self.p.dir = (mx / len, my / len);
            (mx, my) = (mx / len * want, my / len * want);
        }

        // Fixed steps: same behaviour at any frame rate. Long hitches are dropped.
        self.pending += clean(dt).clamp(0.0, 0.1);
        while self.pending >= STEP {
            self.pending -= STEP;
            self.step(mx, my, input.sneak != 0);
        }
    }

    /// The settings, while held: up and down to choose, left and right to change.
    fn tune(&mut self, input: &Input) {
        let (x, y) = (input.move_x, input.move_y);
        let leaning = x.abs().max(y.abs()) > 0.5;
        if leaning && !self.leaning {
            if y.abs() > x.abs() {
                self.row = (self.row + if y > 0.0 { 1 } else { 3 }) % 4;
            } else {
                // Saved as what is taken away, so right means less of that.
                let turn = |v: u8, most: u8| if x > 0.0 { v.saturating_sub(1) } else { (v + 1).min(most) };
                match self.row {
                    0 => self.save.hush = turn(self.save.hush, 10),
                    1 => self.save.calm = turn(self.save.calm, 4),
                    2 => {
                        self.save.numb = !self.save.numb;
                        self.thud = (0.7, 0.5);
                    }
                    _ => {
                        let all = tongue::NAMES.len();
                        self.save.tongue = ((self.tongue() + if x > 0.0 { 1 } else { all - 1 }) % all) as u8 + 1;
                    }
                }
                self.save_dirty = true;
            }
            self.synth.play(Sfx::Plate, 0.0);
        }
        self.leaning = leaning;
        self.thud = (self.thud.0 * 0.85, self.thud.1 * 0.85);
    }

    /// The system's language, as a code such as `es-419`. A choice made in the
    /// settings wins over it.
    pub fn speak(&mut self, code: &[u8]) {
        self.home = tongue::from_code(code);
    }

    /// The language on screen, as an index into `tongue::NAMES`.
    pub fn tongue(&self) -> usize {
        (self.save.tongue as usize).checked_sub(1).unwrap_or(self.home)
    }

    fn say(&self, line: &'static str) -> &'static str {
        tongue::say(self.tongue(), line)
    }

    /// How hard the controller should shake now, 0 to 1: the slow motor and the
    /// fast one.
    pub fn rumble(&self) -> (f32, f32) {
        if self.save.numb { (0.0, 0.0) } else { (self.thud.0.clamp(0.0, 1.0), self.thud.1.clamp(0.0, 1.0)) }
    }

    fn act(&mut self, dash: bool, pulse: bool, input: &Input) {
        match self.scene {
            Scene::Ending { t, .. } if dash && t > 8.0 => return self.to_title(),
            Scene::Title | Scene::Play | Scene::Choice => {}
            _ => return,
        }
        let (x, y) = (self.p.x, self.p.y);
        if dash && self.p.dash_wait <= 0.0 {
            let l = length(input.move_x, input.move_y);
            if l.is_finite() && l > 0.16 {
                self.p.dir = (input.move_x / l, input.move_y / l);
            }
            self.p.dash_left = DASH_TIME;
            self.p.dash_wait = DASH_WAIT;
            // Rushing about in the dark lights nothing.
            self.p.flash = if self.p.out { 0.0 } else { 1.0 };
            self.p.still = 0.0;
            self.flags |= DASHED;
            self.shake = self.shake.max(3.0);
            self.thud.1 = self.thud.1.max(0.25);
            self.synth.play(Sfx::Dash, pan(x));
            self.noise(x, y, 300.0);
            self.turn_hands();
            let back = atan2f(-self.p.dir.1, -self.p.dir.0);
            for _ in 0..20 {
                let (a, s) = (back + (self.random() - 0.5) * 1.1, 160.0 + self.random() * 520.0);
                let life = 0.2 + self.random() * 0.35;
                self.spark(x, y, a, s, life, draw::CORAL.mix(draw::GOLD, 0.7));
            }
        }
        if pulse && self.p.out {
            self.strike();
        } else if pulse && self.p.pulse_wait <= 0.0 {
            // Always possible, never free: it will burn you down to a spark.
            if self.scene == Scene::Play && !self.immortal {
                self.p.light = (self.p.light - PULSE_COST).max(self.p.light.min(1.0));
            }
            self.p.still = 0.0;
            self.p.ember = 1.0;
            self.p.pulse_wait = PULSE_WAIT;
            self.p.flash = 1.0;
            self.p.stretch_v -= 8.0;
            self.flags |= PULSED;
            self.shake = self.shake.max(5.0);
            self.thud = (self.thud.0.max(0.45), self.thud.1.max(0.2));
            self.wave(x, y, 1.15, Voice::Own);
            self.burst(x, y, 26, 420.0, draw::GOLD);
            self.synth.play(Sfx::Pulse, pan(x));
            self.noise(x, y, 760.0);
            self.turn_hands();
            self.snap(x, y);
        }
    }

    /// Strike a spark in the dark. It takes several, evenly, and it is loud.
    fn strike(&mut self) {
        let (x, y) = (self.p.x, self.p.y);
        // Too soon after the last: the stone skids.
        let clean = self.p.pulse_wait <= 0.0;
        self.p.pulse_wait = 0.34;
        self.synth.play(Sfx::Strike, pan(x));
        if !clean {
            self.p.heat = (self.p.heat - 0.12).max(0.0);
            return;
        }
        self.p.flash = 1.0;
        self.p.heat += 0.21 + self.random() * 0.08;
        self.p.dread = (self.p.dread - 0.5).max(0.0);
        self.burst(x, y, 9, 260.0, draw::GOLD);
        self.noise(x, y, 240.0);
        if self.p.heat >= 1.0 {
            self.p.out = false;
            self.p.heat = 0.0;
            self.p.dread = 0.0;
            self.p.still = 0.0;
            // It catches low, and has to be walked back to full.
            self.p.ember = 0.3;
            self.burst(x, y, 30, 300.0, draw::GOLD);
            self.synth.play(Sfx::Catch, pan(x));
        }
    }

    /// Tie what is loose and loosen what is tied: this knot, and those next to it.
    fn turn_over(&mut self, i: usize) {
        for k in self.tied[i.saturating_sub(1)..(i + 2).min(self.tied.len())].iter() {
            match self.knots.iter().position(|q| q == k) {
                Some(at) => {
                    self.knots.remove(at);
                }
                None => self.knots.push(*k),
            }
        }
    }

    /// Is one of the clock's hands over this spot?
    fn struck_by_clock(&self, k: (f32, f32)) -> bool {
        self.hands.iter().any(|b| {
            let ((dx, dy), d) = toward((b.x, b.y), k);
            // The angle between the two, by how far they agree.
            d < b.reach && dx * cosf(b.angle) + dy * sinf(b.angle) > 0.92
        })
    }

    /// What a pulse does up close: stuns, shatters and unties.
    fn snap(&mut self, x: f32, y: f32) {
        let near = |ax: f32, ay: f32, r: f32| length(ax - x, ay - y) < r;
        let mut kills = Vec::new();
        for s in self.snips.iter_mut().filter(|s| near(s.x, s.y, PULSE_REACH)) {
            s.stun = 2.4;
            s.lunge = -1.0;
            // In a cutter's hands the same shout is a blade.
            if self.cut && near(s.x, s.y, 105.0) {
                s.dead = true;
                kills.push((s.x, s.y));
            }
        }
        for n in self.needles.iter_mut().filter(|n| near(n.x, n.y, PULSE_REACH)) {
            (n.aim, n.rest) = (0.0, 2.6);
        }
        for m in self.mimics.iter_mut().filter(|m| near(m.x, m.y, PULSE_REACH)) {
            (m.wake, m.warn, m.stun) = (3.0, 0.0, 2.0);
        }
        for m in self.moths.iter_mut().filter(|m| near(m.x, m.y, PULSE_REACH * 1.2)) {
            m.dead = true;
            kills.push((m.x, m.y));
        }
        self.shots.retain(|s| !near(s.x, s.y, PULSE_REACH));
        self.snips.retain(|s| !s.dead);
        self.moths.retain(|m| !m.dead);
        for (x, y) in kills {
            self.fell(x, y);
        }
        if let Some(t) = self.twin.as_mut().filter(|t| near(t.x, t.y, PULSE_REACH)) {
            t.stun = 1.2;
        }
        if self.law().husk.is_some() && self.scene == Scene::Play {
            self.husk = Some((x, y, HUSK));
        }
        if let Some(m) = &mut self.maw {
            if near(m.x, m.y, 145.0) && matches!(m.hunt, Hunt::Stuck(_)) {
                m.hp -= 1;
                m.flash = 1.0;
                m.chain = if m.hp <= 2 { 1 } else { 0 };
                m.hunt = Hunt::Hover(0.7);
                let (mx, my) = (m.x, m.y);
                self.shake = 14.0;
                self.motes.push(Mote { x: mx, y: my, light: 14.0 });
                self.burst(mx, my, 60, 700.0, draw::BLADE);
                self.synth.play(Sfx::Kill, pan(mx));
                self.synth.play(Sfx::Clash, pan(mx));
                if self.maw.as_ref().is_some_and(|m| m.hp == 0) {
                    self.maw = None;
                    self.scars.clear();
                    self.motes.push(Mote { x: mx, y: my, light: 40.0 });
                    // They were wound with what they cut off you.
                    self.spool = (self.taken >> self.room & 1 == 0).then_some((mx, my));
                    self.burst(mx, my, 120, 900.0, draw::WHITE);
                    self.wave(mx, my, 1.6, Voice::Own);
                    self.shake = 24.0;
                    self.synth.play(Sfx::Seam, 0.0);
                    self.synth.play(Sfx::Bell, 0.0);
                }
            }
        }
        if self.law().order && self.knots.iter().skip(1).any(|k| near(k.0, k.1, 135.0)) && !near(self.knots[0].0, self.knots[0].1, 135.0) {
            // Out of turn. Every knot pulls tight again.
            self.knots = self.tied.clone();
            self.song = -1.0;
            self.synth.play(Sfx::Refuse, 0.0);
            self.shake = self.shake.max(9.0);
            for (kx, ky) in self.knots.clone() {
                self.wave(kx, ky, 0.35, Voice::Echo);
            }
            return;
        }
        if self.law().linked {
            let nearest = (0..self.tied.len()).filter(|&i| near(self.tied[i].0, self.tied[i].1, 135.0));
            let nearest = nearest.min_by(|&a, &b| {
                let d = |i: usize| length(self.tied[i].0 - x, self.tied[i].1 - y);
                d(a).total_cmp(&d(b))
            });
            if let Some(i) = nearest {
                self.turn_over(i);
                for (j, (kx, ky)) in self.tied.clone().into_iter().enumerate().filter(|(j, _)| j.abs_diff(i) < 2) {
                    let tied = self.knots.contains(&(kx, ky));
                    self.burst(kx, ky, 20, 300.0, if tied { draw::CORAL } else { draw::GOLD });
                    self.wave(kx, ky, 0.4, Voice::Echo);
                    self.synth.play(if tied { Sfx::Refuse } else { Sfx::Plate }, pan(kx) + j as f32 * 0.01);
                }
                if !self.laced() {
                    self.synth.play(Sfx::Seam, 0.0);
                    self.shake = self.shake.max(9.0);
                }
            }
            return;
        }
        let clock = self.law().clock;
        let loose: Vec<_> = self.knots.iter().copied().filter(|&k| near(k.0, k.1, 135.0) && (!clock || self.struck_by_clock(k))).collect();
        if clock && loose.is_empty() && self.knots.iter().any(|k| near(k.0, k.1, 135.0)) {
            // Not yet. The clock answers from its pin.
            self.synth.play(Sfx::Refuse, pan(x));
            for (hx, hy) in self.hands.iter().map(|b| (b.x, b.y)).collect::<Vec<_>>() {
                self.wave(hx, hy, 0.4, Voice::Echo);
            }
        }
        self.knots.retain(|k| !loose.contains(k));
        for (kx, ky) in &loose {
            self.burst(*kx, *ky, 34, 420.0, draw::GOLD);
            self.synth.play(Sfx::Plate, pan(*kx));
        }
        if !loose.is_empty() && !self.laced() {
            self.synth.play(Sfx::Seam, 0.0);
            self.shake = self.shake.max(9.0);
        }
        if let Some(f) = &mut self.first {
            // Shout into its face as it winds up and it loses the thread.
            if near(f.x, f.y, PULSE_REACH) && matches!(f.mood, Mood::Wind(..)) {
                f.mood = Mood::Spent(1.0);
                f.chain = 0;
                f.flash = 0.2;
                self.synth.play(Sfx::Clash, pan(x));
            }
        }
    }

    fn turn_hands(&mut self) {
        for h in self.hands.iter_mut().filter(|h| h.rest <= 0.0) {
            h.want = -h.want;
            h.rest = 0.6;
        }
    }

    /// Something in the dark has come apart.
    fn fell(&mut self, x: f32, y: f32) {
        self.burst(x, y, 30, 460.0, draw::BLADE);
        self.wave(x, y, 0.35, Voice::Own);
        self.motes.push(Mote { x, y, light: if self.cut { 16.0 } else { 7.0 } });
        self.synth.play(Sfx::Kill, pan(x));
        self.shake = self.shake.max(5.0);
    }

    fn step(&mut self, mx: f32, my: f32, sneak: bool) {
        let h = STEP;
        if let Scene::Dying(t) = &mut self.scene {
            if *t < HALT {
                // Everything stops, except what it did to you.
                *t += h;
                return;
            }
        }
        self.time += h;
        self.room_time += h;
        self.lost -= h;
        self.fade = (self.fade - h * 1.4).max(0.0);
        self.shake *= expf(-7.5 * h);

        match &mut self.scene {
            Scene::Dying(t) => {
                *t += h;
                if self.cap > 0.0 && *t > 1.5 + HALT {
                    self.rise();
                } else if *t > 2.6 + HALT {
                    self.start(0);
                }
            }
            Scene::Ending { t, .. } => *t += h,
            _ => self.step_player(mx, my, sneak),
        }
        if self.scene == Scene::Title && !self.paused {
            if self.save.run.is_some() && length(self.p.x - ON_AT.0, self.p.y - ON_AT.1) < 34.0 {
                return self.resume();
            }
            for (cut, spot) in [(false, MEND_AT), (true, CUT_AT)] {
                if length(self.p.x - spot.0, self.p.y - spot.1) < 34.0 {
                    self.cut = cut;
                    return self.start(0);
                }
            }
        }
        if self.scene == Scene::Play {
            if self.room == 0 {
                self.step_lesson(length(mx, my) > 0.0, sneak);
            }
            self.step_flame(length(mx, my) > 0.0);
            self.step_echoes();
            self.step_foes();
        }
        if self.scene == Scene::Play {
            self.step_law();
        }
        if self.scene == Scene::Play {
            self.step_blades();
        }
        if self.scene == Scene::Play {
            self.step_maw();
        }
        if self.scene == Scene::Play {
            self.step_first();
        }
        if self.scene == Scene::Play {
            self.step_room();
        }
        if self.scene == Scene::Play {
            self.step_song();
            self.step_her();
            self.step_nook();
        }
        self.step_effects();
    }

    fn step_player(&mut self, mx: f32, my: f32, sneak: bool) {
        let h = STEP;
        self.p.dazed -= h;
        let (mx, my) = if self.p.dazed > 0.0 { (0.0, 0.0) } else { (mx, my) };
        let p = &mut self.p;
        p.dash_wait -= h;
        p.pulse_wait -= h;
        p.safe -= h;
        let push = length(mx, my);
        let quiet = sneak || push < 0.55;
        // Keeps counting below zero: a dash still cuts for a moment after it ends.
        let dashing = p.dash_left > 0.0;
        p.dash_left -= h;
        if dashing {
            (p.vx, p.vy) = (p.dir.0 * DASH, p.dir.1 * DASH);
            if p.dash_left <= 0.0 {
                (p.vx, p.vy) = (p.vx * 0.35, p.vy * 0.35);
            }
        } else {
            let top = if sneak { SNEAK } else { RUN };
            let k = ease(13.0);
            p.vx += (mx * top - p.vx) * k;
            p.vy += (my * top - p.vy) * k;
        }
        let (x, y, vx, vy) = (p.x, p.y, p.vx, p.vy);
        let wind = self.wind();
        self.blown = (self.blown.0 + wind.0 * h, self.blown.1 + wind.1 * h);
        let (nx, ny, hx, hy) = self.slide(x, y, (vx + wind.0) * h, (vy + wind.1) * h, HALF);
        if let Some(t) = self.twin.take() {
            let mut t = t;
            t.stun -= h;
            if t.stun <= 0.0 && !t.seated {
                (t.x, t.y, _, _) = self.slide(t.x, t.y, -vx * h, vy * h, HALF);
            }
            self.twin = Some(t);
        }
        let p = &mut self.p;
        (p.x, p.y) = (nx, ny);
        let impact = if hx { vx.abs() } else { 0.0 }.max(if hy { vy.abs() } else { 0.0 });
        if hx {
            p.vx *= -0.3;
        }
        if hy {
            p.vy *= -0.3;
        }
        if impact > 600.0 {
            // Hitting a wall at a dash rings through the cloth.
            p.dash_left = -1.0;
            p.stretch_v -= 11.0;
            self.shake = self.shake.max(6.0);
            self.wave(nx, ny, 0.45, Voice::Own);
            self.noise(nx, ny, 340.0);
        }

        let p = &mut self.p;
        let speed = length(p.vx, p.vy);
        let want = (speed / DASH).min(1.0) * 0.6;
        p.stretch_v += ((want - p.stretch) * 420.0 - p.stretch_v * 17.0) * h;
        p.stretch = (p.stretch + p.stretch_v * h).clamp(-0.42, 0.8);
        p.tilt += (p.vx * 0.0006 - p.tilt) * ease(12.0);
        p.look.0 += (mx - p.look.0) * ease(14.0);
        p.look.1 += (my - p.look.1) * ease(14.0);
        p.flash *= expf(-7.0 * h);
        p.blink -= h;
        let blinked = p.blink < -0.12;

        // Footsteps. Slow is silent.
        p.step -= h;
        if speed > 150.0 && !quiet && p.step <= 0.0 && p.dash_left <= 0.0 {
            p.step = 0.27;
            self.synth.play(Sfx::Step, pan(nx));
            self.noise(nx, ny, 135.0);
        }
        if blinked {
            self.p.blink = 1.2 + self.random() * 2.8;
        }
        if speed > 200.0 && self.random() < 0.12 {
            let a = atan2f(-self.p.vy, -self.p.vx) + (self.random() - 0.5);
            let (s, l) = (30.0 + self.random() * 110.0, 0.25 + self.random() * 0.35);
            self.spark(nx, ny, a, s, l, draw::CORAL.mix(draw::GOLD, 0.4));
        }
        self.trail.rotate_right(1);
        self.trail[0] = (nx, ny);
    }

    /// The first room is empty so that you can find your hands.
    fn step_lesson(&mut self, moving: bool, sneak: bool) {
        self.learned.1 -= STEP;
        if self.tried & 16 == 0 && self.p.x > 24.0 * TILE && self.p.y > 9.0 * TILE + TOP {
            self.tried |= 16;
        }
        if moving {
            self.practice[sneak as usize] += STEP;
        }
        let did = [self.practice[0] > 0.5, self.flags & DASHED != 0, self.flags & PULSED != 0, self.practice[1] > 0.5];
        for (i, _) in did.iter().enumerate().filter(|(_, d)| **d) {
            // Only what is being asked for glows; the rest just counts.
            if self.tried & 1 << i == 0 {
                if self.lesson() == Some(i) {
                    self.learned = (i, 0.6);
                }
                self.tried |= 1 << i;
            }
        }
    }

    /// Standing before the first hole, not yet knowing what to do about it.
    fn brink(&self) -> bool {
        self.room == 0 && self.tried & 16 == 0 && self.p.x > 23.5 * TILE && self.p.x < 31.5 * TILE && (3.0 * TILE..9.0 * TILE).contains(&(self.p.y - TOP))
    }

    /// Which button to show now, if any are still untried.
    fn lesson(&self) -> Option<usize> {
        (0..4).find(|i| self.tried & 1 << i == 0)
    }

    /// Stand still too long and you go out.
    fn step_flame(&mut self, moving: bool) {
        let h = STEP;
        if self.p.out {
            return self.step_dark();
        }
        let p = &mut self.p;
        if moving || p.dash_left > 0.0 {
            p.still = 0.0;
            p.ember = (p.ember + 0.35 * h).min(1.0);
            return;
        }
        p.still += h;
        if p.still > STILL {
            p.ember -= h / if self.cut { 2.2 } else { 3.2 };
            if !self.immortal && p.light > 12.0 {
                p.light -= 3.0 * h;
            }
            if p.ember <= 0.0 {
                p.ember = 0.0;
                p.out = true;
                self.synth.play(Sfx::Refuse, pan(p.x));
            }
        }
    }

    /// The torch is out and you are not alone.
    fn step_dark(&mut self) {
        let before = self.p.dread;
        self.p.dread += STEP;
        self.p.heat = (self.p.heat - 0.13 * STEP).max(0.0);
        let now = self.p.dread;
        // Breathing, nearer and quicker, never from the same side.
        let every = (3.0 - now * 0.13).max(1.1);
        if (now / every) as i32 != (before / every) as i32 && now > 1.0 {
            let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
            self.synth.play(Sfx::Breath, side);
        }
        if now > REACHED {
            self.p.dread = REACHED * 0.6;
            let a = self.random() * 6.28;
            self.hurt(20.0, (self.p.x + cosf(a) * 30.0, self.p.y + sinf(a) * 30.0));
        }
    }

    /// The dead can help you, and nothing hears them.
    fn step_echoes(&mut self) {
        let frac = (self.ticks % 4) as f32 / 4.0;
        let tick = (self.ticks / 4) as usize;
        for i in 0..self.echoes.len() {
            if self.echoes[i].gone {
                continue;
            }
            let life = &self.save.recent[self.echoes[i].life];
            let path = &life.rooms[self.room];
            let died_here = life.rooms.len() == self.room + 1;
            let here = path.get(tick).copied();
            let next = path.get(tick + 1).copied().or(here);
            let e = &mut self.echoes[i];
            e.dash -= STEP;
            let (Some(a), Some(b)) = (here, next) else {
                // Whoever lay down on a mark keeps it until the laces give.
                let nook = rooms::lay(self.place).nook.as_ref().filter(|_| !self.unlaced);
                if died_here && nook.is_some_and(|n| n.seats.iter().any(|&s| length(at(s).0 - e.x, at(s).1 - e.y) < 40.0)) {
                    continue;
                }
                e.gone = true;
                let (x, y) = (e.x, e.y);
                if died_here {
                    // What you lost is still lying where you lost it.
                    self.motes.push(Mote { x, y, light: 22.0 });
                    self.wave(x, y, 0.8, Voice::Echo);
                    self.synth.play(Sfx::Bell, pan(x));
                }
                self.burst(x, y, 24, 260.0, draw::ECHO);
                continue;
            };
            e.x = a.x as f32 + (b.x - a.x) as f32 * frac;
            e.y = a.y as f32 + (b.y - a.y) as f32 * frac;
            let (x, y) = (e.x, e.y);
            // A cutter's dead hold a grudge.
            if self.cut && self.room_time > 1.6 && length(x - self.p.x, y - self.p.y) < 27.0 {
                self.hurt(16.0, (x, y));
                if self.scene != Scene::Play {
                    return;
                }
            }
            let e = &mut self.echoes[i];
            if e.at != tick || tick == 0 && self.ticks == 0 {
                e.at = tick;
                if a.flags & DASHED != 0 {
                    e.dash = DASH_TIME + 0.05;
                }
                if a.flags & PULSED != 0 {
                    self.wave(x, y, 1.0, Voice::Echo);
                    self.synth.play(Sfx::Pulse, pan(x));
                }
            }
        }
    }

    fn step_foes(&mut self) {
        let h = STEP;
        let me = (self.p.x, self.p.y);
        let dashing = self.p.dash_left > -0.04;
        // Anyone mid-dash cuts through: you, or who you used to be.
        let mut blades: Vec<(f32, f32)> =
            self.echoes.iter().filter(|e| e.dash > 0.0 && !e.gone).map(|e| (e.x, e.y)).collect();
        if dashing {
            blades.push(me);
        }
        let struck = |x: f32, y: f32| blades.iter().any(|b| length(b.0 - x, b.1 - y) < 38.0);

        let mut kills: Vec<(f32, f32)> = Vec::new();
        let mut hit: Option<(f32, (f32, f32))> = None;

        let mut snips = core::mem::take(&mut self.snips);
        let loud = length(self.p.vx, self.p.vy) > 150.0;
        for s in &mut snips {
            s.stun -= h;
            s.lunge -= h;
            if s.stun > 0.0 {
                if struck(s.x, s.y) {
                    s.dead = true;
                    kills.push((s.x, s.y));
                }
                continue;
            }
            let (at_me, gap) = toward((s.x, s.y), me);
            if s.alert > 0.0 && loud && gap < 135.0 && s.lunge < -0.7 {
                s.lunge = 0.46;
                s.angle = atan2f(at_me.1, at_me.0);
                self.synth.play(Sfx::Alert, pan(s.x));
            }
            s.alert -= h;
            let hunting = s.alert > 0.0;
            let (dir, d) = toward((s.x, s.y), s.goal);
            if s.lunge > 0.0 {
                if s.lunge < 0.22 {
                    let v = 600.0 * h;
                    (s.x, s.y, _, _) = self.slide(s.x, s.y, cosf(s.angle) * v, sinf(s.angle) * v, 13.0);
                }
            } else if d < 14.0 {
                if hunting {
                    // Nothing here. Listen a moment, then lose interest.
                    s.alert = s.alert.min(0.9);
                }
                s.wait -= h;
                if s.wait <= 0.0 && !hunting {
                    s.wait = 0.6 + self.random() * 1.6;
                    let a = self.random() * 6.28;
                    let r = self.random() * 80.0;
                    s.goal = (s.home.0 + cosf(a) * r, s.home.1 + sinf(a) * r);
                }
            } else {
                let v = if hunting { 250.0 } else { 48.0 };
                let (x, y, hx, hy) = self.slide(s.x, s.y, dir.0 * v * h, dir.1 * v * h, 13.0);
                if (hx || hy) && !hunting {
                    s.goal = (x, y);
                }
                (s.x, s.y) = (x, y);
                let want = atan2f(dir.1, dir.0);
                let turn = sinf(want - s.angle);
                s.angle += if cosf(want - s.angle) < -0.99 { 0.1 } else { turn * ease(9.0) };
            }
            s.chop += h * if hunting { 15.0 } else { 2.2 };
            if struck(s.x, s.y) {
                s.dead = true;
                kills.push((s.x, s.y));
            } else if length(s.x - me.0, s.y - me.1) < 29.0 {
                hit = Some((26.0, (s.x, s.y)));
                s.goal = me;
                s.alert = 1.2;
            }
        }
        snips.retain(|s| !s.dead);
        self.snips = snips;

        let mut mimics = core::mem::take(&mut self.mimics);
        for m in &mut mimics {
            let (dir, d) = toward((m.x, m.y), me);
            m.stun -= h;
            if struck(m.x, m.y) {
                m.dead = true;
                kills.push((m.x, m.y));
            } else if m.stun > 0.0 {
                continue;
            } else if m.warn > 0.0 {
                m.warn -= h;
                if m.warn <= 0.0 {
                    m.wake = 2.6;
                }
            } else if m.wake > 0.0 {
                m.wake -= h;
                (m.x, m.y, _, _) = self.slide(m.x, m.y, dir.0 * 325.0 * h, dir.1 * 325.0 * h, HALF - 1.0);
                if d < 28.0 {
                    hit = Some((26.0, (m.x, m.y)));
                    m.wake = m.wake.min(0.3);
                }
                if m.wake <= 0.0 {
                    m.home = (m.x, m.y);
                }
            } else if d < 125.0 && !self.p.out {
                m.warn = 0.4;
                self.synth.play(Sfx::Clash, pan(m.x));
            }
        }
        mimics.retain(|m| !m.dead);
        self.mimics = mimics;

        let mut drain = 0.0;
        let mut feeding = me;
        for m in &mut self.moths {
            let (dir, d) = toward((m.x, m.y), me);
            let drawn = !self.p.out && d < 130.0 + 260.0 * self.p.ember;
            let (dir, v) = if drawn { (dir, if d > 16.0 { 165.0 } else { 0.0 }) } else {
                let (dir, d) = toward((m.x, m.y), m.home);
                (dir, if d > 4.0 { 70.0 } else { 0.0 })
            };
            // They come crooked, like anything that flies.
            let w = sinf(self.time * 5.0 + m.home.0) * 0.8;
            m.x += (dir.0 - dir.1 * w) * v * h;
            m.y += (dir.1 + dir.0 * w) * v * h;
            if drawn && d < 34.0 {
                drain += 13.0 * h;
                feeding = (m.x, m.y);
            }
        }
        if drain > 0.0 && !self.immortal {
            self.p.light -= drain;
            if self.random() < 0.08 {
                let a = self.random() * 6.28;
                self.spark(me.0, me.1, a, 130.0, 0.5, draw::GOLD);
            }
            if self.p.light <= 0.0 {
                self.p.light = 0.0;
                return self.die(feeding);
            }
        }

        let t = self.room_time;
        for s in &mut self.shears {
            let phase = libm::modff(t / s.period).0;
            // Eased at both ends, like a hand on a loom.
            let k = 0.5 - 0.5 * cosf(phase * core::f32::consts::TAU);
            (s.x, s.y) = (s.a.0 + (s.b.0 - s.a.0) * k, s.a.1 + (s.b.1 - s.a.1) * k);
            if length(s.x - me.0, s.y - me.1) < 40.0 {
                hit = Some((38.0, (s.x, s.y)));
            }
        }

        let mut fired = Vec::new();
        for n in &mut self.needles {
            n.rest -= h;
            if n.aim > 0.0 {
                n.aim -= h;
                if n.aim <= 0.0 {
                    n.rest = 1.1;
                    fired.push((n.x, n.y, n.angle));
                }
            }
            // Where there is iron to cut, they are part of the lock.
            if self.irons.is_empty() && struck(n.x, n.y) {
                n.dead = true;
                kills.push((n.x, n.y));
            }
        }
        self.needles.retain(|n| !n.dead);
        for (x, y, a) in fired {
            let (c, s) = (cosf(a), sinf(a));
            self.shots.push(Shot { x: x + c * 24.0, y: y + s * 24.0, vx: c * 640.0, vy: s * 640.0, dead: false });
            self.synth.play(Sfx::Fire, pan(x));
        }
        let mut shots = core::mem::take(&mut self.shots);
        for s in &mut shots {
            s.x += s.vx * h;
            s.y += s.vy * h;
            if self.blocked(s.x, s.y) {
                s.dead = true;
                self.burst(s.x, s.y, 8, 200.0, draw::BLADE);
                self.wave(s.x, s.y, 0.3, Voice::Echo);
            } else if length(s.x - me.0, s.y - me.1) < 22.0 && !dashing {
                s.dead = true;
                hit = Some((22.0, (s.x - s.vx * 0.05, s.y - s.vy * 0.05)));
            }
            // A needle doesn't care whom it hits.
            for v in &mut self.snips {
                if !s.dead && length(s.x - v.x, s.y - v.y) < 24.0 {
                    s.dead = true;
                    v.dead = true;
                    kills.push((v.x, v.y));
                }
            }
        }
        shots.retain(|s| !s.dead);
        self.shots = shots;
        self.snips.retain(|s| !s.dead);

        for (x, y) in kills {
            self.fell(x, y);
        }
        if let Some((amount, from)) = hit {
            self.hurt(amount, from);
        }
    }

    /// Whatever is wrong with this room.
    fn step_law(&mut self) {
        let h = STEP;
        let law = self.law();
        let (x, y) = (self.p.x, self.p.y);
        if let Some(k) = &mut self.husk {
            k.2 -= h;
            if k.2 <= 0.0 {
                let (hx, hy, _) = *k;
                self.husk = None;
                self.burst(hx, hy, 24, 260.0, draw::GOLD);
            }
        }

        if law.unravel {
            for f in self.fray.iter_mut().filter(|f| **f > 0.0) {
                *f += h;
                if *f > KNIT {
                    *f = 0.0;
                }
            }
            let near = |p: (u8, u8)| length(at(p).0 - x, at(p).1 - y) < 80.0;
            let def = rooms::lay(self.place);
            let (col, row) = ((x / TILE) as usize, ((y - TOP) / TILE) as usize);
            let f = &mut self.fray[(row * COLS + col).min(COLS * ROWS - 1)];
            // The edges of the room hold: where you came in, where you leave.
            if *f == 0.0 && !near(def.spawn) && !def.exit.is_some_and(near) {
                *f = h;
            }
        }
        if self.p.dash_left <= -0.03 {
            if self.hole(x, y) {
                return self.fall();
            }
            let r = 26.0;
            if ![(-r, -r), (r, -r), (-r, r), (r, r)].iter().any(|d| self.hole(x + d.0, y + d.1)) {
                self.firm = (x, y);
            }
        }

        if x < self.tide() && !self.immortal {
            self.p.light -= 60.0 * h;
            self.shake = self.shake.max(4.0);
            if self.random() < 0.15 {
                let a = self.random() * 6.28;
                self.spark(x, y, a, 160.0, 0.5, draw::CORAL);
            }
            if self.p.light <= 0.0 {
                self.p.light = 0.0;
                return self.die((self.tide().min(x), y));
            }
        }

        if let (Some(seat), Some(t)) = (law.mirror, &mut self.twin) {
            let (sx, sy) = at(seat);
            if !t.seated && length(t.x - sx, t.y - sy) < 24.0 {
                t.seated = true;
                (t.x, t.y) = (sx, sy);
                self.synth.play(Sfx::Bell, pan(sx));
                self.synth.play(Sfx::Seam, pan(sx));
                self.wave(sx, sy, 0.9, Voice::Echo);
            } else if !t.seated && length(t.x - x, t.y - y) < 28.0 {
                // Nothing cuts through yourself.
                let from = (t.x, t.y);
                self.p.dash_left = -1.0;
                self.hurt(24.0, from);
            }
        }
    }

    /// Through the cloth, and back to the last place that held.
    fn fall(&mut self) {
        if self.immortal {
            return;
        }
        let (x, y) = (self.p.x, self.p.y);
        self.burst(x, y, 30, 300.0, draw::CORAL);
        self.synth.play(Sfx::Hurt, pan(x));
        self.shake = self.shake.max(12.0);
        self.thud = (0.7, 0.3);
        // The first hole is only there to be learned from.
        self.p.light -= if self.room == 0 { 5.0 } else { 18.0 };
        if self.p.light <= 0.0 {
            self.p.light = 0.0;
            return self.die((x, y));
        }
        (self.p.x, self.p.y) = self.firm;
        (self.p.vx, self.p.vy) = (0.0, 0.0);
        self.p.safe = 1.2;
        self.p.dazed = 0.5;
        self.p.dash_wait = 0.5;
        self.trail.fill(self.firm);
        for i in 0..self.fray.len() {
            let (tx, ty) = (((i % COLS) as f32 + 0.5) * TILE, ((i / COLS) as f32 + 0.5) * TILE + TOP);
            if length(tx - self.firm.0, ty - self.firm.1) < 90.0 {
                self.fray[i] = 0.0;
            }
        }
    }

    fn step_blades(&mut self) {
        let h = STEP;
        let me = (self.p.x, self.p.y);
        let mut hit: Option<(f32, (f32, f32))> = None;
        for s in &mut self.stalkers {
            s.alert -= h;
            let long = length(s.b.0 - s.a.0, s.b.1 - s.a.1);
            if s.alert <= 0.0 && (s.k - s.goal).abs() * long < 6.0 {
                // Nothing to hear. It paces.
                s.goal = if s.k > 0.5 { 0.0 } else { 1.0 };
            }
            let top = if s.alert > 0.0 { 420.0 } else { 120.0 };
            let gap = (s.goal - s.k) * long;
            s.v += ((gap * 7.0).clamp(-top, top) - s.v) * ease(9.0);
            s.k = (s.k + s.v * h / long).clamp(0.0, 1.0);
            let (x, y) = s.at();
            if length(x - me.0, y - me.1) < 40.0 {
                hit = Some((34.0, (x, y)));
            }
        }
        let mut bit = Vec::new();
        // The less there is left to hold it, the faster the clock runs.
        let haste = if self.law().clock { 1.15 + 0.4 * (self.tied.len() - self.knots.len()) as f32 } else { 1.0 };
        for j in &mut self.jaws {
            let inside = length(j.x - me.0, j.y - me.1) < JAW;
            j.taste = if inside { j.taste + h } else { 0.0 };
            j.bite = match j.bite {
                Bite::Open if j.taste > 1.1 => Bite::Wind(0.26),
                Bite::Open => Bite::Open,
                Bite::Wind(t) if t > 0.0 => Bite::Wind(t - h),
                Bite::Wind(_) => {
                    bit.push((j.x, j.y));
                    Bite::Snap(0.14)
                }
                Bite::Snap(t) if t > 0.0 => {
                    if inside {
                        hit = Some((34.0, (j.x, j.y)));
                    }
                    Bite::Snap(t - h)
                }
                Bite::Snap(_) => Bite::Shut(0.95),
                Bite::Shut(t) if t > 0.0 => Bite::Shut(t - h),
                Bite::Shut(_) => Bite::Open,
            };
        }
        for (x, y) in bit {
            self.synth.play(Sfx::Clash, pan(x));
            self.shake = self.shake.max(5.0);
            self.wave(x, y, 0.4, Voice::Echo);
        }
        for b in &mut self.hands {
            b.rest -= h;
            b.speed += (b.want * haste - b.speed) * ease(3.5);
            b.angle += b.speed * h;
            let (c, s) = (cosf(b.angle), sinf(b.angle));
            let (dx, dy) = (me.0 - b.x, me.1 - b.y);
            let along = (dx * c + dy * s).clamp(20.0, b.reach);
            let (nx, ny) = (b.x + c * along, b.y + s * along);
            if length(me.0 - nx, me.1 - ny) < 22.0 {
                hit = Some((28.0, (nx, ny)));
            }
        }
        // Iron gives to iron.
        let shots: Vec<_> = self.shots.iter().map(|s| (s.x, s.y)).collect();
        let cut: Vec<_> = self.irons.iter().copied().filter(|i| shots.iter().any(|s| length(s.0 - i.0, s.1 - i.1) < 26.0)).collect();
        if !cut.is_empty() {
            self.irons.retain(|i| !cut.contains(i));
            for (x, y) in cut {
                self.burst(x, y, 44, 520.0, draw::BLADE);
                self.wave(x, y, 0.5, Voice::Echo);
                self.synth.play(Sfx::Plate, pan(x));
                self.synth.play(Sfx::Clash, pan(x));
            }
            if !self.laced() {
                self.synth.play(Sfx::Seam, 0.0);
            }
        }
        if let Some((amount, from)) = hit {
            self.hurt(amount, from);
        }
    }

    fn step_maw(&mut self) {
        let h = STEP;
        let me = (self.p.x, self.p.y);
        self.scars.retain_mut(|s| {
            s.age += h;
            s.age < SCAR
        });
        let on_scar = self.scars.iter().find_map(|s| {
            let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
            let k = (((me.0 - s.a.0) * dx + (me.1 - s.a.1) * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
            let q = (s.a.0 + dx * k, s.a.1 + dy * k);
            (s.age > 0.25 && length(q.0 - me.0, q.1 - me.1) < 19.0).then_some(q)
        });
        if let Some(q) = on_scar {
            self.hurt(14.0, q);
            if self.scene != Scene::Play {
                return;
            }
        }
        let Some(mut m) = self.maw.take() else { return };
        m.flash *= expf(-5.0 * h);
        let (dir, d) = toward((m.x, m.y), me);
        let rage = (MAW_HP - m.hp) as f32;
        m.hunt = match m.hunt {
            Hunt::Hover(t) => {
                // Hangs back, swinging round to where you will be.
                let near = ((d - 330.0) / 120.0).clamp(-1.0, 1.0);
                let v = 170.0 + rage * 22.0;
                (m.x, m.y, _, _) = self.slide(m.x, m.y, (dir.0 * near - dir.1 * 0.7) * v * h, (dir.1 * near + dir.0 * 0.7) * v * h, 20.0);
                m.dir = dir;
                if t > 0.0 {
                    Hunt::Hover(t - h)
                } else {
                    self.synth.play(Sfx::Aim, pan(m.x));
                    Hunt::Aim(0.78 - rage * 0.07)
                }
            }
            Hunt::Aim(t) if t > 0.0 => {
                if t > 0.2 {
                    let lead = (me.0 + self.p.vx * 0.22, me.1 + self.p.vy * 0.22);
                    m.dir = toward((m.x, m.y), lead).0;
                }
                Hunt::Aim(t - h)
            }
            Hunt::Aim(_) => {
                m.from = (m.x, m.y);
                self.synth.play(Sfx::Dash, pan(m.x));
                self.synth.play(Sfx::Fire, pan(m.x));
                Hunt::Cut(1.4)
            }
            Hunt::Cut(t) => {
                let v = 1250.0 * h;
                let (x, y, hx, hy) = self.slide(m.x, m.y, m.dir.0 * v, m.dir.1 * v, 20.0);
                (m.x, m.y) = (x, y);
                if hx || hy || t <= 0.0 {
                    self.scars.push(Scar { a: m.from, b: (x, y), age: 0.0 });
                    self.wave(x, y, 0.8, Voice::Echo);
                    self.synth.play(Sfx::Clash, pan(x));
                    self.shake = self.shake.max(14.0);
                    if m.chain > 0 {
                        m.chain -= 1;
                        Hunt::Aim(0.5)
                    } else {
                        Hunt::Stuck(2.1 - rage * 0.16)
                    }
                } else {
                    Hunt::Cut(t - h)
                }
            }
            Hunt::Stuck(t) if t > 0.0 => Hunt::Stuck(t - h),
            Hunt::Stuck(_) => {
                m.chain = if m.hp <= 2 { 1 } else { 0 };
                Hunt::Hover(1.3 - rage * 0.15)
            }
        };
        let from = (m.x, m.y);
        let cutting = matches!(m.hunt, Hunt::Cut(_));
        let stuck = matches!(m.hunt, Hunt::Stuck(_));
        self.maw = Some(m);
        if cutting && d < 52.0 {
            self.hurt(34.0, from);
        } else if !stuck && d < 40.0 {
            self.hurt(14.0, from);
        }
    }

    /// Is something standing on this plate?
    fn held_down(&self, plate: (u8, u8)) -> bool {
        let (x, y) = at(plate);
        let on = |px: f32, py: f32| length(px - x, py - y) < 40.0;
        on(self.p.x, self.p.y)
            || self.echoes.iter().any(|e| !e.gone && on(e.x, e.y))
            || self.husk.is_some_and(|k| on(k.0, k.1))
    }

    fn step_first(&mut self) {
        let Some(mut f) = self.first.take() else { return };
        let h = STEP;
        let me = (self.p.x, self.p.y);
        let (dir, d) = toward((f.x, f.y), me);
        f.flash *= expf(-6.0 * h);
        if self.ticks % 4 == 0 {
            if self.wake.len() >= 150 {
                self.wake.remove(0);
            }
            self.wake.push((f.x, f.y, matches!(f.mood, Mood::Dash(_))));
        }
        let dashing = self.p.dash_left > -0.03;
        let mut speed = (0.0, 0.0);
        match f.mood {
            Mood::Drift(t) => {
                // Circles you, the way you circle it.
                let near = if d > 260.0 { 1.0 } else { -0.5 };
                speed = ((dir.0 * near - dir.1) * 105.0, (dir.1 * near + dir.0) * 105.0);
                f.dir = dir;
                let wind = [0.42, 0.36, 0.3][f.phase() as usize];
                f.mood = if t > 0.0 { Mood::Drift(t - h) } else { Mood::Wind(wind, f.recall()) };
                f.chain = f.phase();
                if t <= 0.0 {
                    self.synth.play(Sfx::Aim, pan(f.x));
                }
            }
            Mood::Wind(t, kind) if t > 0.0 => {
                // It commits to a line a moment before it moves: dodge then.
                if t > 0.14 {
                    // Aims where you are going, not where you are.
                    let lead = (me.0 + self.p.vx * 0.2, me.1 + self.p.vy * 0.2);
                    f.dir = toward((f.x, f.y), lead).0;
                }
                f.mood = Mood::Wind(t - h, kind);
            }
            Mood::Wind(_, kind) => {
                if kind == PULSED {
                    self.wave(f.x, f.y, 1.4, Voice::First);
                    self.synth.play(Sfx::Pulse, pan(f.x));
                    f.mood = if f.chain > 0 {
                        f.chain -= 1;
                        Mood::Wind(0.34, DASHED)
                    } else {
                        Mood::Spent(0.95)
                    };
                } else {
                    self.synth.play(Sfx::Dash, pan(f.x));
                    f.mood = Mood::Dash(0.36);
                }
                f.flash = 1.0;
            }
            Mood::Dash(t) => {
                speed = (f.dir.0 * 1060.0, f.dir.1 * 1060.0);
                f.mood = if t > 0.0 {
                    Mood::Dash(t - h)
                } else if f.chain > 0 {
                    f.chain -= 1;
                    Mood::Wind(0.27, DASHED)
                } else {
                    Mood::Spent(0.8)
                };
            }
            Mood::Spent(t) => f.mood = if t > 0.0 { Mood::Spent(t - h) } else { Mood::Drift(f.pause()) },
        }
        let k = if matches!(f.mood, Mood::Dash(_)) { 1.0 } else { ease(8.0) };
        f.vx += (speed.0 - f.vx) * k;
        f.vy += (speed.1 - f.vy) * k;
        let (x, y, hx, hy) = self.slide(f.x, f.y, f.vx * h, f.vy * h, 18.0);
        (f.x, f.y) = (x, y);
        if (hx || hy) && matches!(f.mood, Mood::Dash(_)) {
            self.shake = self.shake.max(8.0);
            self.wave(x, y, 0.4, Voice::Echo);
            f.chain = 0;
            f.mood = Mood::Spent(1.15);
        }

        if d < 42.0 {
            match f.mood {
                Mood::Spent(_) if dashing && f.flash < 0.25 => {
                    let before = f.phase();
                    f.hp -= 1;
                    f.flash = 1.0;
                    f.chain = 0;
                    if f.phase() != before && f.hp > 0 {
                        // It calls for help, and takes your light with it.
                        self.wave(f.x, f.y, 1.4, Voice::First);
                        self.synth.play(Sfx::Bell, 0.0);
                        self.p.ember = 0.25;
                        // Part of it stays behind, as part of you always did.
                        self.shades.push(Shade { path: core::mem::take(&mut self.wake), t: -1.5 });
                        for spot in [(5, 4), (35, 18)] {
                            let (x, y) = at(spot);
                            self.snips.push(Snip { x, y, home: (x, y), goal: me, angle: 0.0, alert: 6.0, wait: 1.0, chop: 0.0, stun: 0.0, lunge: -1.0, dead: false });
                        }
                    }
                    f.mood = Mood::Drift(0.9);
                    (f.vx, f.vy) = (self.p.dir.0 * 900.0, self.p.dir.1 * 900.0);
                    self.p.safe = self.p.safe.max(0.35);
                    self.shake = 14.0;
                    self.motes.push(Mote { x: f.x, y: f.y, light: 5.0 });
                    self.burst(f.x, f.y, 50, 700.0, draw::PALE);
                    self.wave(f.x, f.y, 0.7, Voice::Own);
                    self.synth.play(Sfx::Kill, pan(f.x));
                    self.synth.play(Sfx::Hurt, pan(f.x));
                }
                Mood::Dash(_) | Mood::Wind(..) | Mood::Drift(_) if dashing => {
                    // Same move, same moment. Neither gives.
                    (self.p.vx, self.p.vy) = (dir.0 * 700.0, dir.1 * 700.0);
                    self.p.dash_left = -0.05;
                    self.p.safe = self.p.safe.max(0.5);
                    f.mood = Mood::Drift(0.35);
                    (f.vx, f.vy) = (-dir.0 * 500.0, -dir.1 * 500.0);
                    self.shake = 10.0;
                    self.burst(f.x, f.y, 24, 520.0, draw::WHITE);
                    self.synth.play(Sfx::Clash, pan(f.x));
                }
                Mood::Dash(_) => self.hurt(28.0, (f.x, f.y)),
                _ => {}
            }
        }
        if f.hp == 0 && self.scene == Scene::Play {
            self.burst(f.x, f.y, 120, 900.0, draw::PALE);
            self.wave(f.x, f.y, 2.0, Voice::Own);
            self.shake = 24.0;
            self.synth.play(Sfx::Death, pan(f.x));
            self.synth.play(Sfx::Seam, 0.0);
            self.waves.retain(|w| w.voice != Voice::First);
            self.snips.clear();
            self.shots.clear();
            self.shades.clear();
            self.scene = Scene::Choice;
            self.room_time = 0.0;
        } else {
            self.first = Some(f);
            self.step_shades(dashing);
        }
    }

    /// What the First left behind. Only its rushes cut, and so do yours.
    fn step_shades(&mut self, dashing: bool) {
        let me = (self.p.x, self.p.y);
        let mut struck = None;
        for (i, s) in self.shades.iter_mut().enumerate() {
            s.t += STEP;
            if s.t * 30.0 >= s.path.len() as f32 {
                s.t = -1.2;
            }
            let (x, y, rushing) = s.at();
            if s.t > 0.0 && length(x - me.0, y - me.1) < 34.0 && (dashing || rushing) {
                struck = Some((i, x, y));
            }
        }
        if let Some((i, x, y)) = struck {
            if dashing {
                self.shades.remove(i);
                self.fell(x, y);
            } else {
                self.hurt(14.0, (x, y));
            }
        }
    }

    fn step_room(&mut self) {
        let me = (self.p.x, self.p.y);
        let mut got = 0.0;
        self.motes.retain(|m| {
            let near = length(m.x - me.0, m.y - me.1) < 32.0;
            if near {
                got += m.light;
            }
            !near
        });
        if got > 0.0 {
            self.p.light = (self.p.light + got).min(self.cap);
            self.p.flash = 0.8;
            self.burst(me.0, me.1, 12, 200.0, draw::GOLD);
            self.synth.play(Sfx::Mote, pan(me.0));
        }

        if let Some((x, y)) = self.spool.filter(|s| length(s.0 - me.0, s.1 - me.1) < 36.0) {
            self.spool = None;
            self.taken |= 1 << self.room;
            if self.cap < FULL {
                self.cap = (self.cap + QUARTER).min(FULL);
            } else {
                self.spare += 1;
            }
            self.p.light = (self.p.light + QUARTER).min(self.cap);
            self.p.flash = 1.0;
            self.thud = (0.5, 0.5);
            self.burst(x, y, 60, 520.0, draw::GOLD);
            self.wave(x, y, 1.0, Voice::Own);
            self.synth.play(Sfx::Seam, pan(x));
            self.synth.play(Sfx::Bell, pan(x));
        }

        let def = rooms::lay(self.place);
        let pressed = match (def.law.mirror, def.plate) {
            (Some(seat), _) => Some((self.twin.as_ref().is_some_and(|t| t.seated), seat)),
            (_, Some(p)) => Some((self.held_down(p) && def.law.husk.is_none_or(|q| self.held_down(q)), p)),
            _ => None,
        };
        if let Some((pressed, plate)) = pressed {
            let (x, y) = at(plate);
            if pressed && !self.pressed {
                self.synth.play(Sfx::Plate, pan(x));
                self.wave(x, y, 0.4, Voice::Echo);
            }
            self.pressed = pressed;
            // Never close on someone standing in the way.
            let d = def.door.unwrap_or_default();
            let ((l, t), (r, b)) = (at((d.0, d.1)), at((d.0 + d.2, d.1 + d.3)));
            let within = me.0 > l - HALF - 1.0 && me.0 < r + HALF + 1.0 && me.1 > t - HALF && me.1 < b + HALF;
            if pressed {
                self.door = def.hold;
            } else if !(within && self.door > 0.0 && self.door < 0.05) {
                self.door = (self.door - STEP).max(0.0);
            }
        }

        if self.ticks % 4 == 0 {
            self.life.record(me.0, me.1, self.flags);
            self.flags = 0;
        }
        self.ticks += 1;

        if let Some(exit) = def.exit {
            let (x, y) = at(exit);
            self.balk -= STEP;
            let here = length(x - me.0, y - me.1) < 38.0;
            if here && self.laced() {
                // Laced shut. The knots answer from wherever they are.
                if self.balk <= 0.0 {
                    self.balk = 1.4;
                    self.synth.play(Sfx::Refuse, pan(x));
                    for (kx, ky) in self.knots.iter().chain(&self.irons).copied().collect::<Vec<_>>() {
                        self.wave(kx, ky, 0.35, Voice::Echo);
                    }
                }
            } else if here {
                self.p.light = (self.p.light + 8.0).min(self.cap);
                self.synth.play(Sfx::Seam, 0.0);
                self.listen();
                self.enter(self.room + 1);
                self.keep(self.p.light);
            }
        }
    }

    /// The knots sing in the order they want to be undone, then wait.
    fn step_song(&mut self) {
        if !self.law().song || self.knots.is_empty() {
            return;
        }
        const NOTE: f32 = 0.6;
        let before = self.song;
        self.song += STEP;
        for (i, (x, y)) in self.knots.clone().into_iter().enumerate() {
            let due = i as f32 * NOTE;
            if before < due && self.song >= due {
                self.synth.play(Sfx::Chime((self.tied.len() - self.knots.len() + i) as u8), pan(x));
                self.wave(x, y, 0.5, Voice::Echo);
            }
        }
        if self.song > self.knots.len() as f32 * NOTE + 3.4 {
            self.song = -0.01;
        }
    }

    /// Which knot is singing now, and how brightly.
    fn singing(&self, i: usize) -> f32 {
        let since = self.song - i as f32 * 0.6;
        if self.law().song && since >= 0.0 { (1.0 - since / 0.55).max(0.0) } else { 0.0 }
    }

    /// Can you lie down here? Only with something left to lose, and only while
    /// the other mark is still waiting.
    fn can_lie(&self) -> bool {
        let Some(nook) = &rooms::lay(self.place).nook else { return false };
        let on = |s: (u8, u8)| length(at(s).0 - self.p.x, at(s).1 - self.p.y) < 40.0;
        !self.unlaced && nook.seats.iter().any(|&s| on(s)) && self.sat != [true; 2] && (self.spare > 0 || self.cap > QUARTER)
    }

    /// The corner that takes two of you, and what is kept in it.
    fn step_nook(&mut self) {
        let Some(nook) = &rooms::lay(self.place).nook else { return };
        let me = (self.p.x, self.p.y);
        let on = |seat: (u8, u8), p: (f32, f32)| length(at(seat).0 - p.0, at(seat).1 - p.1) < 40.0;
        if !self.unlaced {
            let sat = nook.seats.map(|s| on(s, me) || self.echoes.iter().any(|e| !e.gone && on(s, (e.x, e.y))));
            for i in 0..2 {
                if sat[i] && !self.sat[i] {
                    // The empty one answers.
                    let (x, y) = at(nook.seats[1 - i]);
                    self.wave(x, y, 0.45, Voice::Echo);
                    self.synth.play(Sfx::Plate, pan(at(nook.seats[i]).0));
                }
            }
            self.sat = sat;
            self.together = if sat == [true; 2] { self.together + STEP } else { 0.0 };
            if self.together > 0.25 {
                self.unlaced = true;
                let (x, y) = at(nook.heart());
                self.wave(x, y, 1.2, Voice::Echo);
                self.burst(x, y, 50, 420.0, draw::ECHO);
                self.synth.play(Sfx::Seam, pan(x));
                self.synth.play(Sfx::Bell, pan(x));
                self.thud = (0.6, 0.2);
            }
        }
        let i = &self.last;
        let lies = i.sneak != 0 && length(i.move_x, i.move_y) < 0.16 && self.can_lie();
        self.lying = if lies { self.lying + STEP } else { 0.0 };
        if self.lying > LIE {
            self.p.light = 0.0;
            return self.die(me);
        }
        if on(nook.heart(), me) {
            if self.reading.is_none_or(|r| r.0 != nook.scrap || r.1 > READ - 1.0) {
                self.reading = Some((nook.scrap, 0.0));
                self.synth.play(Sfx::Hum(3), 0.0);
                if self.save.scraps >> nook.scrap & 1 == 0 {
                    self.save.scraps |= 1 << nook.scrap;
                    self.save_dirty = true;
                }
            }
            // Nothing can reach you in here, and your light keeps.
            self.p.safe = self.p.safe.max(0.05);
            self.p.still = 0.0;
        }
        if let Some((_, t)) = &mut self.reading {
            *t += STEP;
            if *t > READ {
                self.reading = None;
            }
        }
    }

    /// When you have been loud she feels for you through the cloth, humming.
    fn step_her(&mut self) {
        let k = ease(0.7);
        self.her = (self.her.0 + (self.heard.0 - self.her.0) * k, self.her.1 + (self.heard.1 - self.her.1) * k);
        if !self.loud() {
            return;
        }
        let before = self.hum;
        self.hum -= STEP;
        // Four notes, a second apart, then a long wait.
        for n in 0..4 {
            let due = 3.6 - n as f32 * 1.2;
            if before > due && self.hum <= due {
                self.synth.play(Sfx::Hum(n), pan(self.her.0));
                self.thud.0 = self.thud.0.max(0.25);
            }
        }
        if self.hum <= 0.0 {
            self.hum = 13.0;
        }
    }

    fn step_effects(&mut self) {
        let h = STEP;
        let me = (self.p.x, self.p.y);
        let fade = expf(-1.15 * h);
        for l in &mut self.lit {
            *l *= fade;
        }
        let mut ripped = None;
        for w in &mut self.waves {
            w.age += h;
            let (r, s) = (w.radius(), w.strength());
            for row in 0..ROWS {
                for col in 0..COLS {
                    let (dx, dy) = ((col as f32 + 0.5) * TILE - w.x, (row as f32 + 0.5) * TILE + TOP - w.y);
                    let d2 = dx * dx + dy * dy;
                    if d2 < (r + 20.0) * (r + 20.0) && d2 > (r - 36.0).max(0.0) * (r - 36.0).max(0.0) {
                        let l = &mut self.lit[row * COLS + col];
                        *l = l.max((s * 1.6).min(1.0));
                    }
                }
            }
            if w.voice == Voice::First && !w.spent && (length(w.x - me.0, w.y - me.1) - r).abs() < 15.0 {
                w.spent = true;
                ripped = Some((w.x, w.y));
            }
        }
        self.waves.retain(|w| w.age < Wave::LIFE);
        if let Some(from) = ripped {
            self.hurt(20.0, from);
        }
        let drag = expf(-3.2 * h);
        for s in &mut self.sparks {
            s.x += s.vx * h;
            s.y += s.vy * h;
            s.vx *= drag;
            s.vy *= drag;
            s.life -= h;
        }
        self.sparks.retain(|s| s.life > 0.0);

        if self.scene == Scene::Choice && self.room_time > 1.0 {
            for (mend, spot) in [(true, (10, 11)), (false, (30, 11))] {
                let (x, y) = at(spot);
                if length(x - me.0, y - me.1) < 36.0 {
                    return self.end(mend);
                }
            }
        }

        let hunted = self.snips.iter().filter(|s| s.alert > 0.0).count() as f32 * 0.4
            + self.needles.iter().filter(|n| n.aim > 0.0).count() as f32 * 0.3
            + self.mimics.iter().filter(|m| m.wake > 0.0 || m.warn > 0.0).count() as f32 * 0.5
            + if self.p.out { 0.35 + self.p.dread * 0.05 } else { 0.0 }
            + if self.law().tide > 0.0 { 0.75 } else { 0.0 }
            + if self.maw.is_some() { 0.9 } else { 0.0 }
            + if self.first.is_some() { 0.8 } else { 0.0 };
        self.synth.danger = hunted.min(1.0);
        let light = if self.p.out {
            // The heart does the counting.
            (0.3 - self.p.dread * 0.022).max(0.0)
        } else if self.scene == Scene::Play { self.p.light / FULL } else { 1.0 };
        // A low light brings a heartbeat, in the ears and in the hands.
        self.beat -= h;
        if light < 0.35 && self.beat <= 0.0 {
            self.beat = 0.45 + light * 1.6;
            self.synth.play(Sfx::Heart, 0.0);
            self.thud.0 = self.thud.0.max(0.75 - light);
        }
        let still = expf(-9.0 * h);
        self.thud = (self.thud.0 * still, self.thud.1 * still);

        // Whatever moves tugs on the cloth; the way out pulls.
        let mut tugs: Vec<(f32, f32, f32, f32)> = Vec::new(); // x, y, reach, force
        if !matches!(self.scene, Scene::Dying(_) | Scene::Ending { .. }) {
            tugs.push((me.0, me.1, 120.0, 900.0 + length(self.p.vx, self.p.vy) * 4.0));
        }
        tugs.extend(self.snips.iter().map(|s| (s.x, s.y, 80.0, if s.alert > 0.0 { 2300.0 } else { 1000.0 })));
        tugs.extend(self.shears.iter().map(|s| (s.x, s.y, 95.0, 2600.0)));
        tugs.extend(self.stalkers.iter().map(|s| (s.at().0, s.at().1, 110.0, 3000.0)));
        tugs.extend(self.jaws.iter().map(|j| (j.x, j.y, 90.0, if matches!(j.bite, Bite::Open) { 700.0 } else { -3200.0 })));
        for b in &self.hands {
            tugs.extend((1..=4).map(|i| {
                let d = b.reach * i as f32 / 4.0;
                (b.x + cosf(b.angle) * d, b.y + sinf(b.angle) * d, 70.0, 1700.0)
            }));
        }
        tugs.extend(self.twin.iter().map(|t| (t.x, t.y, 90.0, 1300.0)));
        tugs.extend(self.maw.iter().map(|m| (m.x, m.y, 190.0, 4200.0)));
        tugs.extend(self.echoes.iter().filter(|e| !e.gone).map(|e| (e.x, e.y, 90.0, 1300.0)));
        tugs.extend(self.mimics.iter().map(|m| (m.x, m.y, 90.0, 1300.0)));
        tugs.extend(self.moths.iter().map(|m| (m.x, m.y, 70.0, -900.0)));
        if self.loud() && self.scene == Scene::Play {
            tugs.push((self.her.0, self.her.1, 260.0, -2600.0 - 1700.0 * sinf(self.time * 1.3)));
        }
        tugs.extend(self.shades.iter().filter(|s| s.t > 0.0).map(|s| (s.at().0, s.at().1, 90.0, 1300.0)));
        tugs.extend(self.first.iter().map(|f| (f.x, f.y, 170.0, 3600.0)));
        if self.scene == Scene::Play {
            if let Some(e) = rooms::lay(self.place).exit {
                let (x, y) = at(e);
                tugs.push((x, y, 150.0, -1500.0 - 500.0 * sinf(self.time * 2.2)));
            }
        }
        let waves: Vec<_> = self.waves.iter().map(|w| (w.x, w.y, w.radius(), w.strength() * 7_500.0)).collect();
        let wind = self.wind();
        self.grid.step(h, |x, y| {
            let mut f = (wind.0 * 6.0, wind.1 * 6.0);
            for &(tx, ty, reach, force) in &tugs {
                let (dx, dy) = (x - tx, y - ty);
                let d2 = dx * dx + dy * dy;
                if d2 < reach * reach {
                    let d = sqrtf(d2).max(1.0);
                    let p = (1.0 - d / reach) * force / d;
                    f.0 += dx * p;
                    f.1 += dy * p;
                }
            }
            for &(wx, wy, r, force) in &waves {
                let (dx, dy) = (x - wx, y - wy);
                let d2 = dx * dx + dy * dy;
                if d2 < (r + 75.0) * (r + 75.0) {
                    let d = sqrtf(d2).max(1.0);
                    let p = (1.0 - (d - r).abs() / 75.0).max(0.0) * force / d;
                    f.0 += dx * p;
                    f.1 += dy * p;
                }
            }
            f
        });
    }
}
