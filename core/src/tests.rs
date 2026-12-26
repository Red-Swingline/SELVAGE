use super::*;
use alloc::collections::VecDeque;
use life::Sample;
use rooms::{inside, is_wall, ALL};

const FRAME: f32 = 1.0 / 60.0;
type Node = (usize, usize);

/// Tile corners the player's body fits on.
fn open(room: usize, n: Node, door_shut: bool) -> bool {
    let def = &ALL[room];
    let (x, y) = n;
    x >= 1 && y >= 1 && x < COLS && y < ROWS
        && [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].iter().all(|&(c, r)| {
            !is_wall(def, c, r) && !(door_shut && def.door.is_some_and(|d| inside(d, c, r)))
        })
}

fn path(room: usize, from: Node, to: Node, door_shut: bool) -> Option<Vec<Node>> {
    let mut prev = vec![None; (COLS + 1) * (ROWS + 1)];
    let id = |n: Node| n.1 * (COLS + 1) + n.0;
    let mut q = VecDeque::from([from]);
    prev[id(from)] = Some(from);
    while let Some(n) = q.pop_front() {
        if n == to {
            let mut out = vec![n];
            let mut n = n;
            while n != from {
                n = prev[id(n)].unwrap();
                out.push(n);
            }
            out.reverse();
            return Some(out);
        }
        for m in [(n.0 + 1, n.1), (n.0 - 1, n.1), (n.0, n.1 + 1), (n.0, n.1 - 1)] {
            if open(room, m, door_shut) && prev[id(m)].is_none() {
                prev[id(m)] = Some(n);
                q.push_back(m);
            }
        }
    }
    None
}

fn u(p: (u8, u8)) -> Node {
    (p.0 as usize, p.1 as usize)
}

#[test]
fn every_room_can_be_passed_without_an_echo() {
    for (i, r) in ALL.iter().enumerate() {
        let Some(exit) = r.exit else { continue };
        let Some(plate) = r.plate else {
            for &goal in r.knots.iter().chain([&exit]) {
                assert!(path(i, u(r.spawn), u(goal), true).is_some(), "room {i}: {goal:?} blocked");
            }
            continue;
        };
        assert!(path(i, u(r.spawn), u(exit), true).is_none(), "room {i}: door does nothing");
        assert!(path(i, u(r.spawn), u(plate), true).is_some(), "room {i}: plate unreachable");
        // From the plate, running alone must beat the door, with little to spare.
        let door = r.door.unwrap();
        let p = path(i, u(plate), u(exit), false).unwrap();
        let steps = p.iter().position(|n| n.0 > door.0 as usize).unwrap();
        let run = steps as f32 * TILE / RUN;
        assert!(run < r.hold + 0.9, "room {i}: {run}s run, {}s door", r.hold);
        assert!(run > r.hold - 0.6, "room {i}: door is no threat ({run}s vs {}s)", r.hold);
    }
}

#[test]
fn nothing_stands_in_a_wall_or_on_the_player() {
    for (i, r) in ALL.iter().enumerate() {
        assert!(open(i, u(r.spawn), true), "room {i} spawn");
        for &p in r.motes.iter().chain(r.snips).chain(r.needles).chain(r.mimics).chain(r.knots).chain(r.plate.iter()).chain(r.exit.iter()) {
            assert!(open(i, u(p), true), "room {i}: {p:?} in a wall");
        }
        let (sx, sy) = at(r.spawn);
        for &p in r.snips.iter().chain(r.needles).chain(r.mimics).chain(r.moths) {
            let (x, y) = at(p);
            assert!(length(x - sx, y - sy) > 200.0, "room {i}: {p:?} too close to the start");
        }
        for &(a, b, _) in r.shears {
            for k in 0..=40 {
                let k = k as f32 / 40.0;
                let ((ax, ay), (bx, by)) = (at(a), at(b));
                let (x, y) = (ax + (bx - ax) * k, ay + (by - ay) * k);
                let (c, w) = ((x / TILE) as usize, ((y - TOP) / TILE) as usize);
                assert!(!is_wall(r, c, w), "room {i}: shear runs through a wall");
                assert!(length(x - sx, y - sy) > 70.0, "room {i}: shear hits the start");
            }
        }
    }
}

#[test]
fn every_word_can_be_written() {
    for w in ALL.iter().flat_map(|r| r.words) {
        assert!(w.chars().all(font::supported), "{w}");
    }
}

