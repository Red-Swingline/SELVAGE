//! C interface to the core, for platforms where the shell is written in C.
#![no_std]
extern crate alloc;

use alloc::boxed::Box;
use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;
use game_core::{
    gfx::{Batch, Vertex},
    Game, Input,
};

extern "C" {
    fn memalign(align: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn abort() -> !;
}

struct CAlloc;
unsafe impl GlobalAlloc for CAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        memalign(l.align().max(16), l.size()).cast()
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        free(p.cast())
    }
}

#[global_allocator]
static ALLOC: CAlloc = CAlloc;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { abort() }
}

#[repr(C)]
pub struct FrameView {
    vertices: *const Vertex,
    vertex_count: u32,
    indices: *const i32,
    batches: *const Batch,
    batch_count: u32,
    art: u32,
}

/// # Safety
/// `save` is null or points to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn game_new(save: *const u8, len: usize) -> *mut Game {
    let save = (!save.is_null()).then(|| core::slice::from_raw_parts(save, len));
    Box::into_raw(Box::new(Game::new(save)))
}

/// The system's language, as a code such as `es-419`.
/// # Safety
/// `game` must come from `game_new`; `code` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn game_speak(game: *mut Game, code: *const u8, len: usize) {
    (*game).speak(core::slice::from_raw_parts(code, len));
}

/// # Safety
/// `game` must come from `game_new` and not have been freed.
#[no_mangle]
pub unsafe extern "C" fn game_free(game: *mut Game) {
    drop(Box::from_raw(game));
}

/// # Safety
/// `game` must come from `game_new`; `input` must point to a valid `GameInput`.
#[no_mangle]
pub unsafe extern "C" fn game_update(game: *mut Game, dt: f32, input: *const Input) {
    (*game).update(dt, &*input);
}

/// The view stays valid until the next call with the same `game`.
/// # Safety
/// `game` must come from `game_new`; `out` must be writable.
#[no_mangle]
pub unsafe extern "C" fn game_draw(game: *mut Game, out: *mut FrameView) {
    let g = &mut *game;
    g.draw();
    let f = &g.frame;
    out.write(FrameView {
        vertices: f.vertices.as_ptr(),
        vertex_count: f.vertices.len() as u32,
        indices: f.indices.as_ptr(),
        batches: f.batches.as_ptr(),
        batch_count: f.batches.len() as u32,
        art: f.art,
    });
}

/// Unpacks painting `id` (see `FrameView::art`) and hands `load` its RGBA
/// pixels once, with width and height. They are gone when it returns.
#[no_mangle]
pub extern "C" fn game_art(id: u32, load: extern "C" fn(*const u8, u32, u32)) {
    if let Some((w, h, px)) = game_core::art::decode(id) {
        load(px.as_ptr(), w, h);
    }
}

/// Fill `frames` stereo pairs of 48 kHz audio.
/// # Safety
/// `game` must come from `game_new`; `out` must hold `frames * 2` samples.
#[no_mangle]
pub unsafe extern "C" fn game_audio(game: *mut Game, out: *mut i16, frames: usize) {
    (*game).synth.render(core::slice::from_raw_parts_mut(out, frames * 2));
}

/// Nonzero once the player has chosen to leave.
/// # Safety
/// `game` must come from `game_new`.
#[no_mangle]
pub unsafe extern "C" fn game_quit(game: *const Game) -> u32 {
    (*game).quit as u32
}

/// How hard to shake the controller now, each 0 to 1.
/// # Safety
/// `game` must come from `game_new`; `slow` and `fast` must be writable.
#[no_mangle]
pub unsafe extern "C" fn game_rumble(game: *const Game, slow: *mut f32, fast: *mut f32) {
    (*slow, *fast) = (*game).rumble();
}

/// If there is something to save, hands `write` the bytes once.
/// # Safety
/// `game` must come from `game_new`.
#[no_mangle]
pub unsafe extern "C" fn game_save(game: *mut Game, write: extern "C" fn(*const u8, usize)) {
    let g = &mut *game;
    if core::mem::take(&mut g.save_dirty) {
        let bytes = g.save.to_bytes();
        write(bytes.as_ptr(), bytes.len());
    }
}
