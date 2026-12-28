//! A tiny synthesizer: drone, sparse plucks, and effects, all through one echo.
use alloc::{vec, vec::Vec};

pub const SAMPLE_RATE: u32 = 48_000;
const DT: f32 = 1.0 / SAMPLE_RATE as f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    Step,
    Dash,
    Pulse,
    Kill,
    Hurt,
    Death,
    Mote,
    Alert,
    Aim,
    Fire,
    Plate,
    Seam,
    Clash,
    Refuse,
    Bell,
    Strike,
    Catch,
    Breath,
    Heart,
    /// One note of what she hums, 0 to 3.
    Hum(u8),
    /// A knot singing; higher the later it comes.
    Chime(u8),
}

struct Voice {
    phase: f32,
    freq: f32,
    /// Frequency and amplitude multipliers per sample.
    slide: f32,
    amp: f32,
    decay: f32,
    noise: f32,
    pan: f32,
}

pub struct Synth {
    voices: Vec<Voice>,
    drone: [f32; 5],
    echo: Vec<f32>,
    head: usize,
    clock: f32,
    next_note: f32,
    rng: u32,
    low: f32,
    /// 0 calm to 1 hunted; set by the game, followed smoothly.
    pub danger: f32,
    danger_now: f32,
    pub level: f32,
}

/// Sine from a 0..1 phase, close enough for the ear and cheap.
fn sine(p: f32) -> f32 {
    let x = p * 2.0 - 1.0;
    let y = 4.0 * x * (1.0 - x.abs());
    -(0.225 * (y * y.abs() - y) + y)
}

impl Synth {
    pub fn new() -> Self {
        Synth {
            voices: Vec::with_capacity(32),
            drone: [0.0, 0.2, 0.4, 0.6, 0.8],
            echo: vec![0.0; 2 * (SAMPLE_RATE as usize * 41 / 100)],
            head: 0,
            clock: 0.0,
            next_note: 2.0,
            rng: 0x1234_5677,
            low: 0.0,
            danger: 0.0,
            danger_now: 0.0,
            level: 1.0,
        }
    }

    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn voice(&mut self, freq: f32, slide: f32, amp: f32, seconds: f32, noise: f32, pan: f32) {
        if self.voices.len() >= 28 {
            self.voices.remove(0);
        }
        // Per-sample multipliers. Fades to a thousandth after `seconds`.
        let decay = 1.0 - 6.9 / seconds * DT;
        let slide = 1.0 + libm::logf(slide) * DT;
        self.voices.push(Voice { phase: 0.0, freq, slide, amp, decay, noise, pan });
    }

    /// `pan` runs from -1 (left) to 1 (right).
    pub fn play(&mut self, s: Sfx, pan: f32) {
        let p = pan.clamp(-1.0, 1.0) * 0.7;
        match s {
            Sfx::Step => self.voice(90.0, 0.3, 0.05, 0.12, 0.7, p),
            Sfx::Dash => {
                self.voice(700.0, 0.02, 0.22, 0.35, 0.85, p);
                self.voice(150.0, 0.1, 0.25, 0.25, 0.0, p);
            }
            Sfx::Pulse => {
                self.voice(130.0, 0.05, 0.75, 0.9, 0.0, p);
                self.voice(523.0, 0.6, 0.12, 1.8, 0.0, p);
                self.voice(300.0, 0.05, 0.16, 0.4, 0.9, p);
            }
            Sfx::Kill => {
                self.voice(1568.0, 0.9, 0.12, 0.6, 0.0, p);
                self.voice(2093.0, 0.9, 0.08, 0.8, 0.0, p);
                self.voice(400.0, 0.02, 0.3, 0.2, 0.8, p);
            }
            Sfx::Hurt => {
                self.voice(220.0, 0.05, 0.5, 0.4, 0.3, p);
                self.voice(233.0, 0.05, 0.4, 0.5, 0.3, p);
            }
            Sfx::Death => {
                for (i, f) in [440.0, 415.3, 329.6, 220.0, 110.0].into_iter().enumerate() {
                    self.voice(f, 0.35, 0.24, 1.6 + i as f32 * 0.5, 0.03, p);
                }
            }
            Sfx::Mote => {
                self.voice(880.0, 1.0, 0.12, 1.0, 0.0, p);
                self.voice(1318.5, 1.0, 0.09, 1.4, 0.0, p);
            }
            Sfx::Alert => {
                self.voice(1244.0, 1.6, 0.09, 0.22, 0.15, p);
                self.voice(1318.0, 1.6, 0.09, 0.22, 0.15, p);
            }
            Sfx::Aim => self.voice(520.0, 3.2, 0.1, 0.8, 0.0, p),
            Sfx::Fire => self.voice(1900.0, 0.01, 0.24, 0.3, 0.4, p),
            Sfx::Plate => self.voice(196.0, 0.8, 0.3, 0.6, 0.1, p),
            Sfx::Seam => {
                for f in [220.0, 329.6, 440.0, 659.3] {
                    self.voice(f, 1.0, 0.11, 2.4, 0.0, p);
                }
            }
            Sfx::Clash => {
                self.voice(987.0, 0.8, 0.22, 0.7, 0.1, p);
                self.voice(1046.0, 0.8, 0.22, 0.7, 0.1, p);
            }
            Sfx::Refuse => self.voice(98.0, 0.7, 0.2, 0.18, 0.1, p),
            Sfx::Strike => {
                self.voice(2600.0, 0.001, 0.4, 0.11, 0.8, p);
                self.voice(3400.0, 0.01, 0.1, 0.07, 0.3, p);
            }
            Sfx::Catch => {
                self.voice(90.0, 4.0, 0.3, 0.9, 0.9, p);
                self.voice(330.0, 1.0, 0.12, 1.8, 0.0, p);
                self.voice(440.0, 1.0, 0.1, 2.2, 0.0, p);
            }
            Sfx::Breath => {
                self.voice(70.0, 0.7, 0.34, 1.7, 0.97, p);
                self.voice(46.2, 0.9, 0.2, 1.9, 0.0, p);
            }
            Sfx::Heart => self.voice(62.0, 0.2, 0.6, 0.3, 0.0, p),
            Sfx::Chime(n) => {
                let f = [440.0, 523.3, 659.3, 880.0][n as usize % 4];
                self.voice(f, 1.0, 0.17, 1.3, 0.0, p);
                self.voice(f * 2.76, 1.0, 0.05, 0.6, 0.0, p);
            }
            Sfx::Hum(n) => {
                let f = [164.8, 196.0, 174.6, 146.8][n as usize % 4];
                self.voice(f, 0.985, 0.1, 1.9, 0.02, p);
                self.voice(f * 1.006, 0.985, 0.08, 1.9, 0.0, p);
                self.voice(f * 0.5, 0.99, 0.09, 2.1, 0.0, p);
            }
            Sfx::Bell => {
                self.voice(110.0, 1.0, 0.4, 4.0, 0.0, p);
                self.voice(277.0, 1.0, 0.14, 3.0, 0.0, p);
                self.voice(466.0, 1.0, 0.08, 2.2, 0.0, p);
            }
        }
    }

