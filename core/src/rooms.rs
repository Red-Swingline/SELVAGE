//! The rooms, in order. Units are 32px tiles on a 40x22 board; things stand on
//! tile corners. The outer wall is implied. Every room must be passable
//! without an echo's help (tests check this).
pub const COLS: usize = 40;
pub const ROWS: usize = 22;
pub const TILE: f32 = 32.0;
pub const TOP: f32 = 8.0;

type P = (u8, u8);
type R = (u8, u8, u8, u8);

/// What is different about this room, beyond what stands in it.
#[derive(Clone, Copy)]
pub struct Law {
    /// Cloth comes apart behind you.
    pub unravel: bool,
    /// Speed of the dark coming from the left, or 0.
    pub tide: f32,
    /// Your reflection walks the other half. It belongs on this seat.
    pub mirror: Option<P>,
    /// Your light barely reaches past yourself.
    pub blind: bool,
    /// How hard the loom pulls the cloth from under you.
    pub drift: f32,
    /// Knots only come undone in order. Count their beads.
    pub order: bool,
    /// The order is not written anywhere. The knots sing it.
    pub song: bool,
    /// Each knot is tied to the next: a pulse turns it and its neighbours over.
    pub linked: bool,
    /// Knots only give while a hand of the clock is over them.
    pub clock: bool,
    /// A pulse leaves a husk standing. This is the second plate.
    pub husk: Option<P>,
    /// The great shears live here.
    pub maw: bool,
}

pub const PLAIN: Law = Law { unravel: false, tide: 0.0, mirror: None, blind: false, drift: 0.0, order: false, song: false, linked: false, clock: false, husk: None, maw: false };

/// A corner laced shut. It opens for two of you: one here, one from before.
pub struct Nook {
    /// Which corner of the cloth: left? top?
    pub left: bool,
    pub top: bool,
    pub seats: [P; 2],
    /// Which scrap of the story is in it.
    pub scrap: usize,
}

impl Nook {
    fn mirrored(&self, col: usize, row: usize) -> (usize, usize) {
        // Count from the corner itself, so one shape serves all four.
        (if self.left { col } else { COLS - 1 - col }, if self.top { row } else { ROWS - 1 - row })
    }
    fn wall(&self, col: usize, row: usize) -> bool {
        let (c, r) = self.mirrored(col, row);
        r == 3 && c <= 3
    }
    pub fn lace(&self, col: usize, row: usize) -> bool {
        let (c, r) = self.mirrored(col, row);
        c == 3 && r < 3
    }
    /// The laces, as a door-like patch of tiles.
    pub fn laces(&self) -> R {
        (if self.left { 3 } else { COLS as u8 - 4 }, if self.top { 1 } else { ROWS as u8 - 3 }, 1, 2)
    }
    /// Where the scrap lies.
    pub fn heart(&self) -> P {
        (if self.left { 2 } else { COLS as u8 - 2 }, if self.top { 2 } else { ROWS as u8 - 2 })
    }
}

pub const SCRAPS: [[&str; 3]; 6] = [
    ["SHE HAD ONE THREAD LEFT", "IT WOULD HAVE CLOSED THE TEAR", "SHE MADE YOU INSTEAD"],
    ["THE OTHERS WERE COLD AT NIGHT", "THE WIND CAME IN BESIDE YOU", "YOU HEARD THEM AND LAY STILL"],
    ["YOU ASKED HER WHAT WAS OUTSIDE", "SHE SAID NOTHING IS OUTSIDE", "YOU THOUGHT IT WAS A SECRET"],
    ["YOU TOOK THE SCISSORS WHILE SHE SLEPT", "YOU ONLY MEANT TO MAKE A WINDOW", "THEY FIT YOUR HAND SO WELL"],
    ["SHE WOKE AND SHE DID NOT SHOUT", "SHE PUT HER HAND OVER THE HOLE", "IT IS STILL THERE"],
    ["THE DARK WAS NEVER CHASING YOU", "IT IS ONLY HER SHADOW", "SHE IS REACHING FOR YOU"],
];