/// Walks the shortest path; `immortal` so only the route is on trial.
fn walk(g: &mut Game, seconds: f32) -> bool {
    let start = g.room;
    let mut route: Vec<Node> = Vec::new();
    let mut to_plate = ALL[start].plate.is_some();
    let mut knots: Vec<_> = ALL[start].knots.to_vec();
    for _ in 0..(seconds / FRAME) as i32 {
        let def = &ALL[g.room];
        if route.is_empty() {
            let here = ((g.p.x / TILE + 0.5) as usize, ((g.p.y - TOP) / TILE + 0.5) as usize);
            let goal = if let Some(&k) = knots.first() { k } else if to_plate { def.plate.unwrap() } else { def.exit.unwrap() };
            route = path(g.room, here, u(goal), to_plate).expect("route");
        }
        let (tx, ty) = (route[0].0 as f32 * TILE, route[0].1 as f32 * TILE + TOP);
        let (dir, d) = toward(g.position(), (tx, ty));
        if d < 12.0 {
            route.remove(0);
            if route.is_empty() {
                if knots.is_empty() {
                    to_plate = false;
                } else {
                    // Wait out the last pulse, then untie.
                    for _ in 0..40 {
                        g.update(FRAME, &Input::default());
                    }
                    g.update(FRAME, &Input { pulse: 1, ..Default::default() });
                    g.update(FRAME, &Input::default());
                    knots.remove(0);
                }
            }
            continue;
        }
        let k = (d / 24.0).clamp(0.4, 1.0);
        g.update(FRAME, &Input { move_x: dir.0 * k, move_y: dir.1 * k, ..Default::default() });
        if g.room != start {
            return true;
        }
    }
    false
}

/// Fight properly: dodge, then strike when it is spent.
fn fight(g: &mut Game) {
    for i in 0..60 * 240 {
        let Some(f) = &g.first else { return };
        let (dir, d) = toward(g.position(), (f.x, f.y));
        let strike = matches!(f.mood, Mood::Spent(_)) && d < 150.0;
        let k: f32 = if d > 110.0 { 1.0 } else { 0.3 };
        g.update(FRAME, &Input { move_x: dir.0 * k, move_y: dir.1 * k, dash: (strike && i % 2 == 0) as u32, ..Default::default() });
    }
    panic!("the First still stands with {}", g.first.as_ref().unwrap().hp);
}

fn go(g: &mut Game, x: f32, y: f32, seconds: f32) {
    for _ in 0..(seconds / FRAME) as i32 {
        if g.scene != Scene::Choice {
            return;
        }
        let (dir, _) = toward(g.position(), (x, y));
        // Swing wide of the pillars by holding the middle row.
        g.update(FRAME, &Input { move_x: dir.0, move_y: dir.1, ..Default::default() });
    }
}

fn whole_life(cut: bool, mend: bool) {
    let mut g = Game::new(None);
    let side = if cut { 1.0 } else { -1.0 };
    for _ in 0..120 {
        if g.scene == Scene::Title {
            g.update(FRAME, &Input { move_x: side, ..Default::default() });
        }
    }
    assert_eq!((g.scene, g.cut), (Scene::Play, cut));
    g.immortal = true;
    for room in 0..ALL.len() - 1 {
        assert_eq!(g.room, room);
        assert!(walk(&mut g, 60.0), "stuck in room {room} at {:?}, {} knots", g.position(), g.knots.len());
    }
    assert!(g.first.is_some());
    fight(&mut g);
    assert_eq!(g.scene, Scene::Choice);
    let (x, y) = at(if mend { (10, 11) } else { (30, 11) });
    go(&mut g, WIDTH / 2.0, y, 3.0);
    go(&mut g, x, y, 6.0);
    assert!(matches!(g.scene, Scene::Ending { mend: m, .. } if m == mend), "{:?}", g.scene);
    assert_eq!(g.save.first.is_some(), !mend);
    assert_eq!((g.save.wins, g.save.seen.count_ones()), (1, 1));
    for _ in 0..60 * 9 {
        g.update(FRAME, &Input::default());
        g.draw();
    }
    g.update(FRAME, &Input { dash: 1, ..Default::default() });
    assert_eq!(g.scene, Scene::Title);
}

#[test]
fn whole_life_mend_then_mend() {
    whole_life(false, true);
}
#[test]
fn whole_life_mend_then_cut() {
    whole_life(false, false);
}
#[test]
fn whole_life_cut_then_mend() {
    whole_life(true, true);
}
#[test]
fn whole_life_cut_then_cut() {
    whole_life(true, false);
}

