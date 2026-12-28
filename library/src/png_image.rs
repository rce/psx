use std::error::Error;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use png::{ColorType, Decoder, Transformations};

use crate::cover_art::Image;

pub fn read_png(path: &Path) -> Result<Image, Box<dyn Error>> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    if info.color_type != ColorType::Rgba {
        return Err(format!("unsupported colour type {:?}", info.color_type).into());
    }
    Ok(Image {
        width: info.width,
        height: info.height,
        rgba: pixels,
    })
}
