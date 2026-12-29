//! Turns the game's state into light and thread.
use crate::foes::{Bite, Hunt, Mood, FIRST_HP, JAW, SCAR};
use crate::font::{text, Style};
use crate::gfx::{Color, Frame};
use crate::life::PULSED;
use crate::rooms::{self, at, COLS, ROWS, TILE, TOP};
use crate::{length, Game, Scene, Voice, CUT_AT, FULL, QUARTER, HALF, HEIGHT, MEND_AT, PULSE_COST, PULSE_REACH, HALT, ON_AT, READ, REACHED, TRAIL, WIDTH, FRAY, KNIT};
use core::f32::consts::TAU;
use libm::{cosf, sinf, expf};

pub const CORAL: Color = Color::rgb(255, 86, 98);
pub const GOLD: Color = Color::rgb(255, 190, 80);
pub const WHITE: Color = Color::rgb(255, 250, 236);
pub const ECHO: Color = Color::rgb(96, 150, 255);
pub const BLADE: Color = Color::rgb(214, 196, 255);
pub const PALE: Color = Color::rgb(206, 255, 246);
const THREAD: Color = Color::rgb(52, 208, 196);
/// The cloth changes as you go deeper: sea, moss, dusk, wine, bone.
const DYES: [Color; 10] = [
    Color::rgb(52, 208, 196),
    Color::rgb(56, 196, 160),
    Color::rgb(108, 196, 116),
    Color::rgb(66, 160, 226),
    Color::rgb(104, 130, 246),
    Color::rgb(150, 112, 240),
    Color::rgb(196, 100, 214),
    Color::rgb(222, 92, 160),
    Color::rgb(226, 104, 92),
    Color::rgb(176, 184, 206),
];
const ALARM: Color = Color::rgb(255, 48, 120);
const INK: Color = Color::rgb(20, 12, 34);
const DARK: Color = Color::rgb(8, 7, 18);
const FOLD: Color = Color::rgb(20, 22, 46);

/// One of us: the player, an echo, or the First.
struct Body {
    x: f32,
    y: f32,
    dir: (f32, f32),
    stretch: f32,
    tilt: f32,
    look: (f32, f32),
    open: f32,
    half: f32,
    edge: Color,
    fill: Color,
    /// How much of the inside is lit, from the bottom up.
    level: f32,
    eyes: Color,
    alpha: f32,
}

fn draw_body(f: &mut Frame, b: &Body) {
    let along = 1.0 + b.stretch;
    let across = 1.0 / along;
    let (dx, dy) = b.dir;
    let (sn, cs) = (sinf(b.tilt), cosf(b.tilt));
    let place = |x: f32, y: f32| {
        let (x, y) = (x * cs - y * sn, x * sn + y * cs);
        let a = (x * dx + y * dy) * along;
        let c = (-x * dy + y * dx) * across;
        (b.x + a * dx - c * dy, b.y + a * dy + c * dx)
    };
    let rect = |f: &mut Frame, l: f32, t: f32, r: f32, bo: f32, top: Color, bot: Color| {
        let (top, bot) = (top.alpha(top.3 * b.alpha), bot.alpha(bot.3 * b.alpha));
        f.quad([place(l, t), place(r, t), place(r, bo), place(l, bo)], [top, top, bot, bot]);
    };
    let h = b.half;
    let i = h - 2.4;
    f.blend(false);
    rect(f, -h, -h, h, h, b.edge, b.edge);
    rect(f, -i, -i, i, i, INK, INK);
    let top = i - 2.0 * i * b.level.clamp(0.0, 1.0);
    rect(f, -i, top, i, i, b.fill.mix(WHITE, 0.1), b.fill.mix(INK, 0.15));
    let s = h / 30.0;
    for side in [-1.0, 1.0] {
        let (x, y) = ((b.look.0 * 9.0 + side * 9.5) * s, (b.look.1 * 8.0 - 3.0) * s);
        let (w, e) = (4.6 * s, 9.0 * s * b.open);
        // A thin rim keeps eyes readable on both lit and empty insides.
        rect(f, x - w - 0.8, y - e - 0.8, x + w + 0.8, y + e + 0.8, b.edge.alpha(0.55), b.edge.alpha(0.55));
        rect(f, x - w, y - e, x + w, y + e, b.eyes, b.eyes);
    }
}

/// Whose side a past self is on, told by its outline as well as its colour:
/// a soft ring for company, thorns for a grudge.
fn halo(f: &mut Frame, x: f32, y: f32, t: f32, thorns: bool, c: Color) {
    f.blend(false);
    if thorns {
        for i in 0..8 {
            let a = i as f32 * TAU / 8.0 + sinf(t * 0.8) * 0.2;
            let (cs, sn) = (cosf(a), sinf(a));
            blade(f, x + cs * 25.0, y + sn * 25.0, a, 10.0, 3.2, c);
        }
    } else {
        f.ring(x, y, 27.0 + sinf(t * 1.7) * 1.5, 3.0, c.alpha(c.3 * 0.7));
    }
}

/// A bobbin of thread.
fn bobbin(f: &mut Frame, x: f32, y: f32, s: f32, c: Color) {
    f.blend(false);
    let bar = |f: &mut Frame, w: f32, t: f32, b: f32, c: Color| {
        f.quad([(x - w * s, y + t * s), (x + w * s, y + t * s), (x + w * s, y + b * s), (x - w * s, y + b * s)], [c; 4]);
    };
    bar(f, 11.0, -13.0, -9.0, WHITE.alpha(c.3));
    bar(f, 11.0, 9.0, 13.0, WHITE.alpha(c.3));
    bar(f, 8.0, -8.0, 8.0, c.mix(INK, 0.35));
    for i in 0..4 {
        let h = -6.0 + i as f32 * 4.0;
        f.line((x - 8.0 * s, y + h * s), (x + 8.0 * s, y + (h + 2.0) * s), 1.3 * s, 1.3 * s, c, c);
    }
}

fn blade(f: &mut Frame, x: f32, y: f32, angle: f32, long: f32, wide: f32, c: Color) {
    let (cs, sn) = (cosf(angle), sinf(angle));
    let p = |a: f32, b: f32| (x + a * cs - b * sn, y + a * sn + b * cs);
    let dim = c.mix(INK, 0.45).alpha(c.3);
    f.quad([p(-long * 0.35, 0.0), p(long * 0.1, -wide), p(long, 0.0), p(long * 0.1, wide)], [dim, dim, c, c]);
}

pub(crate) const ENDINGS: [[&str; 5]; 4] = [
    // Came to mend, and mended.
    ["YOU LIE DOWN WHERE THE TEAR BEGAN", "THE FIRST LIES DOWN BESIDE YOU", "THE LOOM STARTS UP AGAIN", "SHE HUMS WHILE SHE WORKS", "SOMETHING WARM IS SLEEPING IN THE CLOTH"],
    // Came to mend, and cut.
    ["YOU CAME ALL THIS WAY TO HELP", "THEN YOU SAW HOW WELL IT FIT YOUR HAND", "THE FIRST DOES NOT LOOK SURPRISED", "IT CAME HERE TO HELP ONCE TOO", "SOMEWHERE A LOOSE STITCH WAKES"],
    // Came to cut, and mended.
    ["YOU PUT THE BLADE DOWN", "IT TAKES A LONG TIME TO LET GO OF IT", "ONE BY ONE THE ECHOES CLOSE THEIR EYES", "NO ONE SAYS YOU ARE FORGIVEN", "BUT SOMEONE HAS KEPT YOUR PLACE"],
    // Came to cut, and cut.
    ["THE LAST THREAD MAKES NO SOUND", "THERE IS NO CLOTH. THERE IS NO OUTSIDE", "THERE IS A LIGHT, FAR OFF", "IT IS SMALL AND IT IS COMING CLOSER", "IT HAS YOUR EYES"],
];

pub(crate) const WORDS: [&str; 5] = ["MOVE", "DASH", "PULSE", "SNEAK", "PAUSE"];
const PRINT: f32 = 3.6;

fn wide(s: &str) -> f32 {
    s.chars().count() as f32 * PRINT * 3.1 - PRINT * 1.1
}

fn button_wide(cap: &str, word: &str) -> f32 {
    wide(cap).max(12.0) + 18.0 + 11.0 + wide(word)
}

/// A button and what it does, starting at `x`.
fn button(f: &mut Frame, cap: &str, word: &str, x: f32, y: f32, lit: bool, v: f32) {
    let c = if lit { GOLD } else { WHITE }.alpha(v);
    let st = Style { size: PRINT, weight: 1.1, color: c, fray: 0.0, time: 0.0 };
    let w = wide(cap).max(12.0) + 18.0;
    let (l, t, r, b) = (x, y - 8.0, x + w, y + PRINT * 4.0 + 8.0);
    f.blend(false);
    // A patch, tacked down at the corners.
    f.quad([(l, t), (r, t), (r, b), (l, b)], [c.alpha(v * if lit { 0.3 } else { 0.1 }); 4]);
    for (a, z) in [((l + 3.0, t), (r - 3.0, t)), ((r, t + 3.0), (r, b - 3.0)), ((r - 3.0, b), (l + 3.0, b)), ((l, b - 3.0), (l, t + 3.0))] {
        f.line(a, z, 0.9, 0.9, c, c);
    }
    text(f, cap, x + w / 2.0, y, &st);
    text(f, word, x + w + 11.0 + wide(word) / 2.0, y, &Style { color: c.alpha(v * if lit { 1.0 } else { 0.8 }), ..st });
}

