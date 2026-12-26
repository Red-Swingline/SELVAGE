//! Turns shapes into triangles. Platforms only have to draw the batches.
use alloc::vec::Vec;

/// Same memory layout as `SDL_Vertex`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub rgba: [u8; 4],
    pub u: f32,
    pub v: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Batch {
    pub first_index: u32,
    pub index_count: u32,
    /// 0 = alpha blend, 1 = additive (glow), 2 = alpha blend, textured with the
    /// painting named by `Frame::art`
    pub mode: u32,
}

#[derive(Clone, Copy)]
pub struct Color(pub f32, pub f32, pub f32, pub f32);

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color(r as f32, g as f32, b as f32, 1.0)
    }
    pub fn alpha(self, a: f32) -> Self {
        Color(self.0, self.1, self.2, a)
    }
    pub fn mix(self, o: Color, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2), m(self.3, o.3))
    }
    fn bytes(self) -> [u8; 4] {
        [self.0 as u8, self.1 as u8, self.2 as u8, (self.3 * 255.0) as u8]
    }
}

#[derive(Default)]
pub struct Frame {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<i32>,
    pub batches: Vec<Batch>,
    /// Camera offset (screen shake) added to every vertex.
    pub offset: (f32, f32),
    /// Painting to have loaded for this frame: 1 to 4, or 0 for none.
    pub art: u32,
}

impl Frame {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
        self.art = 0;
    }

    /// Start a new batch if the blend mode changes.
    pub fn blend(&mut self, additive: bool) {
        self.mode(additive as u32);
    }

    fn mode(&mut self, mode: u32) {
        if self.batches.last().map(|b| b.mode) != Some(mode) {
            let first_index = self.indices.len() as u32;
            self.batches.push(Batch { first_index, index_count: 0, mode });
        }
    }

    /// Fill the screen with painting `id`, enlarged by `zoom`. `tint` gives the
    /// colour and alpha at each point, so it can spread across the cloth.
    pub fn painting(&mut self, id: u32, zoom: f32, tint: impl Fn(f32, f32) -> Color) {
        const N: (i32, i32) = (32, 18);
        self.art = id;
        self.mode(2);
        let base = self.vertices.len() as i32;
        for j in 0..=N.1 {
            for i in 0..=N.0 {
                let (u, v) = (i as f32 / N.0 as f32, j as f32 / N.1 as f32);
                let (x, y) = (u * crate::WIDTH, v * crate::HEIGHT);
                let k = self.vert(x, y, tint(x, y)) as usize;
                self.vertices[k].u = 0.5 + (u - 0.5) / zoom;
                self.vertices[k].v = 0.5 + (v - 0.5) / zoom;
            }
        }
        for j in 0..N.1 {
            for i in 0..N.0 {
                let a = base + j * (N.0 + 1) + i;
                let b = a + N.0 + 1;
                self.tri(a, a + 1, b + 1);
                self.tri(a, b + 1, b);
            }
        }
    }

    fn vert(&mut self, x: f32, y: f32, c: Color) -> i32 {
        self.vertices.push(Vertex {
            x: x + self.offset.0,
            y: y + self.offset.1,
            rgba: c.bytes(),
            u: 0.0,
            v: 0.0,
        });
        self.vertices.len() as i32 - 1
    }

    fn tri(&mut self, a: i32, b: i32, c: i32) {
        self.indices.extend_from_slice(&[a, b, c]);
        if let Some(batch) = self.batches.last_mut() {
            batch.index_count += 3;
        }
    }

    pub fn quad(&mut self, p: [(f32, f32); 4], c: [Color; 4]) {
        let i = self.vert(p[0].0, p[0].1, c[0]);
        for k in 1..4 {
            self.vert(p[k].0, p[k].1, c[k]);
        }
        self.tri(i, i + 1, i + 2);
        self.tri(i, i + 2, i + 3);
    }

    /// A line with its own half-width and colour at each end.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), wa: f32, wb: f32, ca: Color, cb: Color) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = libm::sqrtf(dx * dx + dy * dy);
        if len < 0.001 {
            return;
        }
        let (nx, ny) = (-dy / len, dx / len);
        self.quad(
            [
                (a.0 + nx * wa, a.1 + ny * wa),
                (b.0 + nx * wb, b.1 + ny * wb),
                (b.0 - nx * wb, b.1 - ny * wb),
                (a.0 - nx * wa, a.1 - ny * wa),
            ],
            [ca, cb, cb, ca],
        );
    }

    /// Soft round light: bright centre fading to nothing.
    pub fn glow(&mut self, x: f32, y: f32, radius: f32, c: Color) {
        const N: usize = 28;
        let centre = self.vert(x, y, c);
        // A dimmer middle ring makes the falloff look smooth rather than conical.
        for k in 0..N {
            let a = k as f32 / N as f32 * core::f32::consts::TAU;
            let (s, co) = (libm::sinf(a), libm::cosf(a));
            self.vert(x + co * radius * 0.45, y + s * radius * 0.45, c.alpha(c.3 * 0.32));
            self.vert(x + co * radius, y + s * radius, c.alpha(0.0));
        }
        for k in 0..N as i32 {
            let n = (k + 1) % N as i32;
            let (a, b) = (centre + 1 + k * 2, centre + 1 + n * 2);
            self.tri(centre, a, b);
            self.tri(a, a + 1, b + 1);
            self.tri(a, b + 1, b);
        }
    }

    /// Expanding ring: sharp outer edge, fading inward.
    pub fn ring(&mut self, x: f32, y: f32, radius: f32, width: f32, c: Color) {
        const N: usize = 72;
        let base = self.vertices.len() as i32;
        let inner = (radius - width).max(0.0);
        for k in 0..N {
            let a = k as f32 / N as f32 * core::f32::consts::TAU;
            let (s, co) = (libm::sinf(a), libm::cosf(a));
            self.vert(x + co * inner, y + s * inner, c.alpha(0.0));
            self.vert(x + co * radius, y + s * radius, c);
        }
        for k in 0..N as i32 {
            let n = (k + 1) % N as i32;
            let (a, b) = (base + k * 2, base + n * 2);
            self.tri(a, a + 1, b + 1);
            self.tri(a, b + 1, b);
        }
    }
}