#[test]
fn every_painting_opens() {
    for id in 1..=4 {
        let (w, h, px) = art::decode(id).expect("opens");
        assert_eq!((w, h, px.len()), (1600, 900, 1600 * 900 * 4));
    }
    assert!(art::decode(0).is_none() && art::decode(5).is_none());
}

#[test]
fn knots_hold_the_way_out_until_pulsed() {
    let mut g = Game::new(None);
    g.start(1);
    g.immortal = true;
    let still = Input::default();
    (g.p.x, g.p.y) = at(ALL[1].exit.unwrap());
    g.update(FRAME, &still);
    assert_eq!(g.room, 1, "laced shut");
    (g.p.x, g.p.y) = g.knots[0];
    g.update(FRAME, &Input { pulse: 1, ..still });
    assert!(g.knots.is_empty());
    (g.p.x, g.p.y) = at(ALL[1].exit.unwrap());
    g.update(FRAME, &still);
    assert_eq!(g.room, 2);
}

/// Stand in the first room until the torch dies.
fn burnt_out() -> Game {
    let mut g = Game::new(None);
    g.start(0);
    for _ in 0..60 * 6 {
        g.update(FRAME, &Input::default());
    }
    assert!(g.p.out && g.scene == Scene::Play);
    g
}

#[test]
fn a_dead_torch_needs_steady_strikes() {
    let strike = |gap: usize, tries: usize| {
        let mut g = burnt_out();
        for n in 1..=tries {
            g.update(FRAME, &Input { pulse: 1, ..Default::default() });
            for _ in 0..gap {
                g.update(FRAME, &Input::default());
            }
            if !g.p.out {
                return Some(n);
            }
        }
        None
    };
    let steady = strike(26, 12).expect("catches");
    assert!((4..=7).contains(&steady), "{steady} strikes");
    assert_eq!(strike(4, 40), None, "mashing never works");
    assert_eq!(strike(140, 12), None, "neither does dawdling");
    let mut g = burnt_out();
    for i in 0..60 {
        g.update(FRAME, &Input { move_x: 1.0, dash: i % 2, ..Default::default() });
    }
    assert!(g.p.out, "running is no help");
}

#[test]
fn the_dark_catches_up_in_the_end() {
    let mut g = burnt_out();
    let light = g.p.light;
    for _ in 0..60 * 5 {
        g.update(FRAME, &Input::default());
    }
    assert_eq!(g.p.light, light, "time to be afraid first");
    for _ in 0..60 * 90 {
        if matches!(g.scene, Scene::Dying(_)) {
            return;
        }
        g.update(FRAME, &Input::default());
    }
    panic!("nothing came");
}

#[test]
fn moths_drain_the_lit_and_ignore_the_dark() {
    let light_lost = |out: bool| {
        let mut g = Game::new(None);
        g.start(9);
        (g.moths[0].x, g.moths[0].y) = (g.p.x + 60.0, g.p.y);
        g.p.out = out;
        g.p.ember = if out { 0.0 } else { 1.0 };
        for _ in 0..80 {
            g.update(FRAME, &Input::default());
        }
        FULL - g.p.light
    };
    assert!(light_lost(false) > 6.0);
    assert!(light_lost(true) < 0.5);
}

#[test]
fn mimics_wait_then_run_and_a_pulse_stops_them() {
    let mut g = Game::new(None);
    g.start(10);
    let (x, y) = (g.mimics[0].x, g.mimics[0].y);
    (g.p.x, g.p.y) = (x - 100.0, y);
    for _ in 0..10 {
        g.update(FRAME, &Input::default());
    }
    assert!(g.mimics[0].warn > 0.0, "it gives itself away first");
    for _ in 0..20 {
        g.update(FRAME, &Input::default());
    }
    assert!(g.mimics[0].wake > 0.0);
    g.update(FRAME, &Input { pulse: 1, ..Default::default() });
    assert!(g.mimics[0].stun > 0.0);
}

#[test]
fn the_first_only_bleeds_when_spent() {
    for (mood, hurts) in [(Mood::Spent(0.8), true), (Mood::Drift(0.8), false), (Mood::Wind(0.3, DASHED), false)] {
        let mut g = Game::new(None);
        g.start(ALL.len() - 1);
        let f = g.first.as_mut().unwrap();
        f.mood = mood;
        let (x, y) = (f.x, f.y);
        (g.p.x, g.p.y) = (x - 90.0, y);
        for _ in 0..8 {
            g.update(FRAME, &Input { move_x: 1.0, dash: 1, ..Default::default() });
        }
        assert_eq!(g.first.as_ref().unwrap().hp < foes::FIRST_HP, hurts, "{mood:?}");
    }
}