impl Game {
    /// Faint things that show from afar. With the torch out, they don't.
    fn faint(&self, v: f32) -> f32 {
        if self.p.out { 0.0 } else { v }
    }

    /// Thread colour here. A cutter's cloth is always a little bloody.
    fn dye(&self) -> Color {
        let c = DYES[self.room * DYES.len() / rooms::ALL.len()];
        if self.cut { c.mix(ALARM, 0.42) } else { c }
    }

    /// Rebuild `self.frame` for the current state.
    pub fn draw(&mut self) {
        let mut f = core::mem::take(&mut self.frame);
        f.clear();
        let t = self.time;
        let shake = self.shake * (1.0 - self.save.calm.min(4) as f32 / 4.0);
        f.offset = (sinf(t * 91.0) * shake, cosf(t * 77.0) * shake);
        f.blend(false);
        let m = 60.0;
        f.quad([(-m, -m), (WIDTH + m, -m), (WIDTH + m, HEIGHT + m), (-m, HEIGHT + m)], [DARK; 4]);

        match self.scene {
            Scene::Title => self.draw_title(&mut f),
            Scene::Ending { mend, t } => self.draw_ending(&mut f, mend, t),
            _ => self.draw_room(&mut f),
        }

        f.offset = (0.0, 0.0);
        f.blend(false);
        let mut shade = self.fade * self.fade;
        if let Scene::Dying(t) = self.scene {
            shade = ((t - HALT - if self.cap > 0.0 { 0.8 } else { 1.7 }) / 0.7).clamp(0.0, 1.0);
        }
        if self.paused {
            shade = shade.max(0.78);
        }
        if shade > 0.0 {
            f.quad([(0.0, 0.0), (WIDTH, 0.0), (WIDTH, HEIGHT), (0.0, HEIGHT)], [DARK.alpha(shade); 4]);
        }
        if self.paused {
            let st = |size: f32, color: Color| Style { size, weight: size * 0.14, color, fray: 0.4, time: t };
            text(&mut f, self.say("HELD"), WIDTH / 2.0, 150.0, &st(16.0, WHITE));
            text(&mut f, self.say("DASH TO GO ON"), WIDTH / 2.0, 275.0, &st(6.0, GOLD));
            self.draw_controls(&mut f, 0.8);
            text(&mut f, self.say(if self.scene == Scene::Title { "PULSE TO LEAVE" } else { "PULSE TO LET GO. THIS LIFE WILL WAIT FOR YOU" }), WIDTH / 2.0, 325.0, &st(6.0, CORAL));
            self.draw_settings(&mut f);
        }
        self.frame = f;
    }

    /// Sound, shaking and rumble, each a row of stitches, and the language.
    fn draw_settings(&self, f: &mut Frame) {
        let s = &self.save;
        let rows = [("SOUND", 10 - s.hush.min(10), 10), ("SHAKING", 4 - s.calm.min(4), 4), ("RUMBLE", !s.numb as u8, 1), ("LANGUAGE", 0, 0)];
        for (i, (word, on, most)) in rows.into_iter().enumerate() {
            let y = 430.0 + i as f32 * 52.0;
            let here = i == self.row;
            let c = if here { GOLD } else { WHITE.alpha(0.55) };
            let st = Style { size: 5.0, weight: 1.2, color: c, fray: 0.2, time: self.time };
            text(f, self.say(word), 520.0, y, &st);
            if most == 0 {
                let name = crate::tongue::NAMES[self.tongue()];
                text(f, name, 640.0 + (name.chars().count() as f32 * 3.1 - 1.1) * st.size / 2.0, y, &st);
            }
            for k in 0..most {
                let x = 640.0 + k as f32 * 22.0;
                let lit = k < on;
                f.line((x, y + 16.0), (x + 12.0, y + 4.0), if lit { 3.0 } else { 1.0 }, if lit { 3.0 } else { 1.0 }, c.alpha(c.3 * if lit { 1.0 } else { 0.4 }), c.alpha(c.3 * if lit { 1.0 } else { 0.4 }));
            }
            if here {
                let x = 425.0 + sinf(self.time * 3.0) * 2.0;
                f.quad([(x, y + 3.0), (x + 7.0, y + 10.0), (x, y + 17.0), (x - 7.0, y + 10.0)], [GOLD; 4]);
            }
        }
    }

    fn draw_player(&self, f: &mut Frame) {
        let p = &self.p;
        let light = p.light / FULL;
        let lit = if p.out { 0.0 } else { p.ember };
        let body = INK.mix(CORAL.mix(GOLD, light * 0.7), 0.25 + 0.75 * lit).mix(WHITE, p.flash * 0.6);
        f.blend(true);
        for (i, w) in self.trail.windows(2).enumerate() {
            let k = |i: usize| 1.0 - i as f32 / (TRAIL - 1) as f32;
            let (a, b) = (k(i), k(i + 1));
            let c = |k: f32| CORAL.mix(body, k).alpha(k * k * 0.4);
            f.line(w[0], w[1], HALF * 0.8 * a, HALF * 0.8 * b, c(a), c(b));
        }
        f.glow(p.x, p.y, 46.0 + light * 26.0 + p.flash * 34.0, body.alpha((0.3 + light * 0.3) * lit));
        // Flicker while untouchable after a hit.
        let alpha = if p.safe > 0.0 && sinf(self.time * 48.0) > 0.2 { 0.35 } else { 1.0 };
        draw_body(
            f,
            &Body {
                x: p.x,
                y: p.y,
                dir: p.dir,
                stretch: p.stretch + sinf(self.time * 2.6) * 0.022,
                tilt: p.tilt,
                look: p.look,
                open: if p.blink < 0.0 || self.lying > 0.8 { 0.12 } else { 1.0 },
                half: HALF,
                edge: WHITE.mix(INK, 0.7 * (1.0 - lit)),
                fill: body,
                level: light,
                eyes: INK,
                alpha,
            },
        );
    }

    fn draw_sparks_and_waves(&self, f: &mut Frame) {
        f.blend(true);
        for w in &self.waves {
            let s = w.strength().min(1.0);
            let c = match w.voice {
                Voice::Own => GOLD.mix(WHITE, s),
                Voice::Echo => ECHO,
                Voice::First => ALARM,
            };
            if w.voice == Voice::Own && w.power > 1.0 && w.age < 0.22 {
                // How far the snap itself carries.
                f.ring(w.x, w.y, PULSE_REACH * (w.age / 0.1).min(1.0), 60.0, WHITE.alpha(0.5 * (1.0 - w.age / 0.22)));
            }
            if w.voice == Voice::First {
                f.ring(w.x, w.y, w.radius(), 26.0, c.alpha(0.35 + s * 0.6));
            } else {
                f.ring(w.x, w.y, w.radius(), 44.0, c.alpha(s * 0.45));
            }
        }
        for s in &self.sparks {
            let k = s.life / s.total;
            let tail = (s.x - s.vx * 0.06, s.y - s.vy * 0.06);
            f.line((s.x, s.y), tail, 1.7 * k + 0.5, 0.2, s.color.alpha(k), s.color.alpha(0.0));
        }
    }

