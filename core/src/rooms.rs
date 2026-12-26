//! The rooms, in order. Units are 32px tiles on a 40x22 board; things stand on
//! tile corners. The outer wall is implied. Every room must be passable
//! without an echo's help (tests check this).
pub const COLS: usize = 40;
pub const ROWS: usize = 22;
pub const TILE: f32 = 32.0;
pub const TOP: f32 = 8.0;

type P = (u8, u8);
type R = (u8, u8, u8, u8);

pub struct Room {
    pub walls: &'static [R],
    pub spawn: P,
    /// The last room has no way out but through.
    pub exit: Option<P>,
    pub motes: &'static [P],
    pub snips: &'static [P],
    /// From, to, seconds for a round trip.
    pub shears: &'static [(P, P, f32)],
    pub needles: &'static [P],
    pub plate: Option<P>,
    pub door: Option<R>,
    /// Seconds the door stays open after the plate is released.
    pub hold: f32,
    /// Look like echoes until you are close.
    pub mimics: &'static [P],
    /// Drawn to light, over any wall.
    pub moths: &'static [P],
    /// The way out stays laced until a pulse unties every one.
    pub knots: &'static [P],
    /// Woven here for a mender (first lives, later), then for a cutter.
    pub words: [&'static str; 4],
    pub words_at: P,
}

const EMPTY: Room = Room {
    walls: &[],
    spawn: (4, 11),
    exit: Some((36, 11)),
    motes: &[],
    snips: &[],
    shears: &[],
    needles: &[],
    plate: None,
    door: None,
    hold: 0.0,
    mimics: &[],
    moths: &[],
    knots: &[],
    words: [""; 4],
    words_at: (20, 3),
};

pub static ALL: [Room; 20] = [
    // Emptiness. Learn that the dark can be touched.
    Room {
        walls: &[(11, 1, 2, 13), (22, 8, 2, 13), (31, 1, 2, 9)],
        spawn: (5, 6),
        exit: Some((36, 5)),
        motes: &[(17, 18)],
        words: ["YOU WERE PART OF SOMETHING", "YOU HAVE STOOD HERE BEFORE", "YOU TORE YOURSELF LOOSE", "AGAIN, LITTLE KNIFE?"],
        words_at: (20, 4),
        ..EMPTY
    },
    Room {
        walls: &[(9, 5, 3, 3), (9, 14, 3, 3), (18, 9, 3, 4), (27, 5, 3, 3), (27, 14, 3, 3)],
        motes: &[(19, 4)],
        snips: &[(24, 5), (24, 17)],
        knots: &[(23, 11)],
        words: ["THEY CANNOT SEE. THEY LISTEN", "I TAUGHT THEM TO LISTEN", "THEY ARE AFRAID OF YOU", "THEY REMEMBER YOUR HANDS"],
        words_at: (20, 16),
        ..EMPTY
    },
    Room {
        walls: &[(8, 1, 2, 8), (8, 13, 2, 8), (18, 1, 2, 8), (18, 13, 2, 8), (28, 1, 2, 8), (28, 13, 2, 8)],
        motes: &[(14, 19), (24, 3)],
        shears: &[((14, 3), (14, 19), 3.6), ((24, 19), (24, 3), 3.0), ((33, 3), (33, 19), 2.5)],
        knots: &[(23, 16)],
        words: ["THE BLADES KEEP TIME", "I KEPT TIME WITH THEM", "YOU SET THESE TURNING", "YOU NEVER TURNED THEM OFF"],
        words_at: (20, 11),
        ..EMPTY
    },
    Room {
        walls: &[(25, 1, 2, 8), (25, 13, 2, 8), (18, 13, 2, 8)],
        spawn: (4, 4),
        exit: Some((36, 16)),
        motes: &[(32, 18)],
        snips: &[(20, 4), (33, 6)],
        plate: Some((14, 17)),
        door: Some((25, 9, 2, 4)),
        hold: 2.3,
        words: ["SOMEONE HELD THIS OPEN FOR ME", "IT WAS YOU", "SOMEONE DIED HOLDING THIS", "YOU STEPPED OVER THEM"],
        words_at: (13, 9),
        ..EMPTY
    },
    Room {
        walls: &[(9, 3, 2, 7), (15, 12, 2, 7), (21, 3, 2, 7), (27, 12, 2, 7)],
        motes: &[(24, 6), (12, 18)],
        needles: &[(18, 4), (24, 18), (33, 4)],
        knots: &[(12, 4), (19, 17)],
        words: ["EVERY SOUND IS ANSWERED", "I CALLED OUT AND THEY CAME", "SCREAM. SEE WHO COMES", "NO ONE CAME FOR THEM EITHER"],
        words_at: (19, 11),
        ..EMPTY
    },
    Room {
        walls: &[(8, 8, 2, 13), (16, 1, 2, 13), (24, 8, 2, 13), (31, 1, 2, 3), (31, 8, 2, 13)],
        spawn: (4, 18),
        exit: Some((36, 6)),
        motes: &[(20, 11), (28, 19)],
        snips: &[(12, 5), (13, 16), (20, 17), (21, 5), (28, 5), (28, 15)],
        knots: &[(20, 4), (28, 12)],
        words: ["WALK SOFTLY. I DID NOT", "THEY WERE HANDS ONCE", "THEY WERE HANDS ONCE", "WHOSE HANDS?"],
        words_at: (12, 11),
        ..EMPTY
    },
    Room {
        walls: &[(30, 1, 2, 8), (30, 13, 2, 8), (24, 7, 2, 14)],
        spawn: (4, 4),
        motes: &[(35, 18), (8, 18)],
        snips: &[(35, 4)],
        shears: &[((11, 3), (11, 19), 3.0), ((16, 19), (16, 3), 2.7), ((21, 4), (28, 4), 2.4)],
        plate: Some((20, 18)),
        door: Some((30, 9, 2, 4)),
        hold: 3.1,
        words: ["EVERY CUT WAS A WAY OUT", "I COULD HEAR THE OUTSIDE", "ONE MORE CUT AND YOU ARE FREE", "YOU SAID THAT LAST TIME"],
        words_at: (12, 11),
        ..EMPTY
    },
    Room {
        walls: &[(8, 1, 2, 7), (8, 14, 2, 7), (14, 7, 12, 2), (14, 13, 12, 2), (30, 1, 2, 7), (30, 14, 2, 7)],
        motes: &[(17, 4), (23, 18)],
        snips: &[(12, 4), (28, 18), (21, 11)],
        needles: &[(20, 4), (20, 18), (34, 5)],
        knots: &[(17, 18), (24, 4)],
        words: ["I ONLY WANTED TO GO HOME", "HOME WAS THE CLOTH", "THERE WAS NEVER A HOME", "THERE WAS. YOU ARE STANDING ON IT"],
        words_at: (20, 10),
        ..EMPTY
    },
    Room {
        walls: &[(7, 1, 2, 14), (14, 7, 2, 14), (21, 1, 2, 14), (28, 7, 2, 14)],
        spawn: (4, 4),
        exit: Some((35, 18)),
        motes: &[(10, 19), (26, 3)],
        snips: &[(18, 4), (34, 8)],
        needles: &[(37, 3)],
        shears: &[((12, 3), (12, 19), 3.2), ((18, 19), (18, 3), 3.0), ((25, 3), (25, 19), 2.6)],
        knots: &[(18, 16), (33, 4)],
        words: ["YOU ARE NOT THE FIRST TO TRY", "THE FIRST CUT WAS MINE", "THE EASY PART IS OVER", "THIS IS WHERE YOU STOPPED BEING SORRY"],
        words_at: (34, 12),
        ..EMPTY
    },
    // Act two. Things that come to light, and things that wear your shape.
    Room {
        walls: &[(10, 1, 2, 9), (10, 13, 2, 8), (20, 5, 2, 12), (30, 1, 2, 9), (30, 13, 2, 8)],
        moths: &[(25, 11), (15, 4)],
        knots: &[(15, 18), (25, 4)],
        motes: &[(35, 18), (6, 18)],
        words: ["THEY LOVE THE LIGHT. BE STILL", "I PUT MYSELF OUT TO BE ALONE", "PUT YOURSELF OUT. HIDE", "YOU HID WHILE THEY WERE EATEN"],
        words_at: (15, 11),
        ..EMPTY
    },
    Room {
        walls: &[(13, 6, 2, 10), (25, 6, 2, 10)],
        mimics: &[(19, 4), (19, 18), (32, 9)],
        knots: &[(19, 10)],
        motes: &[(9, 18), (33, 3)],
        words: ["NOT ALL OF THEM ARE YOU", "THE DEAD KEEP THEIR EYES SHUT", "SOME OF THEM WANT IT BACK", "THE DEAD KEEP THEIR EYES SHUT"],
        words_at: (19, 14),
        ..EMPTY
    },
    Room {
        walls: &[(8, 5, 13, 2), (8, 11, 13, 2), (25, 5, 2, 14)],
        spawn: (4, 3),
        exit: Some((36, 18)),
        snips: &[(14, 9), (14, 15), (31, 5)],
        moths: &[(23, 18)],
        knots: &[(17, 15), (31, 9)],
        motes: &[(10, 19)],
        words: ["I LEFT A THREAD TO FIND MY WAY", "I FOLLOWED IT TO YOU", "YOU LEFT A THREAD OF THEM", "IT LEADS BACK TO YOUR DOOR"],
        words_at: (14, 9),
        ..EMPTY
    },
    Room {
        walls: &[(28, 1, 2, 8), (28, 13, 2, 8), (16, 6, 2, 15)],
        mimics: &[(22, 16), (34, 6)],
        snips: &[(22, 4)],
        plate: Some((12, 17)),
        door: Some((28, 9, 2, 4)),
        hold: 4.1,
        motes: &[(24, 18), (35, 17)],
        words: ["HOLD IT. JUST A LITTLE LONGER", "I HELD ON AS LONG AS I COULD", "LET GO. THEY ALWAYS DO", "YOU LET GO FIRST"],
        words_at: (9, 8),
        ..EMPTY
    },
    Room {
        walls: &[(6, 6, 4, 2), (14, 6, 4, 2), (22, 6, 4, 2), (30, 6, 4, 2), (6, 14, 4, 2), (14, 14, 4, 2), (22, 14, 4, 2), (30, 14, 4, 2)],
        exit: Some((37, 11)),
        needles: &[(12, 3), (20, 19), (28, 3), (36, 19)],
        moths: &[(20, 11)],
        knots: &[(12, 11), (28, 11), (20, 4)],
        motes: &[(8, 19), (36, 3), (28, 18)],
        words: ["THEY SEWED MY MOUTH FIRST", "I STILL HEARD MYSELF", "YOU SEWED ITS MOUTH FIRST", "IT STILL SAYS YOUR NAME"],
        words_at: (20, 9),
        ..EMPTY
    },
    Room {
        walls: &[(19, 1, 2, 7), (19, 14, 2, 7)],
        shears: &[((7, 5), (17, 5), 2.6), ((17, 17), (7, 17), 2.8), ((23, 5), (35, 5), 2.4), ((35, 17), (23, 17), 2.7), ((13, 3), (13, 19), 3.4), ((28, 19), (28, 3), 3.1)],
        snips: &[(24, 11)],
        knots: &[(10, 3), (31, 19)],
        motes: &[(16, 19), (34, 3)],
        words: ["LISTEN. IT IS ALMOST A SONG", "SHE SANG THIS WHILE SHE WOVE", "LISTEN. IT IS ALMOST A SONG", "SHE STOPPED WHEN YOU CAME IN"],
        words_at: (20, 11),
        ..EMPTY
    },
    Room {
        walls: &[(12, 4, 2, 14), (20, 1, 2, 8), (20, 13, 2, 8), (27, 4, 2, 14)],
        moths: &[(17, 11), (24, 5), (24, 17), (33, 11)],
        knots: &[(17, 4), (33, 18)],
        motes: &[(17, 18), (31, 3)],
        words: ["I STOOD IN THE DARK AND WAITED", "IT WAS KINDER THAN THE LIGHT", "THE DARK KNOWS WHAT YOU DID", "IT IS NOT ANGRY. IT IS HUNGRY"],
        words_at: (24, 11),
        ..EMPTY
    },
    Room {
        walls: &[(31, 1, 2, 8), (31, 13, 2, 8), (22, 1, 2, 14)],
        shears: &[((27, 3), (27, 19), 2.8)],
        moths: &[(10, 18)],
        mimics: &[(14, 16)],
        plate: Some((17, 5)),
        door: Some((31, 9, 2, 4)),
        hold: 3.7,
        motes: &[(36, 18), (5, 19)],
        words: ["SHE MADE US OUT OF HERSELF", "WE WERE THE LAST OF THE THREAD", "SHE MADE YOU OUT OF HERSELF", "YOU WERE THE LAST OF THE THREAD"],
        words_at: (10, 11),
        ..EMPTY
    },
    Room {
        walls: &[(9, 9, 3, 4), (17, 4, 3, 3), (17, 15, 3, 3), (25, 9, 3, 4)],
        snips: &[(14, 4), (14, 18), (22, 11), (30, 5), (30, 17)],
        mimics: &[(21, 19)],
        needles: &[(35, 3), (35, 19)],
        knots: &[(15, 11), (22, 4), (31, 11)],
        motes: &[(18, 12), (6, 19), (33, 14)],
        words: ["ALL OF US ARE HERE NOW", "WE FORGIVE YOU. KEEP GOING", "ALL OF THEM ARE HERE NOW", "THEY ONLY WANT TO KNOW WHY"],
        words_at: (20, 9),
        ..EMPTY
    },
    Room {
        walls: &[(1, 1, 38, 7), (1, 15, 38, 6)],
        mimics: &[(14, 10), (21, 13), (28, 10)],
        motes: &[(35, 9)],
        words: ["SHE IS NOT ANGRY. GO TO HER", "IT WAS NEVER LOCKED", "SHE KEPT YOUR PLACE FOR YOU", "SHE NEVER STOPPED THE LOOM"],
        words_at: (20, 11),
        ..EMPTY
    },
    // The First.
    Room {
        walls: &[(11, 6, 2, 2), (27, 6, 2, 2), (11, 14, 2, 2), (27, 14, 2, 2)],
        spawn: (6, 11),
        exit: None,
        ..EMPTY
    },
];

pub fn at(p: P) -> (f32, f32) {
    (p.0 as f32 * TILE, p.1 as f32 * TILE + TOP)
}

/// Tiles filled by fixed walls (not the door).
pub fn is_wall(room: &Room, col: usize, row: usize) -> bool {
    col == 0
        || row == 0
        || col >= COLS - 1
        || row >= ROWS - 1
        || room.walls.iter().any(|&w| inside(w, col, row))
}

pub fn inside(r: R, col: usize, row: usize) -> bool {
    let (x, y, w, h) = (r.0 as usize, r.1 as usize, r.2 as usize, r.3 as usize);
    col >= x && col < x + w && row >= y && row < y + h
}
