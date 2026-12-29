//! PC front end: window, input, and handing the core's triangles to SDL.
use game_core::life::{Life, Sample, PULSED};
use game_core::{audio::SAMPLE_RATE, gfx::Frame, Game, Input, Scene, HEIGHT, WIDTH};
use sdl2::audio::{AudioQueue, AudioSpecDesired};
use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use sdl2::keyboard::{KeyboardState, Scancode};
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::WindowCanvas;
use sdl2::sys;
use std::path::PathBuf;
use std::time::Instant;

/// The painting on show, if any. Loaded when an ending asks for it.
struct Painting {
    id: u32,
    texture: *mut sys::SDL_Texture,
}

impl Painting {
    const NONE: Self = Painting { id: 0, texture: std::ptr::null_mut() };

    fn show(&mut self, canvas: &WindowCanvas, id: u32) {
        if id == self.id {
            return;
        }
        // SAFETY: the texture is ours, made by this renderer, and the pixel
        // buffer holds w * h * 4 bytes.
        unsafe {
            if !self.texture.is_null() {
                sys::SDL_DestroyTexture(self.texture);
            }
            *self = Painting { id, ..Self::NONE };
            if let Some((w, h, px)) = game_core::art::decode(id) {
                let format = sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_ABGR8888 as u32;
                let access = sys::SDL_TextureAccess::SDL_TEXTUREACCESS_STATIC as i32;
                let t = sys::SDL_CreateTexture(canvas.raw(), format, access, w as i32, h as i32);
                if t.is_null() {
                    return eprintln!("no painting: {}", sdl2::get_error());
                }
                sys::SDL_UpdateTexture(t, std::ptr::null(), px.as_ptr().cast(), w as i32 * 4);
                sys::SDL_SetTextureBlendMode(t, sys::SDL_BlendMode::SDL_BLENDMODE_BLEND);
                sys::SDL_SetTextureScaleMode(t, sys::SDL_ScaleMode::SDL_ScaleModeLinear);
                self.texture = t;
            }
        }
    }
}

fn present(canvas: &mut WindowCanvas, frame: &Frame, art: &mut Painting) -> Result<(), String> {
    art.show(canvas, frame.art);
    canvas.clear();
    for b in &frame.batches {
        let texture = if b.mode == 2 { art.texture } else { std::ptr::null_mut() };
        if b.mode == 2 && texture.is_null() {
            continue;
        }
        let mode = if b.mode == 1 {
            sys::SDL_BlendMode::SDL_BLENDMODE_ADD
        } else {
            sys::SDL_BlendMode::SDL_BLENDMODE_BLEND
        };
        let indices = &frame.indices[b.first_index as usize..][..b.index_count as usize];
        // SAFETY: Vertex matches SDL_Vertex (checked in main) and the core's
        // tests check that every index is in range.
        let rc = unsafe {
            sys::SDL_SetRenderDrawBlendMode(canvas.raw(), mode);
            sys::SDL_RenderGeometry(
                canvas.raw(),
                texture,
                frame.vertices.as_ptr().cast(),
                frame.vertices.len() as i32,
                indices.as_ptr(),
                indices.len() as i32,
            )
        };
        if rc != 0 {
            return Err(sdl2::get_error());
        }
    }
    Ok(())
}