    fn draw_room(&self, f: &mut Frame) {
        let def = rooms::lay(self.place);
        let p = &self.p;
        let t = self.time;
        f.blend(true);
        f.glow(p.x, p.y, self.sight() * 1.25, CORAL.mix(GOLD, 0.35).alpha((0.13 + p.flash * 0.08) * if p.out { 0.0 } else { p.ember }));
        if let Some(b) = &self.first {
            f.glow(b.x, b.y, 230.0, PALE.alpha(0.1 + b.flash * 0.15));
        }
        f.blend(false);
        self.grid.draw(f, |x, y| self.seen(x, y), self.dye());

        self.draw_holes(f);
        self.draw_walls(f);
        self.draw_wind(f);

        // Words are woven into the cloth. Only a touch brings them up.
        let life = self.cut as usize * 2 + (self.save.lives >= 5) as usize;
        let (wx, wy) = at(def.words_at);
        // The words are the room's own, however it is woven.
        let words = rooms::ALL[self.room].words[life];
        let words = self.say(if self.loud() || self.quiet() { rooms::overheard(self.room, self.loud()).unwrap_or(words) } else { words });
        let glow = self.lit[(def.words_at.1 as usize) * COLS + def.words_at.0 as usize];
        if glow > 0.03 && self.scene != Scene::Choice {
            // Longer lines wrap at the middle word.
            let long = |s: &str| s.chars().count();
            let split = long(words) > 16;
            let cut = if split {
                let mid = words.len() / 2;
                words.match_indices(' ').map(|(i, _)| i).min_by_key(|i| i.abs_diff(mid)).unwrap_or(words.len())
            } else {
                words.len()
            };
            // Linger, and sit on a darker patch so the weave doesn't fight them.
            let show = libm::sqrtf(glow);
            let half = (long(&words[..cut]).max(long(&words[cut..])) as f32 * 5.5 * 1.55) + 46.0;
            let wx = wx.clamp(half.min(WIDTH / 2.0), (WIDTH - half).max(WIDTH / 2.0));
            let (n, d) = (DARK.alpha(0.0), DARK.alpha(show * 0.88));
            for (x0, x1, c0, c1) in [
                (wx - half, wx - half + 40.0, n, d),
                (wx - half + 40.0, wx + half - 40.0, d, d),
                (wx + half - 40.0, wx + half, d, n),
            ] {
                f.quad([(x0, wy - 32.0), (x1, wy - 32.0), (x1, wy + 54.0), (x0, wy + 54.0)], [c0, c1, c1, c0]);
            }
            let st = Style { size: 5.5, weight: 1.2, color: WHITE.mix(GOLD, 0.25).alpha(show), fray: 0.5 + (1.0 - glow) * 2.5, time: t };
            text(f, &words[..cut], wx, wy - 18.0, &st);
            text(f, words[cut..].trim_start(), wx, wy + 18.0, &st);
        }

        for &plate in def.plate.iter().chain(&def.law.husk).chain(&def.law.mirror) {
            let (x, y) = at(plate);
            let pressed = self.pressed || (def.law.mirror.is_none() && self.held_down(plate));
            // The far seat glimmers, so you know there is one.
            let far = if def.law.mirror.is_some() { self.faint(0.45) } else { 0.0 };
            let v = self.seen(x, y).max(if pressed { 1.0 } else { far });
            let c = if pressed { GOLD } else { self.dye().mix(WHITE, 0.4) };
            for (r, w) in [(26.0, 1.6), (17.0, 1.1)] {
                let r = if pressed { r * 0.85 } else { r };
                let q = [(x, y - r), (x + r, y), (x, y + r), (x - r, y)];
                for i in 0..4 {
                    f.line(q[i], q[(i + 1) % 4], w, w, c.alpha(v), c.alpha(v));
                }
            }
        }
        if let Some(d) = def.door {
            let ((l, top), (r, b)) = (at((d.0, d.1)), at((d.0 + d.2, d.1 + d.3)));
            let v = self.seen((l + r) / 2.0, (top + b) / 2.0).max(self.seen(l, top + 40.0));
            // Laces draw back as the door opens, and creep in as time runs out.
            let gap = if def.hold > 0.0 { (self.door / def.hold).clamp(0.0, 1.0) } else { 0.0 };
            let v = v.max(gap.min(0.6));
            for i in 0..9 {
                let y = top + (i as f32 + 0.5) * (b - top) / 9.0;
                let reach = (r - l) * (1.0 - gap * 0.9);
                let from_left = i % 2 == 0;
                let (x0, x1) = if from_left { (l, l + reach) } else { (r, r - reach) };
                let c = CORAL.mix(GOLD, gap);
                f.line((x0, y), (x1, y + 6.0), 2.6, 1.4, c.alpha(v), c.alpha(v * 0.6));
            }
        }
        if let Some(n) = &def.nook {
            self.draw_nook(f, n);
        }
        if let Some((x, y)) = self.spool {
            let v = self.seen(x, y).max(self.faint(0.3));
            let y = y + sinf(t * 1.9) * 3.0;
            f.blend(true);
            f.glow(x, y, 60.0 + 8.0 * sinf(t * 2.6), CORAL.mix(GOLD, 0.4).alpha(v * 0.6));
            bobbin(f, x, y, 1.0, CORAL.mix(GOLD, 0.3).alpha(v));
        }
        if let (Some(e), true) = (def.exit, self.scene == Scene::Play) {
            let (x, y) = at(e);
            let v = self.seen(x, y).max(self.faint(0.05));
            self.seam(f, x, y, GOLD, v);
            // Laced shut while any knot holds.
            for i in 0..(self.knots.len() + self.irons.len()) * 4 + if self.maw.is_some() { 14 } else { 0 } {
                let a = i as f32 * 0.79 + 0.3;
                let (c, sn) = (cosf(a) * 46.0, sinf(a) * 46.0);
                let s = v.max(self.faint(0.3));
                f.line((x - c, y - sn), (x + c, y + sn), 2.4, 1.6, CORAL.alpha(s), GOLD.alpha(s));
            }
        }
        if self.scene == Scene::Choice {
            let a = (self.room_time - 0.8).clamp(0.0, 1.0);
            for (word, spot, c) in [("MEND", (10u8, 11u8), GOLD), ("CUT", (30, 11), ALARM)] {
                let (x, y) = at(spot);
                self.seam(f, x, y, c, a);
                text(f, self.say(word), x, y - 92.0, &Style { size: 8.0, weight: 1.5, color: c.alpha(a), fray: 0.6, time: t });
            }
        }

        if def.law.linked {
            for (i, &(x, y)) in self.tied.iter().enumerate() {
                let tied = |k: &(f32, f32)| self.knots.contains(k);
                if let Some(&(nx, ny)) = self.tied.get(i + 1) {
                    // Slack threads, so you can see who pulls on whom.
                    let mut last = (x, y);
                    for s in 1..=16 {
                        let k = s as f32 / 16.0;
                        let q = (x + (nx - x) * k, y + (ny - y) * k + 34.0 * k * (1.0 - k) * 4.0 * (0.6 + 0.4 * sinf(t * 0.9 + i as f32)));
                        let v = self.seen(q.0, q.1).max(self.faint(0.2));
                        f.line(last, q, 1.3, 1.3, GOLD.alpha(v * 0.6), GOLD.alpha(v * 0.6));
                        last = q;
                    }
                }
                if !tied(&(x, y)) {
                    // Undone, but still there to be turned over.
                    let v = self.seen(x, y).max(self.faint(0.25));
                    f.ring(x, y, 13.0, 3.0, WHITE.alpha(v * 0.6));
                }
            }
        }
        let total = def.knots.len();
        for (nth, &(x, y)) in self.knots.iter().enumerate() {
            let v = self.seen(x, y).max(self.faint(0.14 + 0.08 * sinf(t * 2.0 + x)));
            let sung = self.singing(nth);
            let v = v.max(sung);
            let near = length(x - p.x, y - p.y) < 135.0;
            let ripe = def.law.clock && self.struck_by_clock((x, y));
            if def.law.clock {
                // A small dial: it closes as the blade comes over.
                let c = if ripe { WHITE } else { BLADE.mix(INK, 0.2) };
                f.blend(false);
                for i in 0..12 {
                    let a = i as f32 * TAU / 12.0;
                    let (cs, sn, r) = (cosf(a), sinf(a), if ripe { 20.0 } else { 26.0 });
                    f.line((x + cs * r, y + sn * r), (x + cs * (r + 6.0), y + sn * (r + 6.0)), 1.6, 1.6, c.alpha(v), c.alpha(v));
                }
            }
            if sung > 0.0 {
                f.blend(true);
                f.glow(x, y, 90.0, WHITE.alpha(sung * 0.8));
            }
            let c = if sung > 0.0 || if def.law.clock { ripe } else { near } { WHITE } else { GOLD };
            f.blend(true);
            f.glow(x, y, 40.0, GOLD.alpha(v * 0.35));
            f.blend(false);
            // A tangle that never quite sits still.
            let point = |i: usize| {
                let a = i as f32 * 2.51;
                let r = 13.0 + 3.0 * sinf(t * 2.3 + i as f32 * 1.9);
                (x + cosf(a) * r, y + sinf(a) * r)
            };
            for i in 0..10 {
                f.line(point(i), point(i + 1), 1.4, 1.4, c.alpha(v), c.alpha(v));
            }
            if def.law.order && !def.law.song {
                // Beads: which one this is.
                let n = total - self.knots.len() + nth + 1;
                for i in 0..n {
                    let bx = x + (i as f32 - (n as f32 - 1.0) / 2.0) * 13.0;
                    let (by, r) = (y - 31.0, 4.2);
                    let v = v.max(self.faint(0.4));
                    f.quad([(bx, by - r), (bx + r, by), (bx, by + r), (bx - r, by)], [WHITE.alpha(v); 4]);
                }
            }
        }
        for &(x, y) in &self.irons {
            let v = self.seen(x, y).max(self.faint(0.22 + 0.08 * sinf(t * 1.3 + x)));
            f.blend(true);
            f.glow(x, y, 44.0, BLADE.alpha(v * 0.3));
            f.blend(false);
            // Barbed, and it does not move at all.
            for i in 0..6 {
                blade(f, x, y, i as f32 * TAU / 6.0 + 0.3, 21.0, 3.6, BLADE.alpha(v));
            }
            f.ring(x, y, 12.0, 4.0, BLADE.mix(INK, 0.3).alpha(v));
        }
        if let Some((x, y, left)) = self.husk {
            let v = (left / 1.5).min(1.0) * (0.55 + 0.15 * sinf(t * 6.0));
            f.blend(true);
            f.glow(x, y, 70.0, GOLD.alpha(v * 0.5));
            draw_body(f, &Body { x, y, dir: (1.0, 0.0), stretch: 0.0, tilt: 0.0, look: (0.0, 0.0), open: 0.1, half: HALF, edge: GOLD, fill: GOLD, level: left / crate::HUSK, eyes: WHITE, alpha: v });
        }
        if let Some(m) = &self.twin {
            let v = 0.6 + 0.4 * self.seen(m.x, m.y);
            let v = if self.p.out && !m.seated { 0.25 } else { v };
            let shut = m.seated;
            f.blend(true);
            f.glow(m.x, m.y, 70.0, PALE.alpha(v * 0.4));
            draw_body(f, &Body { x: m.x, y: m.y, dir: (1.0, 0.0), stretch: 0.0, tilt: -p.tilt, look: (-p.look.0, p.look.1), open: if shut { 0.1 } else if m.stun > 0.0 { 1.5 } else { 1.0 }, half: HALF, edge: PALE, fill: PALE.mix(INK, 0.5), level: p.light / FULL, eyes: WHITE, alpha: v });
        }

        for m in &self.motes {
            let v = self.seen(m.x, m.y).max(self.faint(0.16));
            let y = m.y + sinf(t * 2.4 + m.x) * 3.0;
            let r = 3.0 + m.light * 0.16;
            f.blend(true);
            f.glow(m.x, y, r * 6.0, GOLD.alpha(v * 0.5));
            f.blend(false);
            let q = [(m.x, y - r), (m.x + r, y), (m.x, y + r), (m.x - r, y)];
            f.quad(q, [WHITE.alpha(v); 4]);
        }

        self.draw_foes(f);

        // Blue is company. Red is not.
        let ghost = if self.cut { ECHO.mix(ALARM, 0.7) } else { ECHO };
        for e in self.echoes.iter().filter(|e| !e.gone) {
            let v = self.faint(0.22) + 0.4 * self.seen(e.x, e.y) + if e.dash > 0.0 { 0.3 } else { 0.0 };
            f.blend(true);
            f.glow(e.x, e.y, 58.0, ghost.alpha(v * 0.45));
            halo(f, e.x, e.y, t, self.cut, ghost.alpha(v));
            draw_body(
                f,
                &Body {
                    x: e.x,
                    y: e.y,
                    dir: (1.0, 0.0),
                    stretch: 0.0,
                    tilt: sinf(t * 3.0 + e.life as f32) * 0.08,
                    look: (0.0, 0.0),
                    open: 0.2,
                    half: HALF,
                    edge: ghost,
                    fill: ghost,
                    level: 0.35,
                    eyes: WHITE,
                    alpha: v,
                },
            );
        }

        for m in &self.mimics {
            let awake = m.wake > 0.0 || m.warn > 0.0;
            let v = self.faint(0.22) + 0.4 * self.seen(m.x, m.y) + if awake { 0.4 } else { 0.0 };
            let c = if m.stun > 0.0 { BLADE } else if awake { ALARM } else { ghost };
            let shudder = if m.warn > 0.0 { sinf(t * 90.0) * 4.0 } else { 0.0 };
            f.blend(true);
            f.glow(m.x, m.y, if awake { 80.0 } else { 58.0 }, c.alpha(v * 0.45));
            if !awake {
                halo(f, m.x, m.y, t, self.cut, c.alpha(v));
            }
            draw_body(
                f,
                &Body {
                    x: m.x + shudder,
                    y: m.y,
                    dir: (1.0, 0.0),
                    stretch: if awake { 0.12 } else { 0.0 },
                    tilt: sinf(t * 3.0 + m.home.0) * 0.08,
                    look: (0.0, 0.0),
                    // The only tell: the dead keep their eyes shut.
                    open: if awake { 1.5 } else { 0.75 },
                    half: HALF + if awake { 3.0 } else { 0.0 },
                    edge: c,
                    fill: c,
                    level: 0.35,
                    eyes: WHITE,
                    alpha: v.min(1.0),
                },
            );
        }

        for s in &self.shades {
            let (x, y, rushing) = s.at();
            let v = if s.t < 0.0 { 0.12 } else if rushing { 0.9 } else { 0.35 };
            let c = if rushing { ALARM } else { PALE.mix(INK, 0.3) };
            f.blend(true);
            f.glow(x, y, 70.0, c.alpha(v * 0.5));
            halo(f, x, y, t, true, c.alpha(v));
            draw_body(f, &Body { x, y, dir: (1.0, 0.0), stretch: if rushing { 0.3 } else { 0.0 }, tilt: 0.0, look: (0.0, 0.0), open: 0.12, half: 18.0, edge: c, fill: c, level: 0.3, eyes: WHITE, alpha: v });
        }
        if let Some(b) = &self.first {
            let (stretch, open, hot) = match b.mood {
                Mood::Drift(_) => (0.0, 1.0, 0.0),
                Mood::Wind(t, _) => (-0.3 + t * 0.4, 1.35, 1.0),
                Mood::Dash(_) => (0.55, 1.0, 0.6),
                Mood::Spent(_) => (-0.08 + sinf(t * 9.0) * 0.05, 0.12, 0.0),
            };
            let edge = PALE.mix(ALARM, hot).mix(WHITE, b.flash);
            f.blend(true);
            f.glow(b.x, b.y, 80.0 + hot * 40.0 + b.flash * 60.0, edge.alpha(0.5));
            if let Mood::Wind(left, kind) = b.mood {
                let k = 1.0 - left / 0.42;
                if kind == PULSED {
                    f.ring(b.x, b.y, 70.0 - 40.0 * k, 10.0, ALARM.alpha(k.clamp(0.0, 1.0)));
                } else {
                    let end = (b.x + b.dir.0 * 330.0, b.y + b.dir.1 * 330.0);
                    f.line((b.x, b.y), end, 3.0 * k.max(0.2), 0.4, ALARM.alpha(0.7), ALARM.alpha(0.0));
                }
            }
            draw_body(
                f,
                &Body {
                    x: b.x,
                    y: b.y,
                    dir: b.dir,
                    stretch,
                    tilt: 0.0,
                    look: (b.dir.0 * 0.8, b.dir.1 * 0.8),
                    open,
                    half: 20.0,
                    edge,
                    fill: PALE.mix(ALARM, hot * 0.6),
                    level: b.hp as f32 / FIRST_HP as f32,
                    eyes: if b.phase() > 0 { ALARM } else { INK },
                    alpha: 1.0,
                },
            );
        }

        self.draw_maw(f);
        self.draw_tide(f);
        match self.scene {
            Scene::Dying(t) if t < HALT => {
                self.draw_player(f);
                self.draw_killer(f, t / HALT);
            }
            Scene::Dying(_) => {}
            _ => self.draw_player(f),
        }
        self.draw_sparks_and_waves(f);
        self.draw_reading(f);
        if p.out && self.scene == Scene::Play {
            self.draw_watchers(f);
        }
        if self.scene == Scene::Play {
            self.draw_wick(f);
            if self.show_hands {
                self.draw_controls(f, 0.7);
            }
            if self.room == 0 {
                self.draw_lesson(f);
            }
            if self.can_lie() {
                self.draw_lie(f);
            }
        }
    }