    /// Fill interleaved stereo.
    pub fn render(&mut self, out: &mut [i16]) {
        const DRONE: [f32; 5] = [55.0, 55.35, 82.4, 110.2, 58.3];
        // A minor with a flat second: homesick, slightly wrong.
        const NOTES: [f32; 8] = [220.0, 233.1, 261.6, 329.6, 349.2, 440.0, 523.3, 659.3];
        for frame in out.chunks_exact_mut(2) {
            self.clock += DT;
            self.danger_now += (self.danger - self.danger_now) * DT * 1.5;
            let danger = self.danger_now;

            self.next_note -= DT;
            if self.next_note <= 0.0 {
                let f = NOTES[(self.random() * 7.99) as usize];
                let pan = self.random() * 1.6 - 0.8;
                self.voice(f, 1.0, 0.085, 2.6, 0.0, pan);
                self.voice(f * 2.0, 1.0, 0.025, 1.6, 0.0, pan);
                self.next_note = (0.9 + self.random() * 3.4) * (1.0 - danger * 0.65);
            }

            let swell = 0.75 + 0.25 * sine(libm::modff(self.clock * 0.07).0);
            let mut base = 0.0;
            for (i, (p, f)) in self.drone.iter_mut().zip(DRONE).enumerate() {
                *p += f * DT;
                if *p >= 1.0 {
                    *p -= 1.0;
                }
                // The last oscillator is the wrong note; danger lets it in.
                let amp = if i == 4 { danger * 0.17 } else { 0.055 * swell };
                base += sine(*p) * amp;
            }

            let (mut l, mut r) = (base, base);
            self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let white = (self.rng >> 8) as f32 / (1u32 << 23) as f32 - 1.0;
            self.low += (white - self.low) * 0.35;
            for v in &mut self.voices {
                v.phase += v.freq * DT;
                if v.phase >= 1.0 {
                    v.phase -= 1.0;
                }
                let s = (sine(v.phase) * (1.0 - v.noise) + self.low * v.noise) * v.amp;
                l += s * (1.0 - v.pan);
                r += s * (1.0 + v.pan);
                v.amp *= v.decay;
                v.freq *= v.slide;
            }
            self.voices.retain(|v| v.amp > 0.0002);

            let (el, er) = (self.echo[self.head], self.echo[self.head + 1]);
            // Cross-feed so repeats wander between the ears.
            self.echo[self.head] = l * 0.3 + er * 0.52;
            self.echo[self.head + 1] = r * 0.3 + el * 0.52;
            self.head = (self.head + 2) % self.echo.len();

            let shape = |x: f32| {
                let x = (x * 0.8 * self.level).clamp(-1.5, 1.5);
                ((x - x * x * x / 6.75) * 30_000.0) as i16
            };
            frame[0] = shape(l + el);
            frame[1] = shape(r + er);
        }
    }
}