/// Deep in, the walls say how you have been: too loud, or hardly there.
pub fn overheard(room: usize, loud: bool) -> Option<&'static str> {
    Some(match (room, loud) {
        (16, true) => "SHE FOLLOWED THE SOUND THIS FAR",
        (16, false) => "SHE HAS LOST THE THREAD OF YOU",
        (17, true) => "SHE HUMS LOUDER, TO COVER YOU",
        (17, false) => "HAS SOMEONE SEWN YOUR MOUTH TOO?",
        (18, true) => "SHE KNOWS YOUR STEP",
        (18, false) => "ARE YOU STILL THERE?",
        (19, true) => "HUSH. HUSH. HUSH",
        (19, false) => "EVEN THE DARK FORGOT YOU",
        (20, true) => "YOU WOKE ALL OF US",
        (20, false) => "NO ONE HEARD YOU COME IN",
        (21, false) => "SHE IS HOLDING HER BREATH",
        (22, true) => "SHE HEARD EVERY STEP. SHE COUNTED",
        (22, false) => "KNOCK. SHE DOES NOT KNOW YOU CAME",
        _ => return None,
    })
}

pub struct Room {
    /// Gives back a quarter of your thread, once in a life.
    pub spool: Option<P>,
    pub nook: Option<Nook>,
    pub law: Law,
    /// Nothing there at all. Dash across.
    pub gaps: &'static [R],
    /// Blades on a rail that go to the last thing they heard.
    pub stalkers: &'static [(P, P)],
    /// Jaws that shut on noise.
    pub jaws: &'static [P],
    /// Pivot, length in tiles, radians a second. Loud noise turns them back.
    pub hands: &'static [(P, f32, f32)],
    /// Knots no pulse can untie. Needles can.
    pub irons: &'static [P],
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
    spool: None,
    nook: None,
    law: PLAIN,
    gaps: &[],
    stalkers: &[],
    jaws: &[],
    hands: &[],
    irons: &[],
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

pub static ALL: [Room; 24] = [
    // Emptiness. Learn that the dark can be touched.
    Room {
        // A first hole, wide enough to need a leap and cheap to fall in.
        gaps: &[(24, 6, 7, 3)],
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
    // Three blades, three tempers: one keeps time, one listens, one waits.
    Room {
        nook: Some(Nook { left: true, top: false, seats: [(5, 4), (12, 18)], scrap: 0 }),
        walls: &[(8, 1, 2, 8), (8, 13, 2, 8), (18, 1, 2, 8), (18, 13, 2, 8), (28, 1, 2, 8), (28, 13, 2, 8)],
        motes: &[(14, 19), (24, 3)],
        shears: &[((14, 3), (14, 19), 3.0)],
        stalkers: &[((24, 19), (24, 3))],
        jaws: &[(29, 11)],
        knots: &[(23, 16)],
        words: ["THE BLADES KEEP TIME", "I KEPT TIME WITH THEM", "YOU SET THESE TURNING", "YOU NEVER TURNED THEM OFF"],
        words_at: (20, 11),
        ..EMPTY
    },
    Room {
        spool: Some((34, 4)),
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
    // The floor goes.
    Room {
        law: Law { unravel: true, ..PLAIN },
        walls: &[(14, 7, 2, 8)],
        gaps: &[(9, 1, 3, 20), (19, 1, 3, 8), (19, 13, 3, 8), (28, 1, 3, 20)],
        knots: &[(17, 4), (25, 18)],
        motes: &[(17, 19), (25, 3)],
        words_at: (34, 5),
        words: ["THE FLOOR REMEMBERS YOUR WEIGHT", "IT LET GO OF ME TOO", "YOU CUT WHAT YOU STAND ON", "KEEP RUNNING, LITTLE KNIFE"],
        ..EMPTY
    },
    // Iron. Someone else has to cut it for you.
    Room {
        nook: Some(Nook { left: false, top: true, seats: [(5, 18), (26, 10)], scrap: 1 }),
        walls: &[(7, 6, 3, 2), (30, 6, 3, 2), (18, 13, 4, 2)],
        needles: &[(20, 3)],
        irons: &[(12, 14), (28, 14)],
        snips: &[(33, 17)],
        motes: &[(20, 18)],
        words_at: (20, 9),
        words: ["THEY CUT WHATEVER IS BETWEEN YOU", "I CALLED OUT AND THEY CAME", "LET THEM CUT IT FOR YOU", "YOU ALWAYS LET THEM CUT IT"],
        ..EMPTY
    },
    // The loom pulls.
    Room {
        law: Law { drift: 150.0, ..PLAIN },
        gaps: &[(8, 4, 4, 5), (8, 13, 4, 5), (17, 8, 5, 6), (27, 3, 4, 6), (27, 13, 4, 6)],
        knots: &[(19, 4), (19, 18)],
        motes: &[(24, 11), (36, 18)],
        words_at: (33, 11),
        words: ["EVERY CUT WAS A WAY OUT", "I COULD HEAR THE OUTSIDE", "ONE MORE CUT AND YOU ARE FREE", "YOU SAID THAT LAST TIME"],
        ..EMPTY
    },
    // Walk softly, and by feel.
    Room {
        spool: Some((21, 19)),
        walls: &[(8, 8, 2, 13), (16, 1, 2, 13), (24, 8, 2, 13), (31, 1, 2, 3), (31, 8, 2, 13)],
        spawn: (4, 18),
        exit: Some((36, 6)),
        motes: &[(20, 11), (28, 19)],
        law: Law { blind: true, ..PLAIN },
        snips: &[(13, 16), (20, 17), (21, 5), (28, 15)],
        knots: &[(20, 4), (28, 12)],
        words: ["WALK SOFTLY. I DID NOT", "THEY WERE HANDS ONCE", "THEY WERE HANDS ONCE", "WHOSE HANDS?"],
        words_at: (12, 11),
        ..EMPTY
    },
    // Jaws.
    Room {
        nook: Some(Nook { left: true, top: true, seats: [(5, 18), (12, 4)], scrap: 2 }),
        walls: &[(8, 1, 2, 8), (8, 13, 2, 8), (14, 1, 2, 3), (14, 8, 2, 13), (20, 1, 2, 13), (20, 18, 2, 3), (26, 1, 2, 3), (26, 8, 2, 13), (32, 1, 2, 13), (32, 18, 2, 3)],
        exit: Some((36, 5)),
        jaws: &[(9, 11), (15, 6), (21, 16), (27, 6), (33, 16)],
        snips: &[(24, 12)],
        knots: &[(17, 18), (30, 18)],
        motes: &[(11, 18), (30, 10)],
        words_at: (18, 11),
        words: ["I ONLY WANTED TO GO HOME", "HOME WAS THE CLOTH", "THERE WAS NEVER A HOME", "THERE WAS. YOU ARE STANDING ON IT"],
        ..EMPTY
    },
    // Run.
    Room {
        law: Law { tide: 125.0, ..PLAIN },
        walls: &[(9, 1, 2, 14), (16, 7, 2, 14), (23, 1, 2, 14), (30, 7, 2, 14)],
        spawn: (4, 4),
        exit: Some((36, 18)),
        snips: &[(20, 12), (34, 10)],
        motes: &[(13, 3), (27, 18)],
        words_at: (13, 11),
        words: ["YOU ARE NOT THE FIRST TO TRY", "THE FIRST CUT WAS MINE", "THE EASY PART IS OVER", "THIS IS WHERE YOU STOPPED BEING SORRY"],
        ..EMPTY
    },
    // Whatever cut you loose.
    Room {
        law: Law { maw: true, ..PLAIN },
        walls: &[(9, 5, 2, 2), (29, 5, 2, 2), (9, 15, 2, 2), (29, 15, 2, 2)],
        motes: &[(20, 3), (20, 19)],
        words_at: (20, 11),
        words: ["THESE ARE WHAT I USED", "I THOUGHT THEY WOULD STOP WITH ME", "YOU LEFT THEM RUNNING", "THEY MISSED YOU"],
        ..EMPTY
    },
    // Act two. Things that come to light, and things that wear your shape.
    // Count the beads.
    Room {
        walls: &[(10, 1, 2, 9), (10, 13, 2, 8), (20, 5, 2, 12), (30, 1, 2, 9), (30, 13, 2, 8)],
        moths: &[(25, 11), (15, 4)],
        law: Law { order: true, ..PLAIN },
        knots: &[(25, 4), (15, 18), (35, 18)],
        motes: &[(35, 4), (6, 18)],
        words: ["THEY LOVE THE LIGHT. COUNT FAST", "I PUT MYSELF OUT TO BE ALONE", "ONE, THEN TWO, THEN YOU", "YOU HID WHILE THEY WERE EATEN"],
        words_at: (15, 11),
        ..EMPTY
    },
    Room {
        nook: Some(Nook { left: true, top: false, seats: [(8, 4), (30, 18)], scrap: 3 }),
        walls: &[(13, 6, 2, 10), (25, 6, 2, 10)],
        law: Law { linked: true, ..PLAIN },
        mimics: &[(19, 4), (19, 18), (32, 9)],
        knots: &[(9, 13), (19, 9), (29, 5), (33, 14)],
        motes: &[(9, 18), (33, 3)],
        words: ["NOT ALL OF THEM ARE YOU", "THE DEAD KEEP THEIR EYES SHUT", "SOME OF THEM WANT IT BACK", "THE DEAD KEEP THEIR EYES SHUT"],
        words_at: (19, 14),
        ..EMPTY
    },
    // It does what you do, the other way round.
    Room {
        law: Law { mirror: Some((28, 11)), ..PLAIN },
        walls: &[(19, 1, 2, 8), (19, 13, 2, 8), (6, 8, 6, 7), (13, 5, 2, 7), (31, 9, 2, 5), (25, 10, 2, 5)],
        door: Some((19, 9, 2, 4)),
        hold: 999.0,
        exit: Some((36, 18)),
        motes: &[(15, 18), (24, 3)],
        words_at: (12, 17),
        words: ["IT WANTS TO SIT DOWN", "LET IT REST. I NEVER COULD", "IT DOES WHAT YOU DO", "IT ONLY EVER DID WHAT YOU DID"],
        ..EMPTY
    },
    // Two plates. One of you.
    Room {
        spool: Some((36, 4)),
        walls: &[(28, 1, 2, 8), (28, 13, 2, 8), (16, 6, 2, 15)],
        mimics: &[(22, 16), (34, 6)],
        law: Law { husk: Some((24, 6)), ..PLAIN },
        plate: Some((12, 17)),
        door: Some((28, 9, 2, 4)),
        hold: 1.1,
        motes: &[(24, 18), (35, 17)],
        words: ["SHOUT, AND PART OF YOU STAYS", "I HELD ON AS LONG AS I COULD", "LEAVE ONE BEHIND. YOU ALWAYS DO", "YOU LET GO FIRST"],
        words_at: (9, 8),
        ..EMPTY
    },
    // The hours.
    Room {
        nook: Some(Nook { left: true, top: true, seats: [(6, 16), (34, 17)], scrap: 4 }),
        walls: &[(19, 9, 2, 4)],
        law: Law { clock: true, ..PLAIN },
        hands: &[((12, 11), 7.0, 1.0), ((27, 11), 6.0, -1.25)],
        knots: &[(12, 5), (27, 16), (16, 15), (30, 7)],
        snips: &[(20, 18)],
        motes: &[(5, 19), (34, 3)],
        words_at: (20, 7),
        words: ["LISTEN. IT IS ALMOST A SONG", "SHE SANG THIS WHILE SHE WOVE", "LISTEN. IT IS ALMOST A SONG", "SHE STOPPED WHEN YOU CAME IN"],
        ..EMPTY
    },
    Room {
        law: Law { unravel: true, ..PLAIN },
        gaps: &[(12, 5, 3, 12), (24, 5, 3, 12), (18, 1, 3, 7), (18, 14, 3, 7)],
        moths: &[(19, 11), (33, 5), (33, 17)],
        knots: &[(16, 4), (22, 18)],
        motes: &[(16, 18), (29, 11)],
        words_at: (33, 11),
        words: ["I LEFT A THREAD TO FIND MY WAY", "I FOLLOWED IT TO YOU", "YOU LEFT A THREAD OF THEM", "IT LEADS BACK TO YOUR DOOR"],
        ..EMPTY
    },
    Room {
        walls: &[(6, 6, 4, 2), (14, 6, 4, 2), (22, 6, 4, 2), (30, 6, 4, 2), (6, 14, 4, 2), (14, 14, 4, 2), (22, 14, 4, 2), (30, 14, 4, 2)],
        law: Law { drift: 120.0, ..PLAIN },
        exit: Some((37, 11)),
        needles: &[(12, 3), (20, 19), (28, 3)],
        irons: &[(20, 11)],
        moths: &[(34, 11)],
        knots: &[(12, 11), (28, 11)],
        motes: &[(8, 19), (36, 3), (28, 18)],
        words: ["THEY SEWED MY MOUTH FIRST", "I STILL HEARD MYSELF", "YOU SEWED ITS MOUTH FIRST", "IT STILL SAYS YOUR NAME"],
        words_at: (20, 9),
        ..EMPTY
    },
    Room {
        spool: Some((36, 4)),
        walls: &[(31, 1, 2, 8), (31, 13, 2, 8), (22, 1, 2, 14)],
        law: Law { husk: Some((26, 11)), ..PLAIN },
        stalkers: &[((28, 3), (28, 19))],
        moths: &[(10, 18)],
        mimics: &[(14, 16)],
        plate: Some((17, 5)),
        door: Some((31, 9, 2, 4)),
        hold: 0.9,
        motes: &[(36, 18), (5, 19)],
        words: ["SHE MADE US OUT OF HERSELF", "WE WERE THE LAST OF THE THREAD", "SHE MADE YOU OUT OF HERSELF", "YOU WERE THE LAST OF THE THREAD"],
        words_at: (10, 11),
        ..EMPTY
    },
    // The hours, in the dark.
    Room {
        law: Law { blind: true, order: true, song: true, ..PLAIN },
        walls: &[(8, 6, 2, 10), (31, 6, 2, 10)],
        hands: &[((20, 11), 7.0, 1.0)],
        knots: &[(25, 15), (15, 7), (25, 7), (15, 15)],
        motes: &[(20, 3), (20, 19)],
        words_at: (15, 11),
        words: ["I STOOD IN THE DARK AND WAITED", "IT WAS KINDER THAN THE LIGHT", "THE DARK KNOWS WHAT YOU DID", "IT IS NOT ANGRY. IT IS HUNGRY"],
        ..EMPTY
    },
    Room {
        nook: Some(Nook { left: true, top: true, seats: [(6, 15), (22, 18)], scrap: 5 }),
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
    // Run, and don't look down.
    Room {
        law: Law { tide: 245.0, unravel: true, ..PLAIN },
        walls: &[(10, 1, 2, 8), (10, 13, 2, 8), (20, 1, 2, 13), (20, 18, 2, 3), (30, 1, 2, 3), (30, 8, 2, 13)],
        gaps: &[(15, 1, 3, 20), (25, 1, 3, 20)],
        jaws: &[(31, 6)],
        motes: &[(23, 4), (13, 18)],
        words_at: (35, 8),
        words: ["SHE CAN HEAR YOU NOW", "SHE HEARD ME TOO", "IT IS ALL COMING DOWN", "DID YOU THINK IT WOULD WAIT?"],
        ..EMPTY
    },
    Room {
        spool: Some((36, 13)),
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

/// The same rooms, woven another way. Which you get changes with every death.
/// The words, and what the room asks of you, stay as they were.
pub static OTHERS: [(usize, Room); 8] = [
    (1, Room {
        walls: &[(8, 9, 3, 4), (16, 3, 3, 4), (16, 15, 3, 4), (26, 9, 3, 4)],
        motes: &[(17, 11)],
        snips: &[(22, 10), (32, 5)],
        knots: &[(27, 17)],
        words_at: (22, 13),
        ..EMPTY
    }),
    (3, Room {
        spool: Some((34, 19)),
        walls: &[(25, 1, 2, 16), (18, 1, 2, 9)],
        spawn: (4, 17),
        exit: Some((36, 5)),
        motes: &[(32, 3)],
        snips: &[(21, 14), (33, 12)],
        plate: Some((13, 11)),
        door: Some((25, 17, 2, 4)),
        hold: 2.65,
        words_at: (12, 5),
        ..EMPTY
    }),
    (6, Room {
        law: Law { drift: 150.0, ..PLAIN },
        gaps: &[(9, 1, 4, 8), (9, 14, 4, 7), (18, 4, 5, 5), (18, 14, 5, 4), (28, 8, 4, 7)],
        knots: &[(21, 11), (30, 4)],
        motes: &[(20, 2), (35, 18)],
        words_at: (25, 12),
        ..EMPTY
    }),
    (7, Room {
        spool: Some((21, 3)),
        walls: &[(8, 1, 2, 13), (16, 8, 2, 13), (24, 1, 2, 13), (31, 8, 2, 13)],
        spawn: (4, 4),
        exit: Some((36, 17)),
        motes: &[(12, 3), (28, 19)],
        law: Law { blind: true, ..PLAIN },
        snips: &[(13, 7), (21, 6), (20, 16), (28, 5)],
        knots: &[(20, 11), (28, 9)],
        words_at: (12, 13),
        ..EMPTY
    }),
    (9, Room {
        law: Law { tide: 125.0, ..PLAIN },
        walls: &[(9, 7, 2, 14), (16, 1, 2, 14), (23, 7, 2, 14), (30, 1, 2, 14)],
        gaps: &[(11, 9, 5, 3)],
        spawn: (4, 18),
        exit: Some((36, 4)),
        snips: &[(20, 9)],
        jaws: &[(31, 17)],
        motes: &[(13, 19), (27, 4)],
        words_at: (20, 13),
        ..EMPTY
    }),
    (11, Room {
        walls: &[(10, 5, 2, 12), (20, 1, 2, 9), (20, 13, 2, 8), (30, 5, 2, 12)],
        moths: &[(15, 11), (25, 4)],
        law: Law { order: true, ..PLAIN },
        knots: &[(25, 18), (15, 4), (35, 4)],
        motes: &[(15, 18), (6, 4)],
        words_at: (25, 11),
        ..EMPTY
    }),
    (17, Room {
        walls: &[(9, 4, 2, 5), (9, 13, 2, 5), (18, 9, 4, 4), (30, 4, 2, 5), (30, 13, 2, 5)],
        law: Law { drift: 120.0, ..PLAIN },
        exit: Some((37, 11)),
        needles: &[(14, 19), (25, 3)],
        irons: &[(14, 13), (25, 9)],
        moths: &[(34, 5)],
        knots: &[(20, 5), (20, 17)],
        motes: &[(6, 19), (35, 18), (26, 19)],
        words_at: (20, 7),
        ..EMPTY
    }),
    (19, Room {
        law: Law { blind: true, order: true, song: true, ..PLAIN },
        walls: &[(19, 1, 2, 5), (19, 16, 2, 5)],
        hands: &[((13, 11), 5.5, 1.0), ((27, 11), 5.5, -1.0)],
        knots: &[(13, 7), (27, 15), (27, 7), (13, 15)],
        motes: &[(20, 11), (35, 4)],
        words_at: (20, 14),
        ..EMPTY
    }),
];

/// Every layout there is: 0 to 23 in order, then the others.
pub const LAYOUTS: usize = ALL.len() + OTHERS.len();

pub fn lay(id: usize) -> &'static Room {
    if id < ALL.len() { &ALL[id] } else { &OTHERS[id - ALL.len()].1 }
}

/// The layout of `room` in a life woven this way.
pub fn place(room: usize, woven: u32) -> usize {
    OTHERS.iter().position(|o| o.0 == room && woven >> room & 1 == 1).map_or(room, |i| ALL.len() + i)
}

/// The first life walks the cloth as it was. After that it is never quite the same.
pub fn weave(lives: u32) -> u32 {
    let bits = lives.wrapping_mul(0x9E37_79B1) >> 24;
    OTHERS.iter().enumerate().filter(|(i, _)| bits >> i & 1 == 1).fold(0, |w, (_, o)| w | 1 << o.0)
}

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
        || room.nook.as_ref().is_some_and(|n| n.wall(col, row))
}

pub fn inside(r: R, col: usize, row: usize) -> bool {
    let (x, y, w, h) = (r.0 as usize, r.1 as usize, r.2 as usize, r.3 as usize);
    col >= x && col < x + w && row >= y && row < y + h
}