    /// The world stopped: a ring closes on whatever did it.
    fn draw_killer(&self, f: &mut Frame, k: f32) {
        let Some(by) = self.killer else { return };
        let p = (self.p.x, self.p.y);
        let r = 44.0 + 260.0 * (1.0 - k) * (1.0 - k) * (1.0 - k);
        f.blend(true);
        f.glow(by.0, by.1, 150.0, ALARM.alpha(0.35));
        f.blend(false);
        f.ring(by.0, by.1, r, 7.0, ALARM);
        f.ring(by.0, by.1, r, 2.0, WHITE);
        if length(by.0 - p.0, by.1 - p.1) > 50.0 {
            f.line(by, p, 2.0, 0.6, ALARM.alpha(0.8), ALARM.alpha(0.3));
        }
    }

    /// On a mark: what it wants of you, and how far gone you are.
    fn draw_lie(&self, f: &mut Frame) {
        let (p, k) = (&self.p, (self.lying / crate::LIE).clamp(0.0, 1.0));
        let (cap, word) = (self.caps()[3], self.say("LIE DOWN"));
        let wide = button_wide(cap, word);
        let x = (p.x - wide / 2.0).clamp(24.0, WIDTH - 24.0 - wide);
        let y = if p.y < 120.0 { p.y + 48.0 } else { p.y - 70.0 };
        f.blend(false);
        f.quad([(x - 12.0, y - 14.0), (x + wide + 12.0, y - 14.0), (x + wide + 12.0, y + 29.0), (x - 12.0, y + 29.0)], [DARK.alpha(0.75); 4]);
        button(f, cap, word, x, y, k > 0.0, 0.85);
        if k > 0.0 {
            f.ring(p.x, p.y, 70.0 - 44.0 * k, 4.0, ECHO.alpha(0.3 + 0.7 * k));
        }
    }

