use font8x8::legacy::BASIC_LEGACY;
use glam::{Vec2, Vec3, vec2, vec3};

use crate::cover_art::Image;
use crate::geometry::{Vertex, quad};

pub const GLYPH_SIZE: f32 = 8.0;

const ELLIPSIS: &str = "...";
const GLYPHS_PER_ROW: u32 = 16;
const GLYPH_ROWS: u32 = 8;
const GLYPH_PIXELS: u32 = GLYPH_SIZE as u32;

pub fn layout_centred(text: &str, centre: f32, top: f32, scale: f32, colour: Vec3) -> Vec<Vertex> {
    let size = GLYPH_SIZE * scale;
    let left = (centre - text.chars().count() as f32 * size / 2.0).round();
    text.chars()
        .enumerate()
        .flat_map(|(column, character)| {
            let corner = vec2(left + column as f32 * size, top);
            glyph(character, corner, size, colour)
        })
        .collect()
}

pub fn layout_from(text: &str, left: f32, top: f32, scale: f32, colour: Vec3) -> Vec<Vertex> {
    let width = text.chars().count() as f32 * GLYPH_SIZE * scale;
    layout_centred(text, left + width / 2.0, top, scale, colour)
}

pub fn fit_title(title: &str, width: f32) -> (String, f32) {
    let length = title.chars().count();
    let fits = |scale: f32| length as f32 * GLYPH_SIZE * scale <= width;
    if fits(2.0) {
        (title.to_string(), 2.0)
    } else if fits(1.0) {
        (title.to_string(), 1.0)
    } else {
        let kept = (width / GLYPH_SIZE) as usize - ELLIPSIS.len();
        let shortened: String = title.chars().take(kept).collect();
        (shortened.trim_end().to_string() + ELLIPSIS, 1.0)
    }
}

pub fn font_atlas() -> Image {
    let (width, height) = (GLYPHS_PER_ROW * GLYPH_PIXELS, GLYPH_ROWS * GLYPH_PIXELS);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let code = y / GLYPH_PIXELS * GLYPHS_PER_ROW + x / GLYPH_PIXELS;
            let row = BASIC_LEGACY[code as usize][(y % GLYPH_PIXELS) as usize];
            let inked = row >> (x % GLYPH_PIXELS) & 1 == 1;
            pixels.extend(if inked { [255; 4] } else { [0; 4] });
        }
    }
    Image {
        width,
        height,
        rgba: pixels,
    }
}

fn glyph(character: char, corner: Vec2, size: f32, colour: Vec3) -> [Vertex; 6] {
    let code = if character.is_ascii() {
        character as u32
    } else {
        '?' as u32
    };
    let cell = vec2(
        (code % GLYPHS_PER_ROW) as f32,
        (code / GLYPHS_PER_ROW) as f32,
    );
    let unit_square = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    quad(
        unit_square.map(|unit| {
            let point = corner + unit * size;
            vec3(point.x, point.y, 0.0)
        }),
        Vec3::Z,
        unit_square.map(|unit| (cell + unit) / vec2(GLYPHS_PER_ROW as f32, GLYPH_ROWS as f32)),
        [colour; 4],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_shrink_before_they_are_shortened() {
        assert_eq!(fit_title("Purrsona", 160.0), ("Purrsona".to_string(), 2.0));
        assert_eq!(fit_title("Tomb Clawer II", 160.0).1, 1.0);
        let (shortened, scale) = fit_title("The Adventures of Mr. Whiskers", 160.0);
        assert_eq!((shortened.as_str(), scale), ("The Adventures of...", 1.0));
    }
}
