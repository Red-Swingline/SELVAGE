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
        if r.door.is_none() {
            for &goal in r.knots.iter().chain(r.irons).chain([&exit]) {
                assert!(path(i, u(r.spawn), u(goal), true).is_some(), "room {i}: {goal:?} blocked");
            }
            continue;
        }
        assert!(path(i, u(r.spawn), u(exit), true).is_none(), "room {i}: door does nothing");
        assert!(path(i, u(r.spawn), u(exit), false).is_some(), "room {i}: no way out");
        let Some(plate) = r.plate else { continue };
        for p in [plate].into_iter().chain(r.law.husk) {
            assert!(path(i, u(r.spawn), u(p), true).is_some(), "room {i}: plate unreachable");
        }
        // From the last plate, running alone must beat the door, with little to spare.
        let door = r.door.unwrap();
        let p = path(i, u(r.law.husk.unwrap_or(plate)), u(exit), false).unwrap();
        let steps = p.iter().position(|n| n.0 > door.0 as usize).unwrap();
        let run = steps as f32 * TILE / RUN;
        assert!(run < r.hold + 0.9, "room {i}: {run}s run, {}s door", r.hold);
        assert!(run > r.hold - 0.6, "room {i}: door is no threat ({run}s vs {}s)", r.hold);
        if let Some(q) = r.law.husk {
            let between = path(i, u(plate), u(q), true).unwrap().len() as f32 * TILE / RUN;
            assert!(between < HUSK - 2.5, "room {i}: the husk won't last {between}s");
        }
    }
}

fn over_gap(r: &rooms::Room, p: (u8, u8)) -> bool {
    let (x, y) = u(p);
    [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].iter().any(|&(c, w)| r.gaps.iter().any(|&g| inside(g, c, w)))
}

#[test]
fn every_gap_can_be_dashed() {
    for (i, r) in ALL.iter().enumerate().filter(|(_, r)| !r.gaps.is_empty()) {
        // Flood over firm ground, leaping at most five tiles in a line.
        let firm = |n: Node| open(i, n, true) && !over_gap(r, (n.0 as u8, n.1 as u8));
        let mut seen = vec![false; (COLS + 1) * (ROWS + 1)];
        let mut q = vec![u(r.spawn)];
        while let Some(n) = q.pop() {
            if core::mem::replace(&mut seen[n.1 * (COLS + 1) + n.0], true) {
                continue;
            }
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                for k in 1..=5 {
                    let m = ((n.0 as i32 + dx * k) as usize, (n.1 as i32 + dy * k) as usize);
                    if !open(i, m, true) {
                        break;
                    }
                    if firm(m) {
                        q.push(m);
                        break;
                    }
                }
            }
        }
        for &p in r.knots.iter().chain(r.motes).chain(&r.exit).chain([&r.spawn]) {
            let n = u(p);
            assert!(seen[n.1 * (COLS + 1) + n.0], "room {i}: {p:?} is over nothing, or out of reach");
        }
    }
    // And with a real body: run at the first gap and leap.
    let mut g = Game::new(None);
    g.start(4);
    let mut leapt = false;
    for _ in 0..90 {
        let dash = g.p.x > 9.0 * TILE - 22.0 && !leapt;
        leapt |= dash;
        g.update(FRAME, &Input { move_x: 1.0, dash: dash as u32, ..Default::default() });
        if g.p.x > 12.5 * TILE {
            break;
        }
    }
    assert!(g.p.x > 12.0 * TILE && g.p.light == FULL, "{} {}", g.p.x, g.p.light);
}

#[test]
fn walking_into_a_gap_costs_you_and_puts_you_back() {
    let mut g = Game::new(None);
    g.start(4);
    for _ in 0..60 {
        g.update(FRAME, &Input { move_x: 1.0, ..Default::default() });
        if g.p.light < FULL {
            break;
        }
    }
    assert!(g.p.light < FULL && g.p.x < 9.0 * TILE && !g.hole(g.p.x, g.p.y));
    // Still leaning on the stick a second and a half later must not be fatal.
    for _ in 0..90 {
        g.update(FRAME, &Input { move_x: 1.0, ..Default::default() });
    }
    assert!(g.scene == Scene::Play && g.p.light > 40.0, "{}", g.p.light);
}