    /// A corner laced shut, and the two places to be.
    fn draw_nook(&self, f: &mut Frame, n: &rooms::Nook) {
        let t = self.time;
        let ghost = if self.cut { ECHO.mix(ALARM, 0.7) } else { ECHO };
        let (x, y) = at(n.heart());
        if !self.unlaced {
            for (i, &seat) in n.seats.iter().enumerate() {
                let (x, y) = at(seat);
                let v = if self.sat[i] { 1.0 } else { self.seen(x, y).max(self.faint(0.2 + 0.05 * sinf(t * 1.6 + i as f32 * 3.1))) };
                let c = if self.sat[i] { WHITE } else { ghost.mix(WHITE, 0.25) }.alpha(v);
                // The outline of one of you, lying with its eyes shut.
                let q = [(x - 19.0, y - 19.0), (x + 19.0, y - 19.0), (x + 19.0, y + 19.0), (x - 19.0, y + 19.0)];
                for k in 0..4 {
                    let (a, b) = (q[k], q[(k + 1) % 4]);
                    let on = |k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                    f.line(on(0.04), on(0.4), 1.6, 1.6, c, c);
                    f.line(on(0.6), on(0.96), 1.6, 1.6, c, c);
                }
                for side in [-1.0, 1.0] {
                    f.line((x + side * 7.0 - 4.0, y - 2.0), (x + side * 7.0 + 4.0, y - 2.0), 1.6, 1.6, c, c);
                }
            }
            let l = n.laces();
            let ((l, top), (r, b)) = (at((l.0, l.1)), at((l.0 + l.2, l.1 + l.3)));
            // Drawn tighter where one of the two is already here.
            let half = if self.sat[0] || self.sat[1] { 1.0 } else { 0.0 };
            let v = self.seen(if n.left { r + 20.0 } else { l - 20.0 }, (top + b) / 2.0).max(self.faint(0.2)).max(half * 0.8);
            let c = ghost.mix(WHITE, 0.2 + half * 0.5).alpha(v);
            for i in 0..5 {
                let (y0, y1) = (top + i as f32 * (b - top) / 5.0, top + (i as f32 + 1.0) * (b - top) / 5.0);
                f.line((l + 3.0, y0), (r - 3.0, y1), 2.2, 1.4, c, c);
                f.line((r - 3.0, y0), (l + 3.0, y1), 2.2, 1.4, c, c);
            }
        }
        // A folded scrap, lit from inside.
        let found = self.save.scraps >> n.scrap & 1 == 1;
        let v = self.seen(x, y).max(if self.unlaced { 0.6 } else { self.faint(0.25) });
        let y = y + sinf(t * 1.4) * 2.0;
        f.blend(true);
        f.glow(x, y, 56.0, if found { WHITE } else { ghost }.alpha(v * 0.4));
        f.blend(false);
        f.quad([(x - 10.0, y - 12.0), (x + 8.0, y - 14.0), (x + 11.0, y + 11.0), (x - 8.0, y + 13.0)], [WHITE.alpha(v), WHITE.mix(ghost, 0.3).alpha(v), WHITE.mix(ghost, 0.5).alpha(v), WHITE.alpha(v)]);
        for i in 0..3 {
            let h = y - 6.0 + i as f32 * 6.0;
            f.line((x - 5.0, h), (x + 6.0, h - 1.0), 0.9, 0.9, INK.alpha(v), INK.alpha(v));
        }
    }

    /// What was kept in the corner, across the middle of everything.
    fn draw_reading(&self, f: &mut Frame) {
        let Some((n, t)) = self.reading else { return };
        let out = ((READ - t) / 1.0).clamp(0.0, 1.0);
        f.blend(false);
        let d = DARK.alpha(0.9 * out * (t / 0.5).min(1.0));
        let e = d.alpha(0.0);
        for (y0, y1, a, b) in [(225.0, 265.0, e, d), (265.0, 455.0, d, d), (455.0, 495.0, d, e)] {
            f.quad([(0.0, y0), (WIDTH, y0), (WIDTH, y1), (0.0, y1)], [a, a, b, b]);
        }
        for (i, line) in rooms::SCRAPS[n].iter().enumerate() {
            let a = ((t - 0.3 - i as f32 * 1.3) / 0.8).clamp(0.0, 1.0) * out;
            if a > 0.0 {
                let c = if i == 2 { GOLD } else { WHITE };
                text(f, self.say(line), WIDTH / 2.0, 285.0 + i as f32 * 60.0, &Style { size: 7.0, weight: 1.3, color: c.alpha(a), fray: 0.3 + (1.0 - a) * 5.0, time: self.time });
            }
        }
    }

    /// Where there is no cloth, or soon won't be.
    fn draw_holes(&self, f: &mut Frame) {
        let gone = |c: i32, r: i32| {
            if c < 0 || r < 0 || c >= COLS as i32 || r >= ROWS as i32 {
                return true;
            }
            let i = r as usize * COLS + c as usize;
            self.solid[i] || self.gap[i] || self.fray[i] > FRAY
        };
        let void = Color::rgb(2, 1, 6);
        for i in 0..COLS * ROWS {
            let (gap, fray) = (self.gap[i], self.fray[i]);
            if !gap && fray <= 0.0 {
                continue;
            }
            let (col, row) = ((i % COLS) as i32, (i / COLS) as i32);
            let (l, t) = (col as f32 * TILE, row as f32 * TILE + TOP);
            let (r, b) = (l + TILE, t + TILE);
            let mid = (l + TILE / 2.0, t + TILE / 2.0);
            let v = self.seen(mid.0, mid.1);
            if !gap && fray <= FRAY {
                // Going.
                let k = fray / FRAY;
                f.quad([(l, t), (r, t), (r, b), (l, b)], [CORAL.alpha(0.3 * k * v.max(0.3)); 4]);
                continue;
            }
            let shut = if gap { 1.0 } else { ((KNIT - fray) / 0.8).clamp(0.0, 1.0) };
            f.quad([(l, t), (r + 0.5, t), (r + 0.5, b + 0.5), (l, b + 0.5)], [void.alpha(0.96 * shut); 4]);
            if !gone(col, row - 1) {
                // The far side of the drop: cloth hanging down into nothing.
                let k = v.max(self.faint(0.25)) * shut;
                let (hi, lo) = (self.dye().mix(INK, 0.45).alpha(k), void.alpha(0.0));
                f.quad([(l, t), (r + 0.5, t), (r + 0.5, t + 26.0), (l, t + 26.0)], [hi, hi, lo, lo]);
                for i in 0..4 {
                    let x = l + 4.0 + i as f32 * 8.0;
                    let long = 17.0 + 11.0 * sinf(x * 1.3 + row as f32);
                    let sway = sinf(self.time * 1.6 + x * 0.2) * 3.0;
                    f.line((x, t), (x + sway, t + long), 1.3, 0.4, self.dye().alpha(k), self.dye().alpha(0.0));
                }
            }
            for (dx, dy, a, z) in [(0, -1, (l, t), (r, t)), (0, 1, (l, b), (r, b)), (-1, 0, (l, t), (l, b)), (1, 0, (r, t), (r, b))] {
                if gone(col + dx, row + dy) {
                    continue;
                }
                let c = CORAL.mix(self.dye(), 0.35);
                let v = v.max(self.faint(0.3)) * shut;
                f.line(a, z, 2.2, 2.2, c.alpha(v), c.alpha(v));
                // Loose ends, stirring over nothing.
                for k in 0..3 {
                    let k = (k as f32 + 0.5) / 3.0;
                    let from = (a.0 + (z.0 - a.0) * k, a.1 + (z.1 - a.1) * k);
                    let long = 9.0 + 5.0 * sinf(from.0 * 1.7 + from.1 * 2.3);
                    let sway = sinf(self.time * 2.0 + from.0 * 0.3 + from.1 * 0.2) * 4.0;
                    let to = (from.0 - dx as f32 * long + dy as f32 * sway, from.1 - dy as f32 * long + dx as f32 * sway);
                    f.line(from, to, 1.2, 0.3, c.alpha(v), c.alpha(0.0));
                }
            }
        }
    }

    /// Lint, going where you are being pulled.
    fn draw_wind(&self, f: &mut Frame) {
        let w = self.wind();
        if self.law().drift == 0.0 {
            return;
        }
        let c = self.dye().mix(WHITE, 0.5);
        for i in 0..70 {
            let s = i as f32;
            let near = 0.7 + 0.6 * sinf(s * 1.3).abs();
            let wrap = |v: f32, m: f32| v - libm::floorf(v / m) * m;
            let x = wrap(s * 197.3 + self.blown.0 * near * 2.0, WIDTH);
            let y = wrap(s * 131.9 + self.blown.1 * near * 2.0, HEIGHT);
            let v = self.seen(x, y).max(self.faint(0.22));
            f.line((x, y), (x - w.0 * 0.22 * near - 2.0, y - w.1 * 0.22 * near), 1.3, 0.3, c.alpha(v), c.alpha(0.0));
        }
    }

    /// The dark that is coming.
    fn draw_tide(&self, f: &mut Frame) {
        let edge = self.tide();
        if edge < -90.0 {
            return;
        }
        let t = self.time;
        let at = |i: usize| {
            let y = i as f32 * HEIGHT / 45.0;
            (edge + sinf(y * 0.031 + t * 2.3) * 15.0 + sinf(y * 0.083 - t * 3.7) * 9.0, y)
        };
        let void = Color::rgb(2, 1, 6);
        f.blend(false);
        for i in 0..45 {
            let (a, b) = (at(i), at(i + 1));
            f.quad([(-60.0, a.1), a, b, (-60.0, b.1)], [void.alpha(0.97); 4]);
            f.quad([a, (a.0 + 46.0, a.1), (b.0 + 46.0, b.1), b], [void.alpha(0.8), void.alpha(0.0), void.alpha(0.0), void.alpha(0.8)]);
            f.line(a, b, 1.6, 1.6, ALARM.alpha(0.8), ALARM.alpha(0.8));
            // It reaches.
            let long = 26.0 + 30.0 * (0.5 + 0.5 * sinf(t * 3.1 + i as f32 * 1.9));
            f.line(a, (a.0 + long, a.1 + sinf(t * 2.0 + i as f32) * 10.0), 1.8, 0.2, ALARM.alpha(0.7), ALARM.alpha(0.0));
        }
        for i in 0..9 {
            // Things in it, keeping up.
            let s = i as f32;
            let (x, y) = (edge - 40.0 - 26.0 * sinf(s * 5.1).abs(), 50.0 + s * 76.0 + sinf(t * 0.9 + s) * 18.0);
            if sinf(t * (1.1 + s * 0.17) + s * 3.0) < 0.93 {
                for side in [-1.0, 1.0] {
                    let x = x + side * 8.0;
                    f.quad([(x - 5.0, y), (x, y - 3.4), (x + 5.0, y), (x, y + 3.4)], [ALARM.alpha(0.85); 4]);
                }
            }
        }
    }

