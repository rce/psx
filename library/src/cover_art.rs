use glam::{Vec2, Vec3, vec2, vec3};

use crate::catalog::{CatPortrait, CoverPattern};

const COVER_SIZE: u32 = 64;
const BLANK_COLOUR: [u8; 4] = [36, 36, 44, 255];
const PRINTED_SPINE: Vec3 = Vec3::new(0.05, 0.05, 0.06);
const PRINTED_SPINE_EDGE: f32 = -0.72;

const EYE: Vec3 = Vec3::new(0.75, 0.95, 0.35);
const PUPIL: Vec3 = Vec3::new(0.04, 0.04, 0.06);
const NOSE: Vec3 = Vec3::new(0.95, 0.50, 0.55);
const WHISKER: Vec3 = Vec3::new(0.95, 0.95, 0.95);

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn blank() -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: BLANK_COLOUR.to_vec(),
        }
    }
}

pub fn paint_cover(cat: &CatPortrait) -> Image {
    paint(|point| {
        if point.x < PRINTED_SPINE_EDGE {
            PRINTED_SPINE
        } else {
            let beside_spine = 2.0 / (1.0 - PRINTED_SPINE_EDGE);
            portrait(vec2((point.x - 1.0) * beside_spine + 1.0, point.y), cat)
        }
    })
}

pub fn paint_disc(cat: &CatPortrait) -> Image {
    paint(|point| portrait(point, cat))
}

fn paint(colour_at: impl Fn(Vec2) -> Vec3) -> Image {
    let mut rgba = Vec::with_capacity((COVER_SIZE * COVER_SIZE * 4) as usize);
    for y in 0..COVER_SIZE {
        for x in 0..COVER_SIZE {
            let point = vec2(x as f32 + 0.5, y as f32 + 0.5) / COVER_SIZE as f32 * 2.0 - 1.0;
            rgba.extend(
                colour_at(point)
                    .to_array()
                    .map(|channel| (channel * 255.0) as u8),
            );
            rgba.push(255);
        }
    }
    Image {
        width: COVER_SIZE,
        height: COVER_SIZE,
        rgba,
    }
}

fn portrait(point: Vec2, cat: &CatPortrait) -> Vec3 {
    cat_face(point, cat.fur).unwrap_or_else(|| background(point, cat.pattern, cat.accent))
}

fn cat_face(point: Vec2, fur: Vec3) -> Option<Vec3> {
    let mirrored = vec2(point.x.abs(), point.y - 0.15);

    if inside_ellipse(mirrored, vec2(0.24, -0.06), vec2(0.035, 0.11)) {
        Some(PUPIL)
    } else if inside_ellipse(mirrored, vec2(0.24, -0.06), vec2(0.13, 0.12)) {
        Some(EYE)
    } else if inside_ellipse(mirrored, vec2(0.0, 0.16), vec2(0.08, 0.05)) {
        Some(NOSE)
    } else if on_whisker(mirrored) {
        Some(WHISKER)
    } else if inside_ear(mirrored, 0.55) {
        Some(NOSE * 0.8)
    } else if inside_ellipse(mirrored, Vec2::ZERO, vec2(0.6, 0.48)) || inside_ear(mirrored, 1.0) {
        Some(fur * (1.0 - mirrored.y * 0.35).min(1.0))
    } else {
        None
    }
}

fn background(point: Vec2, pattern: CoverPattern, accent: Vec3) -> Vec3 {
    let bright = match pattern {
        CoverPattern::Sunburst => (point.y.atan2(point.x) * 6.0).sin() > 0.0,
        CoverPattern::Stripes => ((point.x + point.y) * 4.0).rem_euclid(2.0) < 1.0,
        CoverPattern::Dots => (point * 4.0).fract_gl().distance(Vec2::splat(0.5)) < 0.3,
        CoverPattern::Checkers => (point * 4.0).floor().element_sum().rem_euclid(2.0) < 1.0,
    };
    if bright {
        accent.lerp(vec3(1.0, 1.0, 1.0), 0.25)
    } else {
        accent * 0.6
    }
}

fn inside_ellipse(point: Vec2, centre: Vec2, radii: Vec2) -> bool {
    ((point - centre) / radii).length_squared() < 1.0
}

fn inside_ear(mirrored: Vec2, size: f32) -> bool {
    let from_tip = mirrored - vec2(0.46, -0.36 - 0.4 * size);
    let depth = 0.6 * size;
    (0.0..depth).contains(&from_tip.y) && from_tip.x.abs() < from_tip.y / depth * 0.24 * size
}

fn on_whisker(mirrored: Vec2) -> bool {
    let slant = (mirrored.x - 0.4) * 0.2;
    (0.38..0.85).contains(&mirrored.x)
        && [0.14 - slant, 0.22 + slant]
            .iter()
            .any(|height| (mirrored.y - height).abs() < 0.018)
}
