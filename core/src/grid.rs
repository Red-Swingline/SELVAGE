//! A springy mesh that gets shoved around by the player and shockwaves.
use crate::gfx::{Color, Frame};
use crate::{HEIGHT, WIDTH};
use alloc::{vec, vec::Vec};

const CELL: f32 = 32.0;
const COLS: usize = (WIDTH / CELL) as usize + 3;
const ROWS: usize = (HEIGHT / CELL) as usize + 4;

const COLD: Color = Color::rgb(44, 48, 104);
const HOT: Color = Color::rgb(236, 255, 244);

#[derive(Clone, Copy, Default)]
struct Node {
    ox: f32,
    oy: f32,
    vx: f32,
    vy: f32,
}

pub struct Grid {
    nodes: Vec<Node>,
}

fn home(col: usize, row: usize) -> (f32, f32) {
    ((col as f32 - 1.0) * CELL, (row as f32 - 1.25) * CELL)
}

impl Grid {
    pub fn new() -> Self {
        Grid { nodes: vec![Node::default(); COLS * ROWS] }
    }

    /// `force(x, y)` returns the push applied at a point.
    pub fn step(&mut self, h: f32, force: impl Fn(f32, f32) -> (f32, f32)) {
        const HOME: f32 = 70.0;
        const LINK: f32 = 1500.0;
        const DAMP: f32 = 4.2;
        // Border nodes stay pinned.
        for row in 1..ROWS - 1 {
            for col in 1..COLS - 1 {
                let i = row * COLS + col;
                let n = self.nodes[i];
                let (l, r) = (self.nodes[i - 1], self.nodes[i + 1]);
                let (u, d) = (self.nodes[i - COLS], self.nodes[i + COLS]);
                let (hx, hy) = home(col, row);
                let (fx, fy) = force(hx + n.ox, hy + n.oy);
                let ax = (l.ox + r.ox + u.ox + d.ox) * 0.25 - n.ox;
                let ay = (l.oy + r.oy + u.oy + d.oy) * 0.25 - n.oy;
                let m = &mut self.nodes[i];
                m.vx += (fx + ax * LINK - n.ox * HOME - n.vx * DAMP) * h;
                m.vy += (fy + ay * LINK - n.oy * HOME - n.vy * DAMP) * h;
            }
        }
        for n in &mut self.nodes {
            n.ox = (n.ox + n.vx * h).clamp(-90.0, 90.0);
            n.oy = (n.oy + n.vy * h).clamp(-90.0, 90.0);
        }
    }

    fn point(&self, col: usize, row: usize, lit: &impl Fn(f32, f32) -> f32, warm: Color) -> ((f32, f32), f32, Color) {
        let n = self.nodes[row * COLS + col];
        let (hx, hy) = home(col, row);
        let heat = libm::sqrtf(n.ox * n.ox + n.oy * n.oy) / 26.0;
        let c = if heat < 0.6 {
            COLD.mix(warm, 0.35).alpha(0.6).mix(warm.alpha(0.85), heat / 0.6)
        } else {
            warm.alpha(0.85).mix(HOT, (heat - 0.6) / 3.2)
        };
        // In the dark only moving threads catch any light.
        let seen = (lit(hx, hy) + heat * 0.5).clamp(0.05, 1.0);
        let c = c.alpha(c.3 * seen);
        ((hx + n.ox, hy + n.oy), 0.8 + heat.min(1.5) * 0.6, c)
    }

    pub fn draw(&self, f: &mut Frame, lit: impl Fn(f32, f32) -> f32, warm: Color) {
        let points: Vec<_> =
            (0..ROWS * COLS).map(|i| self.point(i % COLS, i / COLS, &lit, warm)).collect();
        for row in 0..ROWS {
            for col in 0..COLS {
                let (p, w, c) = points[row * COLS + col];
                if col + 1 < COLS {
                    let (q, wq, cq) = points[row * COLS + col + 1];
                    f.line(p, q, w, wq, c, cq);
                }
                if row + 1 < ROWS {
                    let (q, wq, cq) = points[(row + 1) * COLS + col];
                    f.line(p, q, w, wq, c, cq);
                }
            }
        }
    }
}
