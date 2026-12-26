//! Where each remembered life ended.
fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let s = game_core::life::Save::from_bytes(&b).expect("save does not load");
    for (i, l) in s.recent.iter().enumerate() {
        let secs: Vec<_> = l.rooms.iter().map(|r| r.len() / 30).collect();
        let end = l.rooms.last().and_then(|r| r.last());
        println!("echo {i}: reached room {} of 20, {} s in all, per room {secs:?}, ended {:?}", l.rooms.len(), secs.iter().sum::<usize>(), end.map(|e| (e.x, e.y)));
    }
}
