//! Recorded lives. The dead keep walking, so everything you do is written down.
use alloc::vec::Vec;

pub const DASHED: u8 = 1;
pub const PULSED: u8 = 2;
/// Samples per second.
pub const RATE: u32 = 30;
const MAX_SAMPLES: usize = RATE as usize * 60 * 10;
const MAX_ROOMS: usize = 32;
pub const MAX_RECENT: usize = 3;
const MAGIC: &[u8; 4] = b"SLV2";
/// Ten rooms, one path. Its lives still count.
const OLD: &[u8; 4] = b"SLV1";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: i16,
    pub y: i16,
    pub flags: u8,
}

/// One run: a list of samples for each room it reached.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Life {
    pub rooms: Vec<Vec<Sample>>,
}

impl Life {
    pub fn record(&mut self, x: f32, y: f32, flags: u8) {
        if let Some(room) = self.rooms.last_mut() {
            if room.len() < MAX_SAMPLES {
                room.push(Sample { x: x as i16, y: y as i16, flags });
            }
        }
    }

    /// The rhythm of this life: seconds before each action, and what it was.
    pub fn moves(&self) -> Vec<(f32, u8)> {
        let mut out = Vec::new();
        let mut gap = 0u32;
        for s in self.rooms.iter().flatten() {
            gap += 1;
            if s.flags != 0 && out.len() < 96 {
                let kind = if s.flags & PULSED != 0 { PULSED } else { DASHED };
                out.push(((gap as f32 / RATE as f32).clamp(0.45, 1.9), kind));
                gap = 0;
            }
        }
        if out.len() < 4 {
            // A timid first life still has to put up a fight.
            out.extend_from_slice(&[(1.2, DASHED), (1.0, PULSED), (0.8, DASHED), (1.4, DASHED)]);
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    pub lives: u32,
    pub wins: u32,
    /// One bit per ending reached.
    pub seen: u8,
    pub first: Option<Life>,
    /// Oldest first.
    pub recent: Vec<Life>,
}

fn checksum(b: &[u8]) -> u32 {
    b.iter().fold(0x811C_9DC5, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193))
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_at_checked(N)?;
        self.0 = rest;
        head.try_into().ok()
    }
    fn life(&mut self) -> Option<Life> {
        let [rooms] = self.take()?;
        if rooms as usize > MAX_ROOMS {
            return None;
        }
        let mut life = Life::default();
        for _ in 0..rooms {
            let n = u32::from_le_bytes(self.take()?) as usize;
            if n > MAX_SAMPLES || n * 5 > self.0.len() {
                return None;
            }
            let mut room = Vec::with_capacity(n);
            for _ in 0..n {
                let [a, b, c, d, flags] = self.take()?;
                room.push(Sample { x: i16::from_le_bytes([a, b]), y: i16::from_le_bytes([c, d]), flags });
            }
            life.rooms.push(room);
        }
        Some(life)
    }
}

impl Save {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(MAGIC);
        o.extend_from_slice(&self.lives.to_le_bytes());
        o.extend_from_slice(&self.wins.to_le_bytes());
        o.push(self.seen);
        o.push(self.first.is_some() as u8);
        o.push(self.recent.len() as u8);
        for life in self.first.iter().chain(&self.recent) {
            o.push(life.rooms.len() as u8);
            for r in &life.rooms {
                o.extend_from_slice(&(r.len() as u32).to_le_bytes());
                for s in r {
                    o.extend_from_slice(&s.x.to_le_bytes());
                    o.extend_from_slice(&s.y.to_le_bytes());
                    o.push(s.flags);
                }
            }
        }
        let sum = checksum(&o);
        o.extend_from_slice(&sum.to_le_bytes());
        o
    }

    /// `None` if the data is damaged or from another version.
    pub fn from_bytes(b: &[u8]) -> Option<Save> {
        let (body, sum) = b.split_at_checked(b.len().checked_sub(4)?)?;
        if checksum(body) != u32::from_le_bytes(sum.try_into().ok()?) {
            return None;
        }
        let mut r = Reader(body);
        let magic = r.take::<4>()?;
        let old = &magic == OLD;
        if !old && &magic != MAGIC {
            return None;
        }
        let lives = u32::from_le_bytes(r.take()?);
        let wins = u32::from_le_bytes(r.take()?);
        let [seen] = if old { [0] } else { r.take()? };
        let [has_first, recent] = r.take()?;
        if recent as usize > MAX_RECENT {
            return None;
        }
        let first = if has_first != 0 { Some(r.life()?) } else { None };
        let mut recent = (0..recent).map(|_| r.life()).collect::<Option<Vec<_>>>()?;
        if old {
            // The tenth room was the last then; it is somewhere else now.
            recent.iter_mut().for_each(|l| l.rooms.truncate(9));
        }
        Some(Save { lives, wins, seen, first, recent })
    }
}