/// `device` remembers which was used last.
fn read_input(keys: &KeyboardState, pad: Option<&GameController>, device: &mut u32) -> Input {
    let down = |list: &[Scancode]| list.iter().any(|&k| keys.is_scancode_pressed(k));
    let axis = |neg: &[Scancode], pos: &[Scancode]| down(pos) as i32 as f32 - down(neg) as i32 as f32;
    let mut i = Input {
        move_x: axis(&[Scancode::A, Scancode::Left], &[Scancode::D, Scancode::Right]),
        move_y: axis(&[Scancode::W, Scancode::Up], &[Scancode::S, Scancode::Down]),
        dash: down(&[Scancode::Space]) as u32,
        pulse: down(&[Scancode::E, Scancode::J]) as u32,
        sneak: down(&[Scancode::LShift, Scancode::RShift]) as u32,
        pause: down(&[Scancode::Escape, Scancode::P]) as u32,
        device: 0,
    };
    if keys.pressed_scancodes().next().is_some() {
        *device = game_core::KEYBOARD;
    }
    if let Some(p) = pad {
        i.move_x += p.axis(Axis::LeftX) as f32 / 32767.0;
        i.move_y += p.axis(Axis::LeftY) as f32 / 32767.0;
        i.dash |= p.button(Button::A) as u32;
        i.pulse |= (p.button(Button::B) || p.axis(Axis::TriggerRight) > 12000) as u32;
        i.sneak |= (p.button(Button::LeftShoulder) || p.axis(Axis::TriggerLeft) > 12000) as u32;
        i.pause |= p.button(Button::Start) as u32;
        let pushed = [Axis::LeftX, Axis::LeftY, Axis::TriggerLeft, Axis::TriggerRight].iter().any(|&a| (p.axis(a) as i32).abs() > 12000);
        if pushed || [Button::A, Button::B, Button::LeftShoulder, Button::Start].iter().any(|&b| p.button(b)) {
            *device = game_core::GAMEPAD;
        }
    }
    i.device = *device;
    i
}

