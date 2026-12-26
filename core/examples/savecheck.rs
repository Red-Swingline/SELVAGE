fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let s = game_core::life::Save::from_bytes(&b).expect("save does not load");
    let f = s.first.as_ref();
    println!("lives {} wins {} echoes {}", s.lives, s.wins, s.recent.len());
    if let Some(f) = f {
        let m = f.moves();
        println!("the First: {} rooms, {} s, {} remembered moves ({} pulses)", f.rooms.len(), f.rooms.iter().map(|r| r.len()).sum::<usize>() / 30, m.len(), m.iter().filter(|x| x.1 & 2 != 0).count());
    }
    assert_eq!(game_core::life::Save::from_bytes(&s.to_bytes()), Some(s));
    println!("round trip ok");
}