    /// The great shears, and what they have done to the cloth.
    fn draw_maw(&self, f: &mut Frame) {
        let t = self.time;
        for s in &self.scars {
            let v = ((SCAR - s.age) / 1.2).clamp(0.0, 1.0);
            let ((dx, dy), long) = crate::toward(s.a, s.b);
            f.blend(false);
            f.line(s.a, s.b, 11.0 * v, 11.0 * v, Color::rgb(2, 1, 6).alpha(v), Color::rgb(2, 1, 6).alpha(v));
            for side in [-1.0, 1.0] {
                let off = |p: (f32, f32), w: f32| (p.0 - dy * side * w, p.1 + dx * side * w);
                f.line(off(s.a, 11.0 * v), off(s.b, 11.0 * v), 1.4, 1.4, ALARM.alpha(v), ALARM.alpha(v));
                for i in 0..(long / 24.0) as usize {
                    let d = i as f32 * 24.0 + 8.0;
                    let p = (s.a.0 + dx * d, s.a.1 + dy * d);
                    f.line(off(p, 11.0 * v), off(p, 2.0 + sinf(t * 3.0 + d) * 3.0), 1.1, 0.3, CORAL.alpha(v), CORAL.alpha(0.0));
                }
            }
        }
        let Some(m) = &self.maw else { return };
        let angle = libm::atan2f(m.dir.1, m.dir.0);
        let (open, c) = match m.hunt {
            Hunt::Hover(_) => (0.3 + 0.14 * sinf(t * 3.0), BLADE),
            Hunt::Aim(t) => (0.95 - t * 0.5, ALARM.mix(WHITE, 0.2)),
            Hunt::Cut(_) => (0.05, WHITE),
            Hunt::Stuck(_) => (0.08 + 0.03 * sinf(t * 60.0), BLADE.mix(INK, 0.3)),
        };
        let c = c.mix(WHITE, m.flash);
        f.blend(true);
        f.glow(m.x, m.y, 210.0, c.alpha(0.22 + m.flash * 0.3));
        f.blend(false);
        if let Hunt::Aim(left) = m.hunt {
            // Where the cut will fall. It settles, then it comes.
            let (w, a) = if left < 0.2 { (3.0, 0.95) } else { (1.0, 0.45) };
            let end = (m.x + m.dir.0 * 1500.0, m.y + m.dir.1 * 1500.0);
            f.line((m.x, m.y), end, w, w, ALARM.alpha(a), ALARM.alpha(a * 0.5));
        }
        for side in [-1.0, 1.0] {
            blade(f, m.x, m.y, angle + side * open, 118.0, 15.0, c);
            let a = angle + core::f32::consts::PI - side * (open * 0.6 + 0.32);
            let (x, y) = (m.x + cosf(a) * 62.0, m.y + sinf(a) * 62.0);
            f.line((m.x, m.y), (x, y), 6.0, 4.0, c, c);
            f.ring(x, y, 27.0, 9.0, c);
            f.ring(x, y, 27.0, 4.0, c);
        }
        // The pin. One stitch gone for every time you found it.
        let stuck = matches!(m.hunt, Hunt::Stuck(_));
        let pin = if stuck { GOLD } else { INK };
        f.blend(true);
        f.glow(m.x, m.y, if stuck { 62.0 + 14.0 * sinf(t * 14.0) } else { 0.1 }, GOLD.alpha(if stuck { 0.9 } else { 0.0 }));
        f.blend(false);
        for i in 0..m.hp {
            let a = i as f32 * TAU / m.hp as f32 + t * 0.8;
            f.line((m.x, m.y), (m.x + cosf(a) * 15.0, m.y + sinf(a) * 15.0), 3.0, 3.0, pin, pin);
        }
    }

    /// Eyes, opening one pair at a time, closing in. A spark makes them flinch.
    fn draw_watchers(&self, f: &mut Frame) {
        let (p, t) = (&self.p, self.time);
        let k = (p.dread / REACHED).clamp(0.0, 1.0);
        f.blend(false);
        for i in 0..11 {
            let s = i as f32;
            let show = ((k * 1.15 - 0.08 - s * 0.055) * 7.0).clamp(0.0, 1.0);
            // Long stares, quick blinks, each to its own clock.
            let blink = sinf(t * (0.9 + s * 0.13) + s * 4.1);
            if show <= 0.0 || blink > 0.96 {
                continue;
            }
            let a = s * 2.4 + sinf(t * 0.21 + s) * 0.3;
            let d = 330.0 - 275.0 * k + sinf(s * 5.7) * 55.0 * (1.0 - k) + p.flash * 60.0;
            let (x, y) = ((p.x + cosf(a) * d).clamp(30.0, WIDTH - 30.0), (p.y + sinf(a) * d * 0.8).clamp(24.0, HEIGHT - 40.0));
            let c = WHITE.mix(ALARM, k * k).alpha(show * (0.35 + 0.6 * k) * (1.0 - p.flash * 0.7));
            let size = 2.4 + 2.6 * k + sinf(s * 3.3) * 0.7;
            for side in [-1.0, 1.0] {
                let ex = x + side * size * 2.6;
                let q = [(ex - size * 1.5, y), (ex, y - size), (ex + size * 1.5, y), (ex, y + size)];
                f.quad(q, [c; 4]);
                let (dx, dy) = ((p.x - ex) / d.max(1.0) * size * 0.5, (p.y - y) / d.max(1.0) * size * 0.4);
                let w = size * 0.38;
                f.quad([(ex + dx - w, y + dy - w), (ex + dx + w, y + dy - w), (ex + dx + w, y + dy + w), (ex + dx - w, y + dy + w)], [DARK.alpha(c.3); 4]);
            }
        }
    }

    /// Your light as a thread, burning from the right.
    fn draw_wick(&self, f: &mut Frame) {
        let (p, t) = (&self.p, self.time);
        let (full, y) = (380.0, HEIGHT - 17.0);
        let left = WIDTH / 2.0 - full / 2.0;
        let at = |k: f32| {
            let x = left + full * k;
            (x, y + sinf(x * 0.045 + t * 1.5) * 2.2)
        };
        let light = (p.light / FULL).clamp(0.0, 1.0);
        let ember = if p.out { 0.0 } else { p.ember };
        let hot = GOLD.mix(CORAL, 1.0 - light).mix(WHITE, p.flash * 0.5);
        const N: usize = 38;
        f.blend(false);
        for i in 0..N {
            let (a, b) = (i as f32 / N as f32, (i as f32 + 1.0) / N as f32);
            if a >= self.cap / FULL - 0.001 {
                // Gone for good. The piece just lost drops away.
                if self.lost > 0.0 && a < (self.cap + QUARTER) / FULL {
                    let k = 1.0 - (self.lost / 1.8).min(1.0);
                    let down = |p: (f32, f32)| (p.0 + 14.0 * k, p.1 - 26.0 * sinf(k * 3.1) + 60.0 * k * k);
                    let c = CORAL.alpha(1.0 - k);
                    f.line(down(at(a)), down(at(b)), 2.4, 2.4, c, c);
                }
                continue;
            }
            if a >= light {
                f.line(at(a), at(b), 0.7, 0.7, WHITE.alpha(0.12), WHITE.alpha(0.12));
                continue;
            }
            // The last stretch is what the next pulse will take.
            let spend = b > light - PULSE_COST / FULL;
            let c = if spend { hot.mix(WHITE, 0.45) } else { hot };
            let c = c.alpha(0.25 + 0.65 * ember);
            f.line(at(a), at(b.min(light)), 2.4, 2.4, c, c);
        }
        for i in 0..self.spare {
            // Spools in hand. The next fall takes one of these instead.
            bobbin(f, left + full + 34.0 + i as f32 * 26.0, y, 0.75, CORAL.mix(GOLD, 0.3));
        }
        // The end this life has been cut to.
        if self.cap < FULL {
            let end = at(self.cap / FULL);
            for (k, (dx, dy)) in [(9.0, -7.0), (12.0, -1.0), (8.0, 6.0)].into_iter().enumerate() {
                let sway = sinf(t * 2.0 + k as f32 * 2.1) * 1.5;
                f.line(end, (end.0 + dx, end.1 + dy + sway), 1.0, 0.5, CORAL.alpha(0.8), CORAL.alpha(0.2));
            }
        }
        if p.out {
            // How close the spark is to catching.
            let tip = at(light);
            let shiver = sinf(t * 31.0) * 2.0 * p.heat;
            f.blend(true);
            f.glow(tip.0 + shiver, tip.1, 6.0 + 24.0 * p.heat, CORAL.alpha(p.heat * 0.8));
        } else {
            let tip = at(light);
            let flick = 1.0 + sinf(t * 23.0) * 0.12 + sinf(t * 37.0) * 0.1;
            f.blend(true);
            f.glow(tip.0, tip.1, 24.0 * flick * (0.3 + 0.7 * ember), hot.alpha(0.9 * ember));
        }
    }