#[test]
fn a_save_from_the_first_version_still_loads() {
    let life = Life { rooms: vec![vec![Sample { x: 5, y: 6, flags: PULSED }; 9]; 10] };
    let new = Save { lives: 4, wins: 1, seen: 0, first: Some(life.clone()), recent: vec![life.clone()] };
    let mut b = new.to_bytes();
    b.truncate(b.len() - 4);
    b[3] = b'1';
    b.remove(12); // `seen` did not exist
    let sum = b.iter().fold(0x811C_9DC5u32, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193));
    b.extend(sum.to_le_bytes());
    let old = Save::from_bytes(&b).expect("loads");
    assert_eq!((old.lives, old.wins, old.first), (4, 1, Some(life)));
    assert_eq!(old.recent[0].rooms.len(), 9);
}

#[test]
fn death_restarts_and_leaves_an_echo() {
    let mut g = Game::new(None);
    g.start(0);
    for i in 0..90 {
        g.update(FRAME, &Input { move_x: 1.0, pulse: (i == 40) as u32, ..Default::default() });
    }
    let fell = g.position();
    g.hurt(500.0, (0.0, 0.0));
    assert!(matches!(g.scene, Scene::Dying(_)) && g.save_dirty);
    assert!(g.save.first.is_some() && g.save.lives == 1);
    for _ in 0..60 * 3 {
        g.update(FRAME, &Input::default());
    }
    assert_eq!((g.scene, g.room, g.echoes.len()), (Scene::Play, 0, 1));
    let motes = g.motes.len();
    let mut pulsed = false;
    for _ in 0..60 * 3 {
        g.update(FRAME, &Input::default());
        pulsed |= g.waves.iter().any(|w| w.voice == Voice::Echo);
    }
    assert!(pulsed, "the echo repeats its shockwave");
    // It falls where you fell, and leaves light there.
    assert!(g.echoes[0].gone && g.motes.len() == motes + 1);
    let m = g.motes.last().unwrap();
    assert!(length(m.x - fell.0, m.y - fell.1) < 12.0);
}

#[test]
fn only_three_echoes_follow_but_the_first_is_kept() {
    let mut g = Game::new(None);
    for i in 0..6 {
        g.start(0);
        for _ in 0..20 + i * 5 {
            g.update(FRAME, &Input { move_x: 1.0, ..Default::default() });
        }
        g.hurt(500.0, (0.0, 0.0));
    }
    assert_eq!(g.save.recent.len(), 3);
    let len = |l: &Life| l.rooms[0].len();
    assert!(len(g.save.first.as_ref().unwrap()) < len(&g.save.recent[0]));
}

#[test]
fn an_echo_holds_the_door() {
    let mut g = Game::new(None);
    let (x, y) = at(ALL[3].plate.unwrap());
    let s = Sample { x: x as i16, y: y as i16, flags: 0 };
    let mut rooms = vec![Vec::new(); 3];
    rooms.push(vec![s; 900]);
    g.save.recent.push(Life { rooms });
    g.start(3);
    for _ in 0..60 * 5 {
        g.update(FRAME, &Input::default());
    }
    assert!(g.pressed && !g.door_shut());
}

#[test]
fn sneaking_is_silent_and_running_is_not() {
    let alerted = |sneak: u32| {
        let mut g = Game::new(None);
        g.start(1);
        g.immortal = true;
        let (sx, sy) = (g.snips[0].x, g.snips[0].y);
        (g.p.x, g.p.y) = (sx - 118.0, sy);
        for _ in 0..12 {
            g.update(FRAME, &Input { move_y: -1.0, sneak, ..Default::default() });
        }
        g.snips[0].alert > 0.0
    };
    assert!(!alerted(1));
    assert!(alerted(0));
}

#[test]
fn a_pulse_costs_light_wakes_things_and_never_kills() {
    let mut g = Game::new(None);
    g.start(1);
    g.update(FRAME, &Input { pulse: 1, ..Default::default() });
    assert!(g.p.light < FULL && g.snips.iter().all(|s| s.alert > 0.0));
    g.p.light = PULSE_COST;
    g.immortal = true;
    for _ in 0..60 {
        g.update(FRAME, &Input::default());
    }
    g.immortal = false;
    g.p.light = 5.0;
    g.update(FRAME, &Input { pulse: 1, ..Default::default() });
    assert_eq!((g.p.light, g.scene), (1.0, Scene::Play));
}

