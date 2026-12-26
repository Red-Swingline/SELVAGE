//! The four ending paintings, packed as JPEG.
use alloc::vec::Vec;
use zune_jpeg::{zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions}, JpegDecoder};

const PAINTINGS: [&[u8]; 4] = [
    include_bytes!("../art/art0.jpg"),
    include_bytes!("../art/art1.jpg"),
    include_bytes!("../art/art2.jpg"),
    include_bytes!("../art/art3.jpg"),
];

/// Width, height and RGBA pixels of painting `id` (1 to 4, as in `Frame::art`).
pub fn decode(id: u32) -> Option<(u32, u32, Vec<u8>)> {
    open(PAINTINGS.get(id.checked_sub(1)? as usize)?)
}

/// Unpack any JPEG to width, height and RGBA pixels.
pub fn open(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let px = d.decode().ok()?;
    let (w, h) = d.dimensions()?;
    Some((w as u32, h as u32, px))
}