    /// A tear in the cloth: the way on.
    fn seam(&self, f: &mut Frame, x: f32, y: f32, c: Color, v: f32) {
        let beat = 0.8 + 0.2 * sinf(self.time * 2.2);
        f.blend(true);
        f.glow(x, y, 74.0 * beat, c.alpha(v * 0.5));
        f.blend(false);
        let w = 9.0 * beat;
        let q = [(x, y - 40.0), (x + w, y), (x, y + 40.0), (x - w, y)];
        f.quad(q, [c.alpha(v), WHITE.alpha(v), c.alpha(v), WHITE.alpha(v)]);
        for i in -2..=2 {
            let (sy, r) = (y + i as f32 * 14.0, 17.0 - (i as f32).abs() * 3.0);
            f.line((x - r, sy - 3.0), (x + r, sy + 3.0), 1.0, 1.0, c.alpha(v * 0.8), c.alpha(v * 0.8));
        }
    }

    fn draw_walls(&self, f: &mut Frame) {
        let solid = |c: i32, r: i32| {
            c < 0 || r < 0 || c >= COLS as i32 || r >= ROWS as i32 || self.solid[r as usize * COLS + c as usize]
        };
        for row in 0..ROWS as i32 {
            for col in 0..COLS as i32 {
                if !solid(col, row) {
                    continue;
                }
                let (l, t) = (col as f32 * TILE, row as f32 * TILE + TOP);
                let (r, b) = (l + TILE, t + TILE);
                // Overlap a touch so no hairline shows between tiles.
                let shade = |x: f32, y: f32| DARK.mix(FOLD, self.seen(x, y));
                f.quad(
                    [(l, t), (r + 0.5, t), (r + 0.5, b + 0.5), (l, b + 0.5)],
                    [shade(l, t), shade(r, t), shade(r, b), shade(l, b)],
                );
            }
        }
        for row in 0..ROWS as i32 {
            for col in 0..COLS as i32 {
                if !solid(col, row) {
                    continue;
                }
                let (l, t) = (col as f32 * TILE, row as f32 * TILE + TOP);
                let (r, b) = (l + TILE, t + TILE);
                let edges = [
                    (0, -1, (l, t), (r, t)),
                    (0, 1, (l, b), (r, b)),
                    (-1, 0, (l, t), (l, b)),
                    (1, 0, (r, t), (r, b)),
                ];
                for (dx, dy, a, z) in edges {
                    if solid(col + dx, row + dy) {
                        continue;
                    }
                    let mid = ((a.0 + z.0) / 2.0 + dx as f32 * 4.0, (a.1 + z.1) / 2.0 + dy as f32 * 4.0);
                    let v = self.seen(mid.0, mid.1);
                    if v < 0.02 {
                        continue;
                    }
                    // Two stitches per tile.
                    let c = self.dye().mix(WHITE, 0.15 + v * v * 0.4).alpha(v);
                    let on = |k: f32| (a.0 + (z.0 - a.0) * k, a.1 + (z.1 - a.1) * k);
                    f.line(on(0.06), on(0.42), 1.7, 1.7, c, c);
                    f.line(on(0.58), on(0.94), 1.7, 1.7, c, c);
                }
            }
        }
    }

    fn draw_foes(&self, f: &mut Frame) {
        let t = self.time;
        for s in &self.shears {
            let v = self.seen(s.x, s.y).max(self.faint(0.1));
            f.line(s.a, s.b, 0.7, 0.7, BLADE.alpha(self.seen(s.a.0, s.a.1) * 0.35), BLADE.alpha(self.seen(s.b.0, s.b.1) * 0.35));
            f.blend(true);
            f.glow(s.x, s.y, 60.0, BLADE.alpha(v * 0.3));
            f.blend(false);
            for i in 0..4 {
                blade(f, s.x, s.y, t * 11.0 + i as f32 * TAU / 4.0, 31.0, 6.5, BLADE.mix(WHITE, 0.4).alpha(v));
            }
        }
        for s in &self.stalkers {
            let (x, y) = s.at();
            let hot = s.alert > 0.0;
            let v = self.seen(x, y).max(self.faint(if hot { 0.6 } else { 0.16 }));
            let c = if hot { ALARM.mix(WHITE, 0.25) } else { BLADE };
            for (a, b) in [(s.a, (x, y)), ((x, y), s.b)] {
                f.line(a, b, 1.0, 1.0, c.alpha(self.seen(a.0, a.1).max(self.faint(0.06)) * 0.4), c.alpha(self.seen(b.0, b.1).max(self.faint(0.06)) * 0.4));
            }
            f.blend(true);
            f.glow(x, y, 66.0, c.alpha(v * 0.4));
            f.blend(false);
            // Three teeth, leaning the way it runs.
            for i in 0..3 {
                blade(f, x, y, t * if hot { 17.0 } else { 5.0 } + i as f32 * TAU / 3.0, 35.0, 8.0, c.alpha(v));
            }
        }
        for j in &self.jaws {
            let (open, c, least) = match j.bite {
                Bite::Open => (0.95 + sinf(t * 1.6 + j.x) * 0.06, BLADE, 0.14),
                Bite::Wind(t) => (0.95 + (0.26 - t) * 1.6, ALARM, 0.7),
                Bite::Snap(_) => (0.03, WHITE, 1.0),
                Bite::Shut(t) => (0.03 + (0.5 - t).max(0.0) * 1.6, BLADE.mix(INK, 0.35), 0.35),
            };
            let v = self.seen(j.x, j.y).max(self.faint(least));
            for up in [-1.0, 1.0] {
                // Two jaws facing, hinged at either side of the way through.
                let hinge = j.y + up * JAW * open;
                f.line((j.x - 13.0, hinge), (j.x + 13.0, hinge), 3.2, 3.2, c.alpha(v), c.alpha(v));
                for i in -1..=1 {
                    blade(f, j.x + i as f32 * 11.0, hinge, -up * TAU / 4.0, 26.0, 5.0, c.alpha(v));
                }
            }
        }
        for b in &self.hands {
            let tip = (b.x + cosf(b.angle) * b.reach, b.y + sinf(b.angle) * b.reach);
            let v = self.seen(b.x + (tip.0 - b.x) * 0.6, b.y + (tip.1 - b.y) * 0.6).max(self.faint(0.3));
            f.blend(true);
            f.glow(tip.0, tip.1, 50.0, BLADE.alpha(v * 0.35));
            f.blend(false);
            blade(f, b.x, b.y, b.angle, b.reach, 11.0, BLADE.mix(WHITE, 0.3).alpha(v));
            f.ring(b.x, b.y, 15.0, 5.0, BLADE.alpha(v));
        }
        for n in &self.needles {
            let aiming = n.aim > 0.0;
            let v = self.seen(n.x, n.y).max(if aiming { 0.75 } else { 0.0 });
            let c = if aiming { ALARM } else { BLADE };
            if aiming {
                let (cs, sn) = (cosf(n.angle), sinf(n.angle));
                let k = 1.0 - n.aim / 0.62;
                f.line((n.x, n.y), (n.x + cs * 900.0, n.y + sn * 900.0), 1.4 * k, 1.4 * k, ALARM.alpha(0.55 * k), ALARM.alpha(0.0));
            }
            blade(f, n.x, n.y, n.angle, 30.0, 5.5, c.alpha(v));
            for i in 0..3 {
                blade(f, n.x, n.y, 0.5 + i as f32 * TAU / 3.0, 13.0, 4.5, c.mix(INK, 0.3).alpha(v));
            }
        }
        for m in &self.moths {
            let v = self.seen(m.x, m.y).max(self.faint(0.1));
            let flap = 0.55 + 0.45 * sinf(t * 17.0 + m.home.0);
            let c = WHITE.mix(GOLD, 0.5).mix(BLADE, 0.4);
            for side in [-1.0, 1.0] {
                let w = 19.0 * flap * side;
                let q = [(m.x, m.y - 3.0), (m.x + w, m.y - 15.0), (m.x + w * 0.85, m.y + 9.0), (m.x, m.y + 5.0)];
                f.quad(q, [c.alpha(v), c.alpha(v * 0.35), c.alpha(v * 0.3), c.alpha(v)]);
            }
            f.line((m.x, m.y - 7.0), (m.x, m.y + 9.0), 2.0, 1.0, INK.mix(c, 0.5).alpha(v), INK.mix(c, 0.5).alpha(v));
        }
        for s in &self.shots {
            let back = (s.x - s.vx * 0.09, s.y - s.vy * 0.09);
            f.line((s.x, s.y), back, 2.6, 0.3, WHITE, ALARM.alpha(0.0));
        }
        for s in &self.snips {
            let stunned = s.stun > 0.0;
            let hunting = s.alert > 0.0 && !stunned;
            let v = self.seen(s.x, s.y).max(if hunting || stunned { 0.4 } else { 0.0 });
            if v < 0.02 {
                continue;
            }
            let c = if hunting { ALARM.mix(WHITE, 0.25) } else { BLADE };
            let open = if stunned { 1.25 } else if s.lunge > 0.22 { 0.95 } else { 0.16 } + (0.5 + 0.5 * sinf(s.chop)) * if hunting { 0.6 } else { 0.2 };
            if hunting {
                f.blend(true);
                f.glow(s.x, s.y, 54.0, ALARM.alpha(0.35 * v));
                f.blend(false);
            }
            for side in [-1.0, 1.0] {
                blade(f, s.x, s.y, s.angle + side * open, 30.0, 6.0, c.alpha(v));
                // Finger loops trailing behind.
                let a = s.angle + 3.14 - side * (open + 0.25);
                let (x, y) = (s.x + cosf(a) * 17.0, s.y + sinf(a) * 17.0);
                f.ring(x, y, 7.0, 2.6, c.alpha(v));
            }
        }
    }