/// Stills of every scene, so visuals can be checked without a screen.
fn shots(canvas: &mut WindowCanvas, dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut art = Painting::NONE;
    let mut snap = |game: &mut Game, name: &str| -> Result<(), String> {
        game.draw();
        present(canvas, &game.frame, &mut art)?;
        let mut px = canvas.read_pixels(None, PixelFormatEnum::RGB24)?;
        let (w, h) = canvas.output_size()?;
        let still = sdl2::surface::Surface::from_data(&mut px, w, h, w * 3, PixelFormatEnum::RGB24)?;
        still.save_bmp(format!("{dir}/{name}.bmp"))
    };
    let run = |game: &mut Game, frames: u32, input: Input| {
        for _ in 0..frames {
            game.update(1.0 / 60.0, &input);
        }
    };
    let go = Input { move_x: 1.0, ..Default::default() };
    let mut game = fresh();
    game.save.lives = 13;
    run(&mut game, 90, Input::default());
    snap(&mut game, "title")?;
    for device in [game_core::GAMEPAD, game_core::SWITCH] {
        run(&mut game, 6, Input { device, pulse: 1, ..Default::default() });
        snap(&mut game, &format!("title{device}"))?;
        run(&mut game, 60, Input::default());
    }
    run(&mut game, 1, Input { device: game_core::SWITCH, pause: 1, ..Default::default() });
    snap(&mut game, "held")?;
    for room in 0..game_core::rooms::LAYOUTS {
        let mut game = fresh();
        game.start(room);
        run(&mut game, 45, go);
        run(&mut game, 1, Input { pulse: 1, ..go });
        run(&mut game, 22, go);
        snap(&mut game, &format!("room{room}a"))?;
        run(&mut game, 28, go);
        snap(&mut game, &format!("room{room}b"))?;
    }
    // Caught by the dark, again and again, on a shorter thread each time.
    let mut game = fresh();
    game.start(9);
    for fall in 1..=3 {
        while !matches!(game.scene, game_core::Scene::Dying(_)) {
            run(&mut game, 1, Input::default());
        }
        while matches!(game.scene, game_core::Scene::Dying(_)) {
            run(&mut game, 1, Input::default());
        }
        run(&mut game, 45, Input::default());
        snap(&mut game, &format!("again{fall}"))?;
    }
    // The first room, showing each button for each kind of controller.
    for device in 0..3 {
        let mut game = fresh();
        game.start(0);
        let hold = |i: Input| Input { device, ..i };
        let walk = Input { move_x: 0.5, ..Default::default() };
        for (n, i) in [walk, Input { dash: 1, ..walk }, Input { pulse: 1, ..Default::default() }, Input { sneak: 1, ..walk }].into_iter().enumerate() {
            run(&mut game, 65, hold(Input::default()));
            snap(&mut game, &format!("first{device}{n}"))?;
            run(&mut game, 36, hold(i));
        }
        snap(&mut game, &format!("first{device}4"))?;
    }
    // The first hole, and the prompt before it.
    let mut game = fresh();
    game.start(0);
    for (x, y, frames) in [(0.0, 1.0, 118), (1.0, 0.0, 95), (0.0, -1.0, 118), (1.0, 0.0, 66), (0.0, 1.0, 9)] {
        run(&mut game, frames, Input { move_x: x, move_y: y, ..Default::default() });
    }
    snap(&mut game, "hole")?;
    // Two of you at a laced corner, then what is in it.
    let there = |x: f32, y: f32| Sample { x: (x * 32.0) as i16, y: (y * 32.0 + 8.0) as i16, flags: 0 };
    for cut in [false, true] {
        let mut game = fresh();
        game.cut = cut;
        let mut rooms = vec![Vec::new(); 12];
        rooms.push(vec![there(8.0, 4.0); 900]);
        game.save.recent.push(Life { rooms, woven: 0 });
        game.start(12);
        run(&mut game, 1, Input { pulse: 1, ..Default::default() });
        run(&mut game, 30, Input { move_y: 0.8, ..Default::default() });
        snap(&mut game, &format!("nook{}", cut as u8))?;
    }
    let mut game = fresh();
    game.save.scraps = 0b01_1111;
    game.start(12);
    for (x, y, frames) in [(1.0, 0.0, 20), (0.0, 1.0, 70), (-1.0, 0.0, 45)] {
        run(&mut game, frames, Input { move_x: x, move_y: y, ..Default::default() });
    }
    snap(&mut game, "scrap0")?;
    run(&mut game, 240, Input::default());
    snap(&mut game, "scrap1")?;
    // The clock, the song and the links, as they are first met.
    for (room, name, frames) in [(12, "linked", 60), (15, "clock", 100), (19, "song", 170)] {
        let mut game = fresh();
        game.start(room);
        run(&mut game, frames, Input { move_x: 0.12, ..Default::default() });
        snap(&mut game, name)?;
    }
    let mut game = fresh();
    game.start(5);
    run(&mut game, 1, Input { move_x: 1.0, ..Default::default() });
    run(&mut game, 8, Input { move_x: 1.0, ..Default::default() });
    run(&mut game, 44, Input { move_y: 1.0, ..Default::default() });
    run(&mut game, 60, Input { sneak: 1, device: game_core::SWITCH, ..Default::default() });
    snap(&mut game, "lie")?;
    let mut game = fresh();
    game.save.scraps = 0b01_1111;
    game.start(12);
    // Held, let go, and waiting on the title.
    let tap = |game: &mut Game, i: Input| {
        run(game, 1, i);
        run(game, 1, Input::default());
    };
    tap(&mut game, Input { pause: 1, ..Default::default() });
    tap(&mut game, Input { move_y: 1.0, ..Default::default() });
    snap(&mut game, "held1")?;
    tap(&mut game, Input { pulse: 1, ..Default::default() });
    run(&mut game, 90, Input::default());
    snap(&mut game, "title3")?;
    // What a killing blow looks like: wait for the shears, and for the dark.
    for (name, room, x) in [("killer0", 10, 0.0), ("killer1", 9, 0.0)] {
        let mut game = fresh();
        game.start(room);
        for _ in 0..60 * 60 {
            run(&mut game, 1, Input { move_x: x, ..Default::default() });
            if matches!(game.scene, Scene::Dying(_)) {
                break;
            }
        }
        run(&mut game, 14, Input::default());
        snap(&mut game, name)?;
    }
    // The boss halfway: aiming, then stuck with its cuts behind it.
    let mut game = fresh();
    game.start(10);
    for i in 0..5 {
        run(&mut game, 62, Input { move_x: [0.4, -0.3][i % 2], move_y: [0.8, -0.8][i % 2], ..Default::default() });
        snap(&mut game, &format!("maw{i}"))?;
    }
    for (name, frames) in [("dark1", 60 * 11), ("dark2", 60 * 18)] {
        let mut game = fresh();
        game.start(10);
        run(&mut game, frames, Input::default());
        snap(&mut game, name)?;
    }
    // Company, and how it ends.
    let mut game = fresh();
    let step = |n: i16, dx: i16| Sample { x: 200 + n * dx, y: 300 + (n * 7) % 200, flags: (n == 34) as u8 * PULSED };
    for dx in [6, 9, 11] {
        let path = (0..200).map(|n| step(n.min(60), dx)).collect();
        game.save.recent.push(Life { rooms: vec![path; 4], woven: 0 });
    }
    game.start(2);
    run(&mut game, 80, Input { move_x: 0.8, ..Default::default() });
    snap(&mut game, "echoes")?;
    for (i, mend) in [true, false, true, false].into_iter().enumerate() {
        game.cut = i > 1;
        game.scene = Scene::Ending { mend, t: 0.0 };
        for (stage, frames) in [("a", 240), ("b", 400), ("c", 320)] {
            run(&mut game, frames, Input::default());
            snap(&mut game, &format!("end{i}{stage}"))?;
        }
    }

    // Twelve seconds of sound: quiet, then every effect, then danger.
    use game_core::audio::Sfx::*;
    let mut synth = game_core::audio::Synth::new();
    let mut pcm = vec![0i16; SAMPLE_RATE as usize * 2 * 4];
    synth.render(&mut pcm);
    for s in [Step, Dash, Pulse, Kill, Hurt, Mote, Alert, Aim, Fire, Plate, Seam, Clash, Bell, Strike, Catch, Breath, Heart, Hum(0), Hum(1), Hum(2), Hum(3), Chime(0), Chime(3), Death] {
        synth.play(s, 0.0);
        let mut part = vec![0i16; SAMPLE_RATE as usize * 2 / 3];
        synth.render(&mut part);
        pcm.extend(part);
    }
    synth.danger = 1.0;
    let mut part = vec![0i16; SAMPLE_RATE as usize * 2 * 4];
    synth.render(&mut part);
    pcm.extend(part);
    let raw: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
    std::fs::write(format!("{dir}/sound.raw"), raw).map_err(|e| e.to_string())?;
    Ok(())
}