#[test]
fn the_tide_can_be_outrun() {
    for (i, r) in ALL.iter().enumerate().filter(|(_, r)| r.law.tide > 0.0) {
        let p = path(i, u(r.spawn), u(r.exit.unwrap()), true).unwrap();
        let mut worst = f32::MAX;
        for (k, n) in p.iter().enumerate() {
            let t = k as f32 * TILE / RUN;
            worst = worst.min(n.0 as f32 * TILE - (t * r.law.tide - 260.0));
        }
        // Close enough to feel, far enough for one mistake.
        println!("room {i}: margin {worst}");
        assert!((70.0..330.0).contains(&worst), "room {i}: margin {worst}");
    }
}

#[test]
fn nothing_stands_in_a_wall_or_on_the_player() {
    for (i, r) in ALL.iter().enumerate() {
        assert!(open(i, u(r.spawn), true), "room {i} spawn");
        for &p in r.motes.iter().chain(r.snips).chain(r.needles).chain(r.mimics).chain(r.knots).chain(r.irons).chain(r.jaws).chain(r.plate.iter()).chain(r.law.husk.iter()).chain(r.law.mirror.iter()).chain(r.exit.iter()) {
            assert!(open(i, u(p), true), "room {i}: {p:?} in a wall");
        }
        let (sx, sy) = at(r.spawn);
        for &p in r.snips.iter().chain(r.needles).chain(r.mimics).chain(r.moths) {
            let (x, y) = at(p);
            assert!(length(x - sx, y - sy) > 200.0, "room {i}: {p:?} too close to the start");
        }
        for &j in r.jaws {
            assert!(length(at(j).0 - sx, at(j).1 - sy) > 150.0, "room {i}: jaws at the start");
        }
        for &(p, reach, _) in r.hands {
            let (px, py) = at(p);
            assert!(length(px - sx, py - sy) > reach * TILE + 25.0, "room {i}: hand sweeps the start");
        }
        if r.law.order {
            for (n, &a) in r.knots.iter().enumerate() {
                for &b in &r.knots[n + 1..] {
                    let ((ax, ay), (bx, by)) = (at(a), at(b));
                    assert!(length(ax - bx, ay - by) > 200.0, "room {i}: knots too close to tell apart");
                }
            }
        }
        for (a, b) in r.shears.iter().map(|s| (s.0, s.1)).chain(r.stalkers.iter().copied()) {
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

fn here(x: f32, y: f32) -> Node {
    ((x / TILE + 0.5) as usize, ((y - TOP) / TILE + 0.5) as usize)
}

fn idle(g: &mut Game, frames: usize) {
    for _ in 0..frames {
        g.update(FRAME, &Input::default());
    }
}

fn shout(g: &mut Game) {
    idle(g, 40);
    g.update(FRAME, &Input { pulse: 1, ..Default::default() });
    g.update(FRAME, &Input::default());
}

/// Walk one leg. False if it cannot be done in time.
fn leg(g: &mut Game, to: Node) -> bool {
    let start = g.room;
    let (tx, ty) = (to.0 as f32 * TILE, to.1 as f32 * TILE + TOP);
    for _ in 0..60 * 8 {
        let (dir, d) = toward(g.position(), (tx, ty));
        if d < 9.0 || g.room != start {
            return true;
        }
        // Lean against the wind.
        let (wx, wy) = g.wind();
        let v = (d * 9.0).clamp(170.0, 295.0);
        g.update(FRAME, &Input { move_x: (dir.0 * v - wx) / RUN, move_y: (dir.1 * v - wy) / RUN, ..Default::default() });
    }
    false
}

fn walk_to(g: &mut Game, to: Node, door_shut: bool) -> bool {
    let start = g.room;
    // The nearest open corner: wind may have us up against a wall.
    let (x, y) = g.position();
    let near = |n: &Node| length(n.0 as f32 * TILE - x, n.1 as f32 * TILE + TOP - y);
    let from = (0..=COLS).flat_map(|c| (0..=ROWS).map(move |r| (c, r))).filter(|&n| open(start, n, door_shut)).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
    let Some(route) = path(g.room, from, to, door_shut) else { return false };
    route.into_iter().all(|n| g.room != start || leg(g, n))
}

/// A place to stand so that a needle's shot passes through the iron.
fn behind(g: &Game, iron: (f32, f32)) -> Option<Node> {
    let mut best = None;
    for n in &g.needles {
        for row in 1..ROWS {
            for col in 1..COLS {
                let (x, y) = (col as f32 * TILE, row as f32 * TILE + TOP);
                let (dir, d) = toward((n.x, n.y), (x, y));
                let (ix, iy) = (iron.0 - n.x, iron.1 - n.y);
                let (along, off) = (ix * dir.0 + iy * dir.1, (ix * dir.1 - iy * dir.0).abs());
                let clear = (0..(d / 8.0) as usize).all(|k| !g.blocked(n.x + dir.0 * k as f32 * 8.0, n.y + dir.1 * k as f32 * 8.0));
                if open(g.room, (col, row), true) && along > 0.0 && along + 45.0 < d && d > 200.0 && d < 740.0 && off < 12.0 && clear {
                    best = Some((col, row));
                }
            }
        }
    }
    best
}

/// Moves that bring the reflection to its seat, without ever meeting it.
fn seat_twin(room: usize, me: Node, twin: Node, seat: Node) -> Option<Vec<Node>> {
    let w = COLS + 1;
    let id = |a: Node, b: Node| (a.1 * w + a.0) * w * (ROWS + 1) + b.1 * w + b.0;
    let mut prev: std::collections::HashMap<usize, (Node, Node)> = Default::default();
    let mut q = VecDeque::from([(me, twin)]);
    prev.insert(id(me, twin), (me, twin));
    while let Some((a, b)) = q.pop_front() {
        if b == seat {
            let mut out = vec![a];
            let (mut a, mut b) = (a, b);
            while (a, b) != (me, twin) {
                (a, b) = prev[&id(a, b)];
                out.push(a);
            }
            out.reverse();
            return Some(out);
        }
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let go = |n: Node, dx: i32, dy: i32| ((n.0 as i32 + dx) as usize, (n.1 as i32 + dy) as usize);
            let na = go(a, dx, dy);
            if !open(room, na, true) {
                continue;
            }
            let nb = go(b, -dx, dy);
            let nb = if open(room, nb, true) { nb } else { b };
            if na.0.abs_diff(nb.0) + na.1.abs_diff(nb.1) > 1 && !prev.contains_key(&id(na, nb)) {
                prev.insert(id(na, nb), (a, b));
                q.push_back((na, nb));
            }
        }
    }
    None
}

/// Solve the room the way it asks to be solved.
fn solve(g: &mut Game) -> Result<(), String> {
    let room = g.room;
    let def = &ALL[room];
    let done = |ok: bool, what: &str| if ok { Ok(()) } else { Err(format!("room {room}: {what}")) };
    if g.maw.is_some() {
        hunt(g);
    }
    for &i in def.irons {
        let i = at(i);
        for _ in 0..4 {
            if !g.irons.contains(&i) {
                break;
            }
            let spot = behind(g, i).ok_or(format!("room {room}: no shot through {i:?}"))?;
            done(walk_to(g, spot, true), "cannot stand behind the iron")?;
            shout(g);
            idle(g, 130);
        }
        done(!g.irons.contains(&i), "iron holds")?;
    }
    for &k in def.knots {
        done(walk_to(g, u(k), true), "knot out of reach")?;
        shout(g);
        done(!g.knots.contains(&at(k)), "knot holds")?;
    }
    if let Some(seat) = def.law.mirror {
        let t = g.twin.as_ref().unwrap();
        let way = seat_twin(room, here(g.p.x, g.p.y), here(t.x, t.y), u(seat)).ok_or("it can never sit")?;
        assert!(way.len() > 25, "too easy: {} steps", way.len());
        for n in way {
            leg(g, n);
        }
        done(g.twin.as_ref().unwrap().seated, "it will not sit")?;
    }
    if let Some(p) = def.plate {
        done(walk_to(g, u(p), true), "plate out of reach")?;
        if let Some(q) = def.law.husk {
            shout(g);
            done(walk_to(g, u(q), true) && g.pressed, "husk does not hold")?;
        }
    }
    done(!g.laced(), "still laced")?;
    walk_to(g, u(def.exit.unwrap()), false);
    done(g.room == room + 1, "never left")
}

/// Wait for the great shears to bury themselves, then go for the pin.
fn hunt(g: &mut Game) {
    for i in 0..60 * 120 {
        let Some(m) = &g.maw else { return };
        let (dir, d) = toward(g.position(), (m.x, m.y));
        let stuck = matches!(m.hunt, foes::Hunt::Stuck(_));
        let go = if stuck && d > 90.0 { 1.0 } else { 0.0 };
        g.update(FRAME, &Input { move_x: dir.0 * go, move_y: dir.1 * go, pulse: (stuck && d < 120.0 && i % 2 == 0) as u32, ..Default::default() });
    }
    panic!("the shears still turn");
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
        if let Err(e) = solve(&mut g) {
            panic!("{e}, at {:?}", g.position());
        }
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
        g.start(11);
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
    g.start(12);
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
fn saves_from_older_versions_still_load() {
    let life = Life { rooms: vec![vec![Sample { x: 5, y: 6, flags: PULSED }; 9]; 10] };
    let new = Save { lives: 4, wins: 1, seen: 0, first: Some(life.clone()), recent: vec![life.clone()] };
    for version in [b'1', b'2'] {
        let mut b = new.to_bytes();
        b.truncate(b.len() - 4);
        b[3] = version;
        if version == b'1' {
            b.remove(12); // `seen` did not exist
        }
        let sum = b.iter().fold(0x811C_9DC5u32, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193));
        b.extend(sum.to_le_bytes());
        let old = Save::from_bytes(&b).expect("loads");
        assert_eq!((old.lives, old.wins, old.first), (4, 1, Some(life.clone())));
        assert!(old.recent.is_empty(), "the rooms they walked have moved");
    }
}

#[test]
fn jaws_hear_running_and_miss_sneaking() {
    let light = |sneak: u32| {
        let mut g = Game::new(None);
        g.start(8);
        g.snips.clear();
        (g.p.x, g.p.y) = (g.jaws[0].x - 170.0, g.jaws[0].y);
        for _ in 0..if sneak == 1 { 110 } else { 60 } {
            g.update(FRAME, &Input { move_x: 1.0, sneak, ..Default::default() });
        }
        g.p.light
    };
    assert_eq!(light(1), FULL);
    assert!(light(0) < FULL);
}

#[test]
fn stalkers_go_to_the_last_thing_they_heard() {
    let mut g = Game::new(None);
    g.start(2);
    let rail = g.stalkers[0].a.0;
    for y in [150.0, 600.0] {
        (g.p.x, g.p.y) = (rail - 100.0, y);
        g.p.pulse_wait = 0.0;
        g.update(FRAME, &Input { pulse: 1, ..Default::default() });
        idle(&mut g, 100);
        assert!((g.stalkers[0].at().1 - y).abs() < 25.0, "{}", g.stalkers[0].at().1);
    }
}

#[test]
fn loud_noise_turns_the_hands_back() {
    let mut g = Game::new(None);
    g.start(15);
    g.immortal = true;
    idle(&mut g, 90);
    let was = g.hands[0].speed;
    g.update(FRAME, &Input { pulse: 1, ..Default::default() });
    idle(&mut g, 90);
    assert!(was * g.hands[0].speed < 0.0);
}

#[test]
fn counted_knots_retie_when_taken_out_of_turn() {
    let mut g = Game::new(None);
    g.start(11);
    g.immortal = true;
    for (nth, left) in [(0, 2), (2, 3), (0, 2), (1, 1), (2, 0)] {
        (g.p.x, g.p.y) = at(ALL[11].knots[nth]);
        shout(&mut g);
        assert_eq!(g.knots.len(), left, "after knot {nth}");
    }
}

#[test]
fn needles_cannot_be_broken_while_there_is_iron() {
    let mut g = Game::new(None);
    g.start(5);
    let n = g.needles.len();
    (g.p.x, g.p.y) = (g.needles[0].x - 70.0, g.needles[0].y);
    for _ in 0..12 {
        g.update(FRAME, &Input { move_x: 1.0, dash: 1, ..Default::default() });
    }
    assert_eq!(g.needles.len(), n);
}

#[test]
fn nothing_cuts_through_your_reflection() {
    let mut g = Game::new(None);
    g.start(13);
    (g.p.x, g.p.y) = (260.0, 600.0);
    let t = g.twin.as_mut().unwrap();
    (t.x, t.y) = (330.0, 600.0);
    for _ in 0..12 {
        g.update(FRAME, &Input { move_x: 1.0, dash: 1, ..Default::default() });
    }
    assert!(g.p.light < FULL);
}

#[test]
fn the_shears_are_only_open_when_stuck() {
    for (hunt, hurts) in [(foes::Hunt::Stuck(1.0), true), (foes::Hunt::Hover(1.0), false), (foes::Hunt::Aim(0.5), false)] {
        let mut g = Game::new(None);
        g.start(10);
        let m = g.maw.as_mut().unwrap();
        m.hunt = hunt;
        let (x, y) = (m.x, m.y);
        (g.p.x, g.p.y) = (x - 90.0, y);
        g.update(FRAME, &Input { pulse: 1, ..Default::default() });
        assert_eq!(g.maw.as_ref().unwrap().hp < MAW_HP, hurts, "{hunt:?}");
    }
}

#[test]
fn death_restarts_and_leaves_an_echo() {
    let mut g = Game::new(None);
    g.start(0);
    for i in 0..90 {
        g.update(FRAME, &Input { move_x: 1.0, pulse: (i == 40) as u32, ..Default::default() });
    }
    let fell = g.position();
    g.cap = QUARTER;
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
        g.cap = QUARTER;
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
    chaos(0..4);
}
#[test]
fn chaos_b() {
    chaos(4..8);
}
#[test]
fn chaos_c() {
    chaos(8..12);
}
#[test]
fn chaos_d() {
    chaos(12..16);
}
#[test]
fn chaos_e() {
    chaos(16..20);
}
#[test]
fn chaos_f() {
    chaos(20..24);
}

/// Plays rooms for real, no immortality, and saves the button presses for the
/// PC build's `--play`: `TAPES=dir cargo test -p game-core tapes -- --ignored`
#[test]
#[ignore]
fn tapes() {
    let dir = std::env::var("TAPES").expect("TAPES=dir");
    let keep = |g: &Game, name: &str| {
        let line = |i: &Input| format!("{} {} {} {} {}\n", i.move_x, i.move_y, i.dash, i.pulse, i.sneak);
        std::fs::write(format!("{dir}/{name}"), g.tape.iter().map(line).collect::<String>()).unwrap();
        println!("{name}: {} frames, room {}, {:?}, light {}", g.tape.len(), g.room, g.scene, g.p.light);
    };
    for room in [1, 2, 5, 7, 8, 9, 10, 11, 13, 14, 15, 18, 19] {
        let mut g = Game::new(None);
        g.cut = room % 2 == 0;
        g.start(room);
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| solve(&mut g)));
        println!("{end:?}");
        keep(&g, &format!("{room}"));
    }
    // Rooms with holes want leaping: run right, dash at every edge.
    for room in [4, 16, 21] {
        let mut g = Game::new(None);
        g.start(room);
        for i in 0..700 {
            let edge = g.hole(g.p.x + 34.0, g.p.y) && !g.hole(g.p.x, g.p.y);
            let wall = g.box_blocked(g.p.x + 20.0, g.p.y, HALF);
            let bob = if wall { if (i / 90) % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
            g.update(FRAME, &Input { move_x: 1.0, move_y: bob, dash: (edge && g.p.dash_wait <= 0.0) as u32, pulse: (i % 150 == 20) as u32, ..Default::default() });
            if g.room != room {
                break;
            }
        }
        keep(&g, &format!("{room}"));
    }
    keep(&stroll(), "calm4");
    // Two lives given to the dark, then a third in their company.
    let mut g = Game::new(None);
    g.start(0);
    for life in 0..3 {
        for i in 0..170 {
            let a = i as f32 * 0.02 + life as f32;
            g.update(FRAME, &Input { move_x: 0.75 + 0.2 * cosf(a), move_y: sinf(a * 2.0) * (life as f32 - 0.6), pulse: (i == 60 + life * 12) as u32, ..Default::default() });
        }
        while life < 2 && g.save.lives == life as u32 {
            g.update(FRAME, &Input::default());
        }
        while matches!(g.scene, Scene::Dying(_)) {
            g.update(FRAME, &Input::default());
        }
    }
    keep(&g, "0");
}

#[test]
fn the_title_names_the_controls_for_what_you_hold() {
    let count = |device: u32| {
        let mut g = Game::new(None);
        g.update(FRAME, &Input { device, ..Default::default() });
        g.draw();
        assert!(g.frame.vertices.iter().all(|v| v.x.is_finite()));
        g.frame.vertices.len()
    };
    let (keys, pad, switch) = (count(KEYBOARD), count(GAMEPAD), count(SWITCH));
    assert!(keys != switch && pad != switch);
    assert!("WASD SPACE SHIFT ESC STICK LB START +".chars().all(font::supported));
}

#[test]
fn the_first_room_asks_for_each_button_once() {
    for device in [KEYBOARD, GAMEPAD, SWITCH] {
        let mut g = Game::new(None);
        g.start(0);
        let hold = |g: &mut Game, i: Input, frames: usize| {
            for _ in 0..frames {
                g.update(FRAME, &Input { device, ..i });
                g.draw();
            }
        };
        let walk = Input { move_x: 0.6, ..Default::default() };
        for (step, input) in [walk, Input { dash: 1, ..Default::default() }, Input { pulse: 1, ..Default::default() }, Input { sneak: 1, ..walk }].into_iter().enumerate() {
            assert_eq!(g.lesson(), Some(step));
            hold(&mut g, input, 40);
            hold(&mut g, Input::default(), 2);
        }
        assert_eq!(g.lesson(), None);
        // Dying does not send you back to school.
        g.start(0);
        assert_eq!(g.lesson(), None);
    }
}

/// The room where the floor goes, at an ordinary pace: one long S, two pulses,
/// two dashes. No tricks, and nobody is immortal.
fn stroll() -> Game {
    let mut g = Game::new(None);
    g.cut = true;
    g.start(4);
    idle(&mut g, 90);
    // Where to run (in tiles), then what to press on arriving.
    let steps = [(8.2, 5.0, 'd'), (15.0, 5.0, 'p'), (17.4, 6.2, ' '), (18.0, 10.6, ' '), (23.0, 11.0, ' '), (24.6, 15.0, 'p'), (26.6, 14.6, ' '), (27.2, 11.4, 'd'), (36.0, 11.0, ' ')];
    for (tx, ty, then) in steps {
        let to = (tx * TILE, ty * TILE + TOP);
        for _ in 0..240 {
            let (dx, dy) = (to.0 - g.p.x, to.1 - g.p.y);
            let far = length(dx, dy);
            if far < 14.0 || g.room != 4 {
                break;
            }
            g.update(FRAME, &Input { move_x: dx / far, move_y: dy / far, device: SWITCH, ..Default::default() });
        }
        for _ in 0..if then == ' ' { 0 } else { 8 } {
            g.update(FRAME, &Input { move_x: 1.0, dash: (then == 'd') as u32, pulse: (then == 'p') as u32, device: SWITCH, ..Default::default() });
        }
    }
    g
}

#[test]
fn the_breaking_floor_can_be_crossed_calmly() {
    let g = stroll();
    println!("{} frames, room {}, light {}, at {} {}, knots {}", g.tape.len(), g.room, g.p.light, g.p.x / TILE, g.p.y / TILE, g.knots.len());
    assert_eq!(g.room, 5);
    assert_eq!(g.save.lives, 0);
}

#[test]
fn a_fall_costs_a_quarter_and_the_fourth_ends_the_life() {
    let mut g = Game::new(None);
    g.start(0);
    // Walk into the second room, so that a fall there is told from a fresh start.
    idle(&mut g, 30);
    g.enter(1);
    let rooms = g.life.rooms.len();
    for left in [75.0, 50.0, 25.0] {
        idle(&mut g, 70);
        g.knots.clear();
        g.hurt(500.0, (0.0, 0.0));
        assert!(matches!(g.scene, Scene::Dying(_)));
        idle(&mut g, 100);
        // The same room, whole again, with a shorter thread and yourself for company.
        assert_eq!((g.scene, g.room, g.cap, g.knots.len()), (Scene::Play, 1, left, ALL[1].knots.len()));
        assert!(g.p.light <= left && g.p.light > left - 3.0, "{}", g.p.light);
        assert!(!g.echoes.is_empty());
        assert_eq!((g.life.rooms.len(), g.save.lives, g.save.first.is_some()), (rooms, 0, false));
        // Light found on the way does not mend it.
        g.motes.push(Mote { x: g.p.x, y: g.p.y, light: 90.0 });
        idle(&mut g, 2);
        assert_eq!(g.p.light, left);
        g.p.safe = 0.0;
    }
    assert!(Save::from_bytes(&g.save.to_bytes()).is_some_and(|s| s == g.save));
    g.hurt(500.0, (0.0, 0.0));
    idle(&mut g, 60 * 3);
    assert_eq!((g.scene, g.room, g.cap, g.save.lives), (Scene::Play, 0, FULL, 1));
    assert_eq!(g.save.first.as_ref().map(|l| l.rooms.len()), Some(rooms));
    // Those who only fell wait in the room where they did.
    assert_eq!(g.echoes.len(), 1);
}

#[test]
fn the_dead_wake_nothing_and_only_a_cutters_hold_a_grudge() {
    for cut in [false, true] {
        let mut g = Game::new(None);
        g.cut = cut;
        // Three who stood where you stand, shouting and rushing about.
        let (x, y) = at(ALL[1].spawn);
        let path = (0..400).map(|i| Sample { x: x as i16, y: y as i16, flags: [DASHED, PULSED, 0][i % 3] }).collect::<Vec<_>>();
        for _ in 0..3 {
            g.save.recent.push(Life { rooms: vec![Vec::new(), path.clone()] });
        }
        g.start(1);
        assert_eq!(g.echoes.len(), 1);
        let light = g.p.light;
        for i in 0..60 * 4 {
            // Shifting about, so that the torch stays lit and the feet stay quiet.
            g.update(FRAME, &Input { move_x: if i % 20 < 10 { 0.3 } else { -0.3 }, sneak: 1, ..Default::default() });
            assert!(g.snips.iter().all(|s| s.alert <= 0.0));
        }
        assert_eq!(g.p.light < light, cut);
        assert_eq!(g.scene, Scene::Play);
    }
}
