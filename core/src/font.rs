//! Stitched lettering: every glyph is a few strokes on a 3x5 peg board.
use crate::gfx::{Color, Frame};
use libm::sinf;

/// Strokes are "xy" peg pairs; `|` lifts the thread.
fn strokes(c: char) -> &'static str {
    match c {
        'A' => "04 01 10 21 24|02 22",
        'B' => "00 04 14 23 12 02|12 21 10 00",
        'C' => "20 10 01 03 14 24",
        'D' => "00 04 14 23 21 10 00",
        'E' => "20 00 04 24|02 12",
        'F' => "20 00 04|02 12",
        'G' => "20 10 01 03 14 24 22 12",
        'H' => "00 04|20 24|02 22",
        'I' => "10 14",
        'J' => "20 23 14 03",
        'K' => "00 04|20 02 24",
        'L' => "00 04 24",
        'M' => "04 00 12 20 24",
        'N' => "04 00 24 20",
        'O' => "10 01 03 14 23 21 10",
        'P' => "04 00 10 21 12 02",
        'Q' => "10 01 03 14 23 21 10|13 24",
        'R' => "04 00 10 21 12 02|12 24",
        'S' => "20 10 01 12 23 14 04",
        'T' => "00 20|10 14",
        'U' => "00 03 14 23 20",
        'V' => "00 14 20",
        'W' => "00 04 12 24 20",
        'X' => "00 24|20 04",
        'Y' => "00 12 20|12 14",
        'Z' => "00 20 04 24",
        '.' => "14 15",
        ',' => "14 05",
        '\'' => "10 11",
        '-' => "02 22",
        '+' => "02 22|10 14",
        '?' => "00 10 21 12 13|14 15",
        '¿' => "25 15 04 13 12|11 10",
        _ => "",
    }
}

/// A letter and the mark it wears, in pegs. Marks sit above the board, or hang
/// below it.
fn dressed(c: char) -> (char, &'static [&'static [(f32, f32)]]) {
    let letter = match c {
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ñ' => 'N',
        'Ç' => 'C',
        _ => return (c, &[]),
    };
    let mark: &[&[(f32, f32)]] = match c {
        'Á' | 'É' | 'Í' | 'Ó' | 'Ú' => &[&[(0.7, -0.6), (1.5, -1.5)]],
        'À' | 'È' | 'Ì' | 'Ò' | 'Ù' => &[&[(0.5, -1.5), (1.3, -0.6)]],
        'Â' | 'Ê' | 'Î' | 'Ô' | 'Û' => &[&[(0.2, -0.6), (1.0, -1.5), (1.8, -0.6)]],
        'Ã' | 'Õ' | 'Ñ' => &[&[(0.0, -0.7), (0.6, -1.3), (1.4, -0.7), (2.0, -1.3)]],
        'Ç' => &[&[(1.0, 4.0), (1.3, 4.8), (0.6, 5.4)]],
        _ => &[&[(0.4, -0.6), (0.4, -1.3)], &[(1.6, -0.6), (1.6, -1.3)]],
    };
    (letter, mark)
}

pub fn supported(c: char) -> bool {
    c == ' ' || !strokes(dressed(c).0).is_empty()
}

pub struct Style {
    /// Height of one peg row in pixels (a capital is four rows tall).
    pub size: f32,
    pub weight: f32,
    pub color: Color,
    /// How far threads drift out of place; 0 is neat.
    pub fray: f32,
    pub time: f32,
}

/// Draw centred on `cx`, top at `y`.
pub fn text(f: &mut Frame, s: &str, cx: f32, y: f32, st: &Style) {
    let advance = st.size * 3.1;
    let mut x = cx - (s.chars().count() as f32 * advance - st.size * 1.1) / 2.0;
    let mut seed = 0.0;
    for ch in s.chars() {
        let (letter, mark) = dressed(ch);
        let mut stitch = |pegs: &mut dyn Iterator<Item = (f32, f32)>| {
            let mut last: Option<(f32, f32)> = None;
            for (px, py) in pegs {
                seed += 1.7;
                let p = (
                    x + px * st.size + sinf(st.time * 1.3 + seed) * st.fray,
                    y + py * st.size + sinf(st.time * 1.7 + seed * 2.1) * st.fray,
                );
                if let Some(q) = last {
                    // Leave a gap at each peg so strokes read as stitches.
                    let g = 0.1;
                    let a = (q.0 + (p.0 - q.0) * g, q.1 + (p.1 - q.1) * g);
                    let b = (p.0 - (p.0 - q.0) * g, p.1 - (p.1 - q.1) * g);
                    f.line(a, b, st.weight, st.weight, st.color, st.color);
                }
                last = Some(p);
            }
        };
        for run in strokes(letter).split('|') {
            stitch(&mut run.split(' ').map(str::as_bytes).filter(|b| b.len() == 2).map(|b| ((b[0] - b'0') as f32, (b[1] - b'0') as f32)));
        }
        for run in mark {
            stitch(&mut run.iter().copied());
        }
        x += advance;
    }
}
