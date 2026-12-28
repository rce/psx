use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, Rgb, RgbImage, Rgba};

use crate::Result;

const TEXTURE_SIZE: u32 = 128;
const DISC_EDGE: [f32; 3] = [40.0, 38.0, 48.0];
const PRINTED_SPINE_WIDTH: u32 = TEXTURE_SIZE * 15 / 100;
const ACCENT_BRIGHTNESS: f32 = 190.0;

pub fn shrink(path: &Path) -> Result<RgbImage> {
    Ok(resize(&image::open(path)?).to_rgb8())
}

pub fn shrink_disc(path: &Path) -> Result<RgbImage> {
    let mut disc = image::open(path)?.to_rgba8();
    for pixel in disc.pixels_mut() {
        *pixel = over_disc_edge(*pixel);
    }
    Ok(resize(&DynamicImage::ImageRgba8(disc)).to_rgb8())
}

pub fn accent_colour(cover: &RgbImage) -> [u8; 3] {
    let mut total = [0.0; 3];
    for (x, _, Rgb(pixel)) in cover.enumerate_pixels() {
        if x >= PRINTED_SPINE_WIDTH {
            let vividness = f32::from(pixel.iter().max().unwrap() - pixel.iter().min().unwrap());
            for (sum, channel) in total.iter_mut().zip(pixel) {
                *sum += f32::from(*channel) * (vividness * vividness + 1.0);
            }
        }
    }
    let brightest = total.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
    total.map(|sum| (sum / brightest * ACCENT_BRIGHTNESS) as u8)
}

fn resize(image: &DynamicImage) -> DynamicImage {
    image.resize_exact(TEXTURE_SIZE, TEXTURE_SIZE, FilterType::Lanczos3)
}

fn over_disc_edge(Rgba([red, green, blue, alpha]): Rgba<u8>) -> Rgba<u8> {
    let opacity = f32::from(alpha) / 255.0;
    let blend =
        |channel: u8, edge: f32| (f32::from(channel) * opacity + edge * (1.0 - opacity)) as u8;
    Rgba([
        blend(red, DISC_EDGE[0]),
        blend(green, DISC_EDGE[1]),
        blend(blue, DISC_EDGE[2]),
        255,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_follows_the_vivid_colour_and_ignores_the_spine() {
        let cover = RgbImage::from_fn(TEXTURE_SIZE, TEXTURE_SIZE, |x, y| {
            if x < PRINTED_SPINE_WIDTH {
                Rgb([0, 255, 0])
            } else if y % 2 == 0 {
                Rgb([200, 200, 200])
            } else {
                Rgb([220, 40, 40])
            }
        });
        let [red, green, blue] = accent_colour(&cover);
        assert!(red > 150 && green < 80 && blue < 80);
    }
}