#[test]
fn dashing_kills_a_snip_and_touching_one_hurts() {
    for dash in [1, 0] {
        let mut g = Game::new(None);
        g.start(1);
        let n = g.snips.len();
        (g.p.x, g.p.y) = (g.snips[0].x - 80.0, g.snips[0].y);
        for _ in 0..25 {
            g.update(FRAME, &Input { move_x: 1.0, dash, ..Default::default() });
        }
        assert_eq!(g.snips.len() < n, dash == 1);
        assert_eq!(g.p.light < FULL, dash == 0);
    }
}

#[test]
fn the_first_fights_with_your_rhythm() {
    let mut life = Life { rooms: vec![Vec::new()] };
    for i in 0..200 {
        life.record(0.0, 0.0, if i % 30 == 29 { if i % 60 == 59 { PULSED } else { DASHED } } else { 0 });
    }
    let m = life.moves();
    assert_eq!(m.len(), 6);
    assert_eq!((m[0].1, m[1].1), (DASHED, PULSED));
    assert!((m[1].0 - 1.0).abs() < 0.01);
    assert!(Life::default().moves().len() >= 4);
}

#[test]
fn saves_survive_a_round_trip_and_reject_damage() {
    let mut save = Save { lives: 7, wins: 1, seen: 5, ..Default::default() };
    let life = Life { rooms: vec![vec![Sample { x: -3, y: 700, flags: 3 }; 40], vec![]] };
    save.first = Some(life.clone());
    save.recent = vec![life; 3];
    let bytes = save.to_bytes();
    assert_eq!(Save::from_bytes(&bytes), Some(save));
    for cut in 0..bytes.len() {
        assert!(Save::from_bytes(&bytes[..cut]).is_none());
    }
    for i in 0..bytes.len() {
        let mut b = bytes.clone();
        b[i] ^= 0x55;
        assert!(Save::from_bytes(&b).is_none());
    }
    assert_eq!(Game::new(Some(b"junk")).save, Save::default());
}

#[test]
fn sound_is_clean_and_never_runs_away() {
    use Sfx::*;
    let mut s = Synth::new();
    let mut buf = vec![0i16; 9600];
    (s.danger, s.light) = (1.0, 0.1);
    for round in 0..60 {
        for x in [Step, Dash, Pulse, Kill, Hurt, Death, Mote, Alert, Aim, Fire, Plate, Seam, Clash, Refuse, Bell, Strike, Catch, Breath] {
            if round < 20 {
                s.play(x, 0.5);
            }
        }
        s.render(&mut buf);
    }
    let peak = buf.iter().map(|v| (*v as i32).abs()).max().unwrap();
    assert!(peak > 200 && peak < 22_000, "peak {peak} after the noise dies down");
}

/// Button mashing in every room, with bad values and long hitches.
fn chaos(rooms: core::ops::Range<usize>) {
    for room in rooms {
        let mut g = Game::new(None);
        g.start(room);
        g.rng = 77 + room as u32;
        g.cut = room % 2 == 1;
        let mut r = Game::new(None);
        for i in 0..1500 {
            let mut input = Input { move_x: r.random() * 4.0 - 2.0, move_y: r.random() * 4.0 - 2.0, ..Default::default() };
            input.dash = (r.random() < 0.3) as u32;
            input.pulse = (r.random() < 0.1) as u32;
            input.sneak = (r.random() < 0.2) as u32;
            if i % 97 == 0 {
                input.move_x = f32::NAN;
            }
            g.update(if i % 200 == 0 { 3.0 } else { FRAME }, &input);
            let (x, y) = g.position();
            assert!(!g.box_blocked(x, y, HALF - 1.0) || g.room_door().is_some(), "room {room}: in a wall at {x},{y}");
            if i % 5 == 0 {
                g.draw();
                let f = &g.frame;
                assert!(f.vertices.iter().all(|v| v.x.is_finite() && v.y.is_finite()));
                assert!(f.indices.iter().all(|&i| (i as usize) < f.vertices.len()));
                assert_eq!(f.batches.iter().map(|b| b.index_count).sum::<u32>() as usize, f.indices.len());
                assert!(f.vertices.len() < 40_000);
            }
        }
    }
}

#[test]
fn chaos_a() {
    chaos(0..5);
}
#[test]
fn chaos_b() {
    chaos(5..10);
}
#[test]
fn chaos_c() {
    chaos(10..15);
}
#[test]
fn chaos_d() {
    chaos(15..20);
}