fn save_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(base.join("selvage/save.bin"))
}

/// Write to a side file first, so a crash can't destroy past lives.
fn write_save(path: &PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let side = path.with_extension("new");
    std::fs::write(&side, bytes)?;
    std::fs::rename(side, path)
}

/// Keep about 60 ms of sound queued.
fn feed(queue: &AudioQueue<i16>, game: &mut Game, buf: &mut Vec<i16>) -> Result<(), String> {
    let have = queue.size() as usize / 4;
    let want = SAMPLE_RATE as usize * 60 / 1000;
    if have < want {
        buf.resize((want - have) * 2, 0);
        game.synth.render(buf);
        queue.queue_audio(buf)?;
    }
    Ok(())
}

/// A new game for stills and tapes: in English unless `SELVAGE_LANG` says.
fn fresh() -> Game {
    let mut game = Game::new(None);
    game.speak(std::env::var("SELVAGE_LANG").unwrap_or_default().as_bytes());
    game
}

fn main() -> Result<(), String> {
    assert_eq!(size_of::<game_core::gfx::Vertex>(), size_of::<sys::SDL_Vertex>());
    let args: Vec<String> = std::env::args().collect();
    let shot_dir = (args.get(1).map(String::as_str) == Some("--shots"))
        .then(|| args.get(2).cloned().unwrap_or("shots".into()));

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    if shot_dir.is_none() {
        // Smooth edges
        video.gl_attr().set_multisample_buffers(1);
        video.gl_attr().set_multisample_samples(4);
    }
    let window = video
        .window("SELVAGE", WIDTH as u32, HEIGHT as u32)
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let mut window = window;
    if let Some((w, h, mut px)) = game_core::art::open(include_bytes!("../../switch/icon.jpg")) {
        if let Ok(icon) = sdl2::surface::Surface::from_data(&mut px, w, h, w * 4, PixelFormatEnum::RGBA32) {
            window.set_icon(icon);
        }
    }
    let builder = window.into_canvas();
    let builder = if shot_dir.is_some() { builder.software() } else { builder.present_vsync() };
    let mut canvas = builder.build().map_err(|e| e.to_string())?;
    if let Some(dir) = shot_dir {
        return shots(&mut canvas, &dir);
    }
    canvas.set_logical_size(WIDTH as u32, HEIGHT as u32).map_err(|e| e.to_string())?;

    let controllers = sdl.game_controller()?;
    let mut pad: Option<GameController> = None;
    let mut events = sdl.event_pump()?;
    let path = save_path();
    let saved = path.as_ref().and_then(|p| std::fs::read(p).ok());
    let mut game = Game::new(saved.as_deref());
    let code = ["SELVAGE_LANG", "LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty());
    game.speak(code.unwrap_or_default().as_bytes());
    // Looking around while building must not touch a real life.
    let path = path.filter(|_| args.len() < 2);
    // `--room N` jumps ahead while building rooms.
    if args.get(1).map(String::as_str) == Some("--room") {
        game.cut = args.iter().any(|a| a == "--cut");
        game.start(args.get(2).and_then(|n| n.parse().ok()).unwrap_or(0));
    }

    // `--ending N` (0-3) shows an ending without earning it.
    if args.get(1).map(String::as_str) == Some("--ending") {
        let n: u32 = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(0);
        game.cut = n & 2 != 0;
        game.scene = Scene::Ending { mend: n & 1 == 0, t: 0.0 };
    }

    // Play on without sound if there is no audio device.
    let spec = AudioSpecDesired { freq: Some(SAMPLE_RATE as i32), channels: Some(2), samples: Some(1024) };
    let queue = sdl.audio().and_then(|a| a.open_queue::<i16, _>(None, &spec)).map_err(|e| eprintln!("no sound: {e}")).ok();
    if let Some(q) = &queue {
        q.resume();
    }
    // `--watch TAPE ROOM [--cut]` plays recorded presses at their own pace,
    // then at half speed, over and over until the window is closed.
    if args.get(1).map(String::as_str) == Some("--watch") {
        let room = args.get(3).and_then(|n| n.parse::<usize>().ok()).ok_or("which room?")?;
        let tape = std::fs::read_to_string(args.get(2).ok_or("which tape?")?).map_err(|e| e.to_string())?;
        let mut presses = Vec::new();
        for line in tape.lines() {
            let n: Vec<f32> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
            let [x, y, dash, pulse, sneak] = n[..] else { return Err("bad tape".into()) };
            presses.push(Input { move_x: x, move_y: y, dash: dash as u32, pulse: pulse as u32, sneak: sneak as u32, device: game_core::SWITCH, ..Default::default() });
        }
        let (mut art, mut sound) = (Painting::NONE, Vec::new());
        for pace in [1u32, 2].into_iter().cycle() {
            let mut game = fresh();
            game.cut = args.iter().any(|a| a == "--cut");
            game.show_hands = true;
            game.start(room);
            let mut next = Instant::now();
            // A moment to look around, the run, and a moment after.
            let rest = Input { device: game_core::SWITCH, ..Default::default() };
            for i in presses.iter().chain(std::iter::repeat_n(&rest, 60)) {
                game.update(1.0 / 60.0, i);
                for _ in 0..pace {
                    if events.poll_iter().any(|e| matches!(e, Event::Quit { .. } | Event::KeyDown { scancode: Some(Scancode::Escape), .. })) {
                        return Ok(());
                    }
                    if let Some(q) = &queue {
                        feed(q, &mut game, &mut sound)?;
                    }
                    game.draw();
                    present(&mut canvas, &game.frame, &mut art)?;
                    canvas.present();
                    next += std::time::Duration::from_nanos(16_666_667);
                    std::thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            }
        }
    }
    // `--play TAPE ROOM DIR FROM TO EVERY [--cut]` plays recorded presses and
    // keeps a still of every EVERYth frame between FROM and TO.
    if args.get(1).map(String::as_str) == Some("--play") {
        let num = |i: usize| args.get(i).and_then(|n| n.parse::<usize>().ok()).ok_or("bad arguments");
        let (room, dir, from, to, every) = (num(3)?, args.get(4).ok_or("where to?")?, num(5)?, num(6)?, num(7)?.max(1));
        let tape = std::fs::read_to_string(&args[2]).map_err(|e| e.to_string())?;
        let mut art = Painting::NONE;
        let mut game = fresh();
        game.cut = args.iter().any(|a| a == "--cut");
        game.show_hands = args.iter().any(|a| a == "--hands");
        game.start(room);
        for (i, line) in tape.lines().enumerate().take(to + 1) {
            let n: Vec<f32> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
            let [x, y, dash, pulse, sneak] = n[..] else { return Err("bad tape".into()) };
            game.update(1.0 / 60.0, &Input { move_x: x, move_y: y, dash: dash as u32, pulse: pulse as u32, sneak: sneak as u32, ..Default::default() });
            let keep = i >= from && (i - from) % every == 0;
            if !keep && i % 6 != 0 {
                continue;
            }
            for _ in events.poll_iter() {}
            game.draw();
            present(&mut canvas, &game.frame, &mut art)?;
            if keep {
                let (w, h) = canvas.output_size()?;
                let mut px = canvas.read_pixels(None, PixelFormatEnum::RGB24)?;
                sdl2::surface::Surface::from_data(&mut px, w, h, w * 3, PixelFormatEnum::RGB24)?.save_bmp(format!("{dir}/{i:05}.bmp"))?;
            }
            canvas.present();
        }
        return Ok(());
    }

    let mut art = Painting::NONE;
    let mut sound = Vec::new();
    sdl.mouse().show_cursor(false);
    let mut device = game_core::KEYBOARD;
    let mut last = Instant::now();
    loop {
        for e in events.poll_iter() {
            match e {
                Event::Quit { .. } => return Ok(()),
                Event::ControllerDeviceAdded { which, .. } if pad.is_none() => pad = controllers.open(which).ok(),
                Event::ControllerDeviceRemoved { which, .. }
                    if pad.as_ref().is_some_and(|p| p.instance_id() == which) =>
                {
                    pad = None
                }
                _ => {}
            }
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        game.update(dt, &read_input(&events.keyboard_state(), pad.as_ref(), &mut device));
        if std::mem::take(&mut game.save_dirty) {
            if let Some(Err(e)) = path.as_ref().map(|p| write_save(p, &game.save.to_bytes())) {
                eprintln!("could not save: {e}");
            }
        }
        if game.quit {
            return Ok(());
        }
        if let Some(p) = &mut pad {
            let (slow, fast) = game.rumble();
            let level = |v: f32| (v * 0.8 * 65535.0) as u16;
            // Not every pad can. It stops by itself if we do.
            let _ = p.set_rumble(level(slow), level(fast), 100);
        }
        if let Some(q) = &queue {
            feed(q, &mut game, &mut sound)?;
        }
        game.draw();
        present(&mut canvas, &game.frame, &mut art)?;
        canvas.present();
    }
}
