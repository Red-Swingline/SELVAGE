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
#[cfg(test)]
mod tests;

use alloc::{vec, vec::Vec};
use audio::{Sfx, Synth};
use foes::{First, Mimic, Mood, Moth, Needle, Shear, Shot, Snip};
use gfx::{Color, Frame};
use grid::Grid;
use libm::{atan2f, cosf, expf, sinf, sqrtf};
use life::{Life, Save, DASHED, PULSED};
use rooms::{at, COLS, ROWS, TILE, TOP};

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
pub const MEND_AT: (f32, f32) = (330.0, 560.0);
pub const CUT_AT: (f32, f32) = (950.0, 560.0);
const FULL: f32 = 100.0;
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
}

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
    pub synth: Synth,
    pub frame: Frame,
    paused: bool,
    p: Player,
    room: usize,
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
    balk: f32,
    shots: Vec<Shot>,
    first: Option<First>,
    door: f32,
    pressed: bool,
    shake: f32,
    /// Fades in at each room and scene change.
    fade: f32,
    time: f32,
    room_time: f32,
    pending: f32,
    held: [bool; 3],
    rng: u32,
    /// Tests only: take no damage.
    immortal: bool,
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
            },
            room: 0,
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
            balk: 0.0,
            shots: Vec::new(),
            first: None,
            door: 0.0,
            pressed: false,
            shake: 0.0,
            fade: 1.0,
            time: 0.0,
            room_time: 0.0,
            pending: 0.0,
            held: [false; 3],
            rng: 0x9E37_79B9,
            immortal: false,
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
        self.p.still = 0.0;
        self.p.ember = 1.0;
        self.p.out = false;
        self.p.heat = 0.0;
        self.p.dread = 0.0;
        self.shots.clear();
        self.first = None;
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
        (self.p.x, self.p.y) = (WIDTH / 2.0, 560.0);
        (self.p.vx, self.p.vy) = (0.0, 0.0);
        self.p.light = FULL;
        self.trail.fill((self.p.x, self.p.y));
    }

    /// Begin a life from the beginning. `room` is for development only.
    pub fn start(&mut self, room: usize) {
        self.scene = Scene::Play;
        self.life = Life::default();
        // A cutter starts with less, and takes the rest.
        self.p.light = if self.cut { 80.0 } else { FULL };
        self.p.safe = 0.0;
        self.synth.play(Sfx::Bell, 0.0);
        self.enter(room.min(rooms::ALL.len() - 1));
    }

    fn enter(&mut self, room: usize) {
        self.clear_room();
        self.room = room;
        let def = &rooms::ALL[room];
        for row in 0..ROWS {
            for col in 0..COLS {
                self.solid[row * COLS + col] = rooms::is_wall(def, col, row);
            }
        }
        (self.p.x, self.p.y) = at(def.spawn);
        (self.p.vx, self.p.vy) = (0.0, 0.0);
        self.p.dash_left = -1.0;
        self.trail.fill((self.p.x, self.p.y));
        self.life.rooms.push(Vec::new());
        self.flags = 0;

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
        self.knots.extend(def.knots.iter().map(|&k| at(k)));
        for (life, l) in self.save.recent.iter().enumerate() {
            if let Some(s) = l.rooms.get(room).and_then(|r| r.first()) {
                self.echoes.push(Echo { life, x: s.x as f32, y: s.y as f32, at: 0, dash: 0.0, gone: false });
            }
        }
        if def.exit.is_none() {
            // Reach the end on your very first life, and it is this one.
            let moves = self.save.first.as_ref().unwrap_or(&self.life).moves();
            let (x, y) = at((33, 11));
            self.first = Some(First::new(x, y, moves));
            self.echoes.clear();
        }
    }

    fn die(&mut self) {
        self.scene = Scene::Dying(0.0);
        self.life.record(self.p.x, self.p.y, self.flags);
        let life = core::mem::take(&mut self.life);
        if self.save.first.is_none() {
            self.save.first = Some(life.clone());
        }
        if self.save.recent.len() >= life::MAX_RECENT {
            self.save.recent.remove(0);
            // Echo indices refer to `recent`; they fade with the room.
            self.echoes.clear();
        }
        self.save.recent.push(life);
        self.save.lives += 1;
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
        let (away, _) = toward(from, (self.p.x, self.p.y));
        (self.p.vx, self.p.vy) = (away.0 * 620.0, away.1 * 620.0);
        self.burst(self.p.x, self.p.y, 26, 480.0, draw::CORAL);
        self.synth.play(Sfx::Hurt, pan(self.p.x));
        if self.p.light <= 0.0 {
            self.p.light = 0.0;
            self.die();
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
            || (self.door_shut() && self.room_door().is_some_and(|d| rooms::inside(d, col, row)))
    }

    fn room_door(&self) -> Option<(u8, u8, u8, u8)> {
        if self.scene == Scene::Title { None } else { rooms::ALL[self.room].door }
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

    fn sight(&self) -> f32 {
        if self.p.out {
            // Each spark shows the room for an instant.
            return 26.0 + 210.0 * self.p.flash;
        }
        (95.0 + self.p.light * 1.15) * (0.2 + 0.8 * self.p.ember)
    }

    /// How visible a point is, 0 to 1: near the player, or recently touched.
    fn seen(&self, x: f32, y: f32) -> f32 {
        let r = self.sight();
        let near = (1.35 * (1.0 - length(x - self.p.x, y - self.p.y) / r)).clamp(0.0, 1.0);
        let (col, row) = ((x / TILE).clamp(0.0, 39.0) as usize, ((y - TOP) / TILE).clamp(0.0, 21.0) as usize);
        // The First gives off its own cold light.
        let cold = self.first.as_ref().map_or(0.0, |f| 0.7 * (1.0 - length(x - f.x, y - f.y) / 200.0));
        near.max(self.lit[row * COLS + col]).max(cold).min(1.0)
    }

    // ---- time ----

    pub fn update(&mut self, dt: f32, input: &Input) {
        let now = [input.dash != 0, input.pulse != 0, input.pause != 0];
        let hit = [now[0] && !self.held[0], now[1] && !self.held[1], now[2] && !self.held[2]];
        self.held = now;

        if hit[2] {
            self.paused = !self.paused;
        } else if self.paused {
            if hit[0] {
                self.paused = false;
            } else if hit[1] {
                self.paused = false;
                if self.scene == Scene::Title {
                    self.quit = true;
                } else {
                    self.to_title();
                }
            }
        } else {
            self.act(hit[0], hit[1], input);
        }
        self.synth.level = if self.paused { 0.35 } else { 1.0 };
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
            self.synth.play(Sfx::Dash, pan(x));
            self.noise(x, y, 300.0);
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
            self.wave(x, y, 1.15, Voice::Own);
            self.burst(x, y, 26, 420.0, draw::GOLD);
            self.synth.play(Sfx::Pulse, pan(x));
            self.noise(x, y, 760.0);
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
        let loose: Vec<_> = self.knots.iter().copied().filter(|k| near(k.0, k.1, 135.0)).collect();
        self.knots.retain(|k| !near(k.0, k.1, 135.0));
        for (kx, ky) in &loose {
            self.burst(*kx, *ky, 34, 420.0, draw::GOLD);
            self.synth.play(Sfx::Plate, pan(*kx));
        }
        if !loose.is_empty() && self.knots.is_empty() {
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
        self.time += h;
        self.room_time += h;
        self.fade = (self.fade - h * 1.4).max(0.0);
        self.shake *= expf(-7.5 * h);

        match &mut self.scene {
            Scene::Dying(t) => {
                *t += h;
                if *t > 2.6 {
                    self.start(0);
                }
            }
            Scene::Ending { t, .. } => *t += h,
            _ => self.step_player(mx, my, sneak),
        }
        if self.scene == Scene::Title && !self.paused {
            for (cut, spot) in [(false, MEND_AT), (true, CUT_AT)] {
                if length(self.p.x - spot.0, self.p.y - spot.1) < 34.0 {
                    self.cut = cut;
                    return self.start(0);
                }
            }
        }
        if self.scene == Scene::Play {
            self.step_flame(length(mx, my) > 0.0);
            self.step_echoes();
            self.step_foes();
        }
        if self.scene == Scene::Play {
            self.step_first();
        }
        if self.scene == Scene::Play {
            self.step_room();
        }
        self.step_effects();
    }

    fn step_player(&mut self, mx: f32, my: f32, sneak: bool) {
        let h = STEP;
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
        let (nx, ny, hx, hy) = self.slide(x, y, vx * h, vy * h, HALF);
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
                e.gone = true;
                let (x, y) = (e.x, e.y);
                if died_here {
                    // What you lost is still lying where you lost it.
                    self.motes.push(Mote { x, y, light: 22.0 });
                    self.wave(x, y, 0.8, Voice::Echo);
                    self.noise(x, y, 420.0);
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
                    self.noise(x, y, 300.0);
                }
                if a.flags & PULSED != 0 {
                    self.wave(x, y, 1.0, Voice::Echo);
                    self.noise(x, y, 760.0);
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
                return self.die();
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
            if struck(n.x, n.y) {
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
                hit = Some((22.0, (s.x - s.vx, s.y - s.vy)));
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

    fn step_first(&mut self) {
        let Some(mut f) = self.first.take() else { return };
        let h = STEP;
        let me = (self.p.x, self.p.y);
        let (dir, d) = toward((f.x, f.y), me);
        f.flash *= expf(-6.0 * h);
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
            self.scene = Scene::Choice;
            self.room_time = 0.0;
        } else {
            self.first = Some(f);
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
            self.p.light = (self.p.light + got).min(FULL);
            self.p.flash = 0.8;
            self.burst(me.0, me.1, 12, 200.0, draw::GOLD);
            self.synth.play(Sfx::Mote, pan(me.0));
        }

        let def = &rooms::ALL[self.room];
        if let Some(plate) = def.plate {
            let (x, y) = at(plate);
            let on = |px: f32, py: f32| length(px - x, py - y) < 40.0;
            let pressed = on(me.0, me.1) || self.echoes.iter().any(|e| !e.gone && on(e.x, e.y));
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
            if here && !self.knots.is_empty() {
                // Laced shut. The knots answer from wherever they are.
                if self.balk <= 0.0 {
                    self.balk = 1.4;
                    self.synth.play(Sfx::Refuse, pan(x));
                    for (kx, ky) in self.knots.clone() {
                        self.wave(kx, ky, 0.35, Voice::Echo);
                    }
                }
            } else if here {
                self.p.light = (self.p.light + 8.0).min(FULL);
                self.synth.play(Sfx::Seam, 0.0);
                self.enter(self.room + 1);
            }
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
            + if self.first.is_some() { 0.8 } else { 0.0 };
        self.synth.danger = hunted.min(1.0);
        self.synth.light = if self.p.out {
            // The heart does the counting.
            (0.3 - self.p.dread * 0.022).max(0.0)
        } else if self.scene == Scene::Play { self.p.light / FULL } else { 1.0 };

        // Whatever moves tugs on the cloth; the way out pulls.
        let mut tugs: Vec<(f32, f32, f32, f32)> = Vec::new(); // x, y, reach, force
        if !matches!(self.scene, Scene::Dying(_) | Scene::Ending { .. }) {
            tugs.push((me.0, me.1, 120.0, 900.0 + length(self.p.vx, self.p.vy) * 4.0));
        }
        tugs.extend(self.snips.iter().map(|s| (s.x, s.y, 80.0, if s.alert > 0.0 { 2300.0 } else { 1000.0 })));
        tugs.extend(self.shears.iter().map(|s| (s.x, s.y, 95.0, 2600.0)));
        tugs.extend(self.echoes.iter().filter(|e| !e.gone).map(|e| (e.x, e.y, 90.0, 1300.0)));
        tugs.extend(self.mimics.iter().map(|m| (m.x, m.y, 90.0, 1300.0)));
        tugs.extend(self.moths.iter().map(|m| (m.x, m.y, 70.0, -900.0)));
        tugs.extend(self.first.iter().map(|f| (f.x, f.y, 170.0, 3600.0)));
        if self.scene == Scene::Play {
            if let Some(e) = rooms::ALL[self.room].exit {
                let (x, y) = at(e);
                tugs.push((x, y, 150.0, -1500.0 - 500.0 * sinf(self.time * 2.2)));
            }
        }
        let waves: Vec<_> = self.waves.iter().map(|w| (w.x, w.y, w.radius(), w.strength() * 7_500.0)).collect();
        self.grid.step(h, |x, y| {
            let mut f = (0.0, 0.0);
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