    fn draw_title(&self, f: &mut Frame) {
        let t = self.time;
        f.blend(true);
        f.glow(self.p.x, self.p.y, 420.0, CORAL.alpha(0.12));
        f.blend(false);
        self.grid.draw(f, |x, y| self.seen(x, y).max(0.12), THREAD);
        let fray = 1.4 + sinf(t * 0.7) * 0.8;
        let big = |color: Color, weight: f32, fray: f32| Style { size: 34.0, weight, color, fray, time: t };
        f.blend(true);
        text(f, "SELVAGE", WIDTH / 2.0, 130.0, &big(CORAL.alpha(0.16), 11.0, fray));
        f.blend(false);
        text(f, "SELVAGE", WIDTH / 2.0, 130.0, &big(WHITE, 3.4, fray));
        // A loose thread runs from the last letter down to you.
        let from = (1006.0 + sinf(t * 1.1) * 4.0, 266.0);
        let mut last = from;
        for i in 1..=26 {
            let k = i as f32 / 26.0;
            let sway = sinf(k * 7.0 + t * 1.6) * 46.0 * k * (1.0 - k) * 4.0;
            let q = (from.0 + (self.p.x - from.0) * k + sway, from.1 + (self.p.y - from.1) * k * (0.6 + 0.4 * k));
            f.line(last, q, 1.3, 1.3, WHITE.mix(CORAL, k), WHITE.mix(CORAL, k));
            last = q;
        }
        // Two ways in. Walk to one.
        for (word, spot, c) in [("MEND", MEND_AT, GOLD), ("CUT", CUT_AT, ALARM)] {
            let d = length(self.p.x - spot.0, self.p.y - spot.1);
            let v = 0.55 + 0.45 * (1.0 - d / 330.0).clamp(0.0, 1.0);
            self.seam(f, spot.0, spot.1, c, v);
            let st = Style { size: 7.5, weight: 1.5, color: c.alpha(v), fray: if word == "CUT" { 1.6 } else { 0.3 }, time: t };
            text(f, self.say(word), spot.0, spot.1 + 66.0, &st);
        }

        if let Some(r) = &self.save.run {
            // A life put down. It has kept your place.
            let c = if r.cut { ALARM } else { GOLD }.mix(WHITE, 0.45);
            let d = length(self.p.x - ON_AT.0, self.p.y - ON_AT.1);
            let v = 0.6 + 0.4 * (1.0 - d / 330.0).clamp(0.0, 1.0);
            self.seam(f, ON_AT.0, ON_AT.1, c, v);
            let st = Style { size: 6.0, weight: 1.3, color: c.alpha(v), fray: 0.3, time: t };
            for (word, side) in [("GO", -1.0), ("ON", 1.0)] {
                let word = self.say(word);
                let half = (word.chars().count() as f32 * 3.1 - 1.1) * st.size / 2.0;
                text(f, word, ON_AT.0 + side * (36.7 + half), ON_AT.1 - 12.0, &st);
            }
        }

        // Lives so far, counted the way prisoners do.
        let n = self.save.lives.min(100);
        for i in 0..n {
            let (group, k) = ((i / 5) as f32, i % 5);
            let groups = n.div_ceil(5) as f32;
            let x = WIDTH / 2.0 + (group - (groups - 1.0) / 2.0) * 44.0 - 15.0;
            let y = 338.0;
            let c = THREAD.alpha(0.85);
            if k < 4 {
                let x = x + k as f32 * 8.0;
                f.line((x, y), (x + 1.0, y + 22.0), 1.4, 1.4, c, c);
            } else {
                f.line((x - 6.0, y + 17.0), (x + 31.0, y + 5.0), 1.4, 1.4, CORAL, CORAL);
            }
        }
        // One bead for each ending there is; the ones you have seen are lit.
        for i in 0..4 {
            let x = WIDTH / 2.0 + (i as f32 - 1.5) * 26.0;
            let c = if i < 2 { GOLD } else { ALARM };
            let c = if self.save.seen >> i & 1 == 1 { c } else { WHITE.alpha(0.13) };
            f.quad([(x, 380.0), (x + 6.0, 390.0), (x, 400.0), (x - 6.0, 390.0)], [c; 4]);
        }
        // And one stitch for each scrap of what happened.
        for i in 0..rooms::SCRAPS.len() {
            let x = WIDTH / 2.0 + (i as f32 - 2.5) * 18.0;
            let c = if self.save.scraps >> i & 1 == 1 { ECHO.mix(WHITE, 0.3) } else { WHITE.alpha(0.1) };
            f.line((x - 4.0, 411.0), (x + 4.0, 411.0), 2.0, 2.0, c, c);
        }
        self.draw_controls(f, 0.62);
        self.draw_player(f);
        self.draw_sparks_and_waves(f);
    }

    /// What the five buttons are called on whatever is being held.
    fn caps(&self) -> [&'static str; 5] {
        match self.last.device {
            crate::SWITCH => ["STICK", "A", "B", "L", "+"],
            crate::GAMEPAD => ["STICK", "A", "B", "LB", "START"],
            _ => ["WASD", "SPACE", "E", "SHIFT", "ESC"],
        }
    }

    /// One quiet row naming the buttons. Each lights up as you press it.
    fn draw_controls(&self, f: &mut Frame, v: f32) {
        let i = &self.last;
        let down = [length(i.move_x, i.move_y) > 0.2, i.dash != 0, i.pulse != 0, i.sneak != 0, i.pause != 0];
        let caps = self.caps();
        let words = WORDS.map(|w| self.say(w));
        const BETWEEN: f32 = 38.0;
        let total: f32 = (0..5).map(|k| button_wide(caps[k], words[k])).sum::<f32>() + BETWEEN * 4.0;
        let mut x = (WIDTH - total) / 2.0;
        for k in 0..5 {
            button(f, caps[k], words[k], x, 684.0, down[k], v);
            x += button_wide(caps[k], words[k]) + BETWEEN;
        }
    }

    /// In the first room: the next thing to try, over your head.
    fn draw_lesson(&self, f: &mut Frame) {
        let glowing = self.learned.1 > 0.0;
        let brink = self.brink() && !glowing;
        let Some(k) = (if glowing { Some(self.learned.0) } else if brink { Some(1) } else { self.lesson() }) else { return };
        let v = if brink { 1.0 } else if glowing { (self.learned.1 / 0.3).min(1.0) } else { (-self.learned.1 / 0.3).clamp(0.0, 1.0).min((self.room_time - 0.4).clamp(0.0, 1.0)) };
        let (cap, word) = (self.caps()[k], self.say(WORDS[k]));
        let wide = button_wide(cap, word);
        let x = (self.p.x - wide / 2.0).clamp(24.0, WIDTH - 24.0 - wide);
        // Below you when there is no room above.
        let y = if self.p.y < 120.0 { self.p.y + 48.0 } else { self.p.y - 70.0 } + sinf(self.time * 2.4) * 2.0;
        f.blend(false);
        f.quad([(x - 12.0, y - 14.0), (x + wide + 12.0, y - 14.0), (x + wide + 12.0, y + 29.0), (x - 12.0, y + 29.0)], [DARK.alpha(0.75 * v); 4]);
        button(f, cap, word, x, y, glowing, v);
    }

    fn draw_ending(&self, f: &mut Frame, mend: bool, t: f32) {
        let lines = &ENDINGS[self.cut as usize * 2 + !mend as usize];
        let c = if mend { GOLD } else { ALARM };
        let centre = (WIDTH / 2.0, HEIGHT / 2.0);
        let soaked = |d: f32| (((t - 1.5) * 95.0 - d) / 260.0).clamp(0.0, 1.0);
        self.grid.draw(f, |x, y| {
            let d = length(x - centre.0, y - centre.1);
            let edge = t * 95.0;
            // Mending lights the cloth from the middle. Cutting takes it.
            let k = ((edge - d) / 160.0).clamp(0.0, 1.0);
            (if mend { k } else { 1.0 - k }) * (1.0 - soaked(d))
        }, if mend { GOLD } else { ALARM });
        // The painting soaks through the cloth behind the words, then the words
        // go and it is all there is.
        let clear = ((t - 12.5) / 2.5).clamp(0.0, 1.0);
        let shine = 255.0 * (0.3 + 0.7 * clear * clear);
        f.painting(self.cut as u32 * 2 + !mend as u32 + 1, 1.0 + 0.08 * (1.0 - expf(-t * 0.05)), |x, y| {
            let d = length(x - centre.0, y - centre.1);
            Color(shine, shine, shine, soaked(d))
        });
        f.blend(false);
        for (i, line) in lines.iter().enumerate() {
            let a = ((t - 1.0 - i as f32 * 1.7) / 1.2).clamp(0.0, 1.0) * (1.0 - clear);
            if a > 0.0 {
                let color = if i == 4 { c } else { WHITE };
                let st = Style { size: 7.0, weight: 1.3, color: color.alpha(a), fray: 0.4 + (1.0 - a) * 6.0, time: self.time };
                text(f, self.say(line), centre.0, 205.0 + i as f32 * 66.0, &st);
            }
        }
        self.draw_sparks_and_waves(f);
    }
}
