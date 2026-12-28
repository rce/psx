use std::f32::consts::{PI, TAU};
use std::time::Duration;

use glam::camera::rh::proj::opengl::{orthographic, perspective};
use glam::camera::rh::view::look_at_mat4;
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3, vec2, vec3};

use crate::cover_art::Image;
use crate::geometry::{Vertex, quad};
use crate::renderer::{Mesh, Renderer, Shading, Texture};
use crate::text::{font_atlas, layout_centred};

pub const EMBLEM_COMPLETE: f32 = 3.3;
pub const LOGO_APPEARS: f32 = 7.6;
pub const LOGO_SETTLES: f32 = 9.3;

const DAYLIGHT_BEGINS: f32 = 0.3;
const SHARDS_BEGIN: f32 = 0.7;
const SHARD_FLIGHT: f32 = 1.6;
const EMBLEM_CAPTION: f32 = 3.7;
const DAYLIGHT_ENDS: f32 = 6.6;
const LOGO_CAPTION: f32 = 9.1;
const LOGO_LEAVES: f32 = 11.6;
const INTRO_ENDS: f32 = 12.1;
const SKIPPED_FADE: f32 = 0.25;

const DAYLIGHT: Vec3 = Vec3::new(0.80, 0.80, 0.82);
const INK: Vec3 = Vec3::new(0.12, 0.11, 0.16);
const EMBLEM_LOW: Vec3 = Vec3::new(0.85, 0.22, 0.05);
const EMBLEM_HIGH: Vec3 = Vec3::new(1.0, 0.80, 0.15);
const EMBLEM_EYES: Vec3 = Vec3::new(0.25, 0.06, 0.03);
const BEAN_SEGMENTS: usize = 12;
const BEAN_DEPTH: f32 = 0.16;

pub struct Intro {
    seconds: f32,
    skipped_for: Option<f32>,
    paw: Mesh,
    font: Texture,
    blank: Texture,
}

impl Intro {
    pub fn new(renderer: &Renderer) -> Result<Self, String> {
        let Image {
            width,
            height,
            rgba,
        } = font_atlas();
        Ok(Self {
            seconds: 0.0,
            skipped_for: None,
            paw: renderer.create_mesh(&paw_logo())?,
            font: renderer.create_texture(width, height, &rgba)?,
            blank: renderer.create_texture(1, 1, &[255; 4])?,
        })
    }

    pub fn update(&mut self, elapsed: Duration) {
        match &mut self.skipped_for {
            Some(skipped_for) => *skipped_for += elapsed.as_secs_f32(),
            None => self.seconds += elapsed.as_secs_f32(),
        }
    }

    pub fn skip(&mut self) {
        self.skipped_for.get_or_insert(0.0);
    }

    pub fn finished(&self) -> bool {
        self.seconds >= INTRO_ENDS || self.skipped_for.is_some_and(|time| time >= SKIPPED_FADE)
    }

    pub fn draw(&self, renderer: &Renderer) {
        let light = 1.0 - self.skipped_for.unwrap_or(0.0) / SKIPPED_FADE;
        if self.seconds < LOGO_APPEARS {
            self.draw_emblem_scene(renderer, light);
        } else {
            self.draw_logo_scene(renderer, light);
        }
    }

    fn draw_emblem_scene(&self, renderer: &Renderer, light: f32) {
        let daylight = progress(self.seconds, DAYLIGHT_BEGINS, 1.4)
            * (1.0 - progress(self.seconds, DAYLIGHT_ENDS, 0.7))
            * light;
        let background = DAYLIGHT * daylight;
        renderer.draw_once(
            &fill(background),
            &self.blank,
            Mat4::IDENTITY,
            Shading::Flat,
        );
        renderer.clear_depth();

        let shards = emblem_shards(self.seconds, daylight);
        if !shards.is_empty() {
            renderer.draw_once(&shards, &self.blank, camera(renderer), Shading::Flat);
        }
        renderer.clear_depth();

        let visibility = progress(self.seconds, EMBLEM_CAPTION, 0.6);
        if visibility == 0.0 {
            return;
        }
        let ink = background.lerp(INK * daylight, visibility);
        self.draw_captions(
            renderer,
            &[
                ("MEOW", 0.13, 2.0, ink),
                ("COMPUTER ENTERPURRMENT", 0.86, 1.0, ink),
            ],
        );
    }

    fn draw_logo_scene(&self, renderer: &Renderer, light: f32) {
        let arriving = ease_out(progress(
            self.seconds,
            LOGO_APPEARS,
            LOGO_SETTLES - LOGO_APPEARS,
        ));
        let leaving = progress(self.seconds, LOGO_LEAVES, INTRO_ENDS - LOGO_LEAVES);
        let size = arriving * (1.0 - leaving * leaving) * light;
        if size > 0.0 {
            let sway = (self.seconds - LOGO_SETTLES).max(0.0).sin() * 0.15;
            let turn = (arriving - 1.0) * TAU * 1.5 - 0.45 + sway + leaving * PI;
            let placement = Mat4::from_scale_rotation_translation(
                Vec3::splat(size),
                Quat::from_euler(EulerRot::XYZ, 0.25, turn, 0.0),
                vec3(0.0, 0.25, 0.0),
            );
            let shading = Shading::Lit {
                fog: Vec3::ZERO,
                visibility: 1.0,
            };
            renderer.draw(&self.paw, &self.blank, camera(renderer), placement, shading);
        }
        renderer.clear_depth();

        let visibility = progress(self.seconds, LOGO_CAPTION, 0.5) * (1.0 - leaving) * light;
        self.draw_captions(
            renderer,
            &[
                ("PawStation", 0.74, 2.0, Vec3::ONE * visibility),
                (
                    "Licensed by nine out of nine lives",
                    0.88,
                    1.0,
                    Vec3::splat(0.55) * visibility,
                ),
            ],
        );
    }

    fn draw_captions(&self, renderer: &Renderer, captions: &[(&str, f32, f32, Vec3)]) {
        let (width, height) = renderer.resolution();
        let (width, height) = (width as f32, height as f32);
        let letters: Vec<Vertex> = captions
            .iter()
            .flat_map(|(text, down, scale, colour)| {
                layout_centred(text, width / 2.0, (height * down).round(), *scale, *colour)
            })
            .collect();
        let pixels = orthographic(0.0, width, height, 0.0, -1.0, 1.0);
        renderer.draw_once(&letters, &self.font, pixels, Shading::Flat);
    }
}

fn emblem_shards(seconds: f32, daylight: f32) -> Vec<Vertex> {
    let shapes = emblem_shapes();
    let last_start = EMBLEM_COMPLETE - SHARD_FLIGHT;
    let count = shapes.len();
    shapes
        .into_iter()
        .enumerate()
        .filter_map(|(index, (corners, colours))| {
            let order = index as f32 / (count - 1) as f32;
            let start = SHARDS_BEGIN + order * (last_start - SHARDS_BEGIN);
            let flown = ease_out(progress(seconds, start, SHARD_FLIGHT));
            (flown > 0.0).then(|| {
                let centre = corners.iter().sum::<Vec3>() / 3.0;
                let away = 1.0 - flown;
                let spin = Quat::from_euler(
                    EulerRot::YXZ,
                    away * 7.0,
                    away * (3.0 + index as f32),
                    away * 2.0,
                );
                let from = Vec2::from_angle(index as f32 * 2.4) * 3.2 * away;
                corners
                    .into_iter()
                    .zip(colours)
                    .map(move |(corner, colour)| {
                        let position = centre + spin * (corner - centre) + from.extend(away * -2.5);
                        Vertex {
                            position,
                            normal: Vec3::Z,
                            uv: Vec2::ZERO,
                            colour: colour * daylight,
                        }
                    })
            })
        })
        .flatten()
        .collect()
}

fn emblem_shapes() -> Vec<([Vec3; 3], [Vec3; 3])> {
    let nose = vec2(0.0, -0.12);
    let chin = vec2(0.0, -0.85);
    let mut shapes = Vec::new();
    for side in [-1.0, 1.0] {
        let at = |x: f32, y: f32| vec2(x * side, y);
        let (ear_tip, ear_outer, ear_inner) = (at(0.78, 0.95), at(0.9, 0.05), at(0.28, 0.5));
        let cheek = at(0.58, -0.55);
        shapes.push(facet([ear_outer, cheek, nose], 0.85 - side * 0.1, 0.0));
        shapes.push(facet([cheek, chin, nose], 0.95 - side * 0.15, 0.0));
        shapes.push(facet([ear_inner, ear_outer, nose], 1.0 - side * 0.1, 0.0));
        shapes.push(facet(
            [ear_tip, ear_outer, ear_inner],
            0.95 - side * 0.1,
            0.0,
        ));
    }
    shapes.push(facet([vec2(-0.28, 0.5), vec2(0.28, 0.5), nose], 1.1, 0.0));
    for side in [-1.0, 1.0] {
        let [inner, top, outer, bottom] =
            [(0.2, 0.06), (0.4, 0.28), (0.6, 0.16), (0.4, 0.0)].map(|(x, y)| vec2(x * side, y));
        for half in [[inner, top, bottom], [top, outer, bottom]] {
            let (corners, _) = facet(half, 1.0, 0.02);
            shapes.push((corners, [EMBLEM_EYES; 3]));
        }
    }
    shapes
}

fn facet(corners: [Vec2; 3], brightness: f32, height: f32) -> ([Vec3; 3], [Vec3; 3]) {
    let colour = |point: Vec2| {
        let glow = EMBLEM_LOW.lerp(EMBLEM_HIGH, (point.y + 0.85) / 1.8);
        (glow * brightness).min(Vec3::ONE)
    };
    (
        corners.map(|point| point.extend(height)),
        corners.map(colour),
    )
}

fn paw_logo() -> Vec<Vertex> {
    [
        (vec2(0.0, -0.32), vec2(0.52, 0.42), vec3(0.90, 0.12, 0.14)),
        (vec2(-0.68, 0.18), vec2(0.20, 0.27), vec3(0.98, 0.76, 0.10)),
        (vec2(-0.25, 0.52), vec2(0.21, 0.30), vec3(0.10, 0.68, 0.52)),
        (vec2(0.25, 0.52), vec2(0.21, 0.30), vec3(0.15, 0.40, 0.85)),
        (vec2(0.68, 0.18), vec2(0.20, 0.27), vec3(0.55, 0.25, 0.75)),
    ]
    .into_iter()
    .flat_map(|(centre, radii, colour)| toe_bean(centre, radii, colour))
    .collect()
}

fn toe_bean(centre: Vec2, radii: Vec2, colour: Vec3) -> Vec<Vertex> {
    let rim = |segment: usize, size: f32, z: f32| {
        let angle = segment as f32 / BEAN_SEGMENTS as f32 * TAU;
        (centre + Vec2::from_angle(angle) * radii * size).extend(z)
    };
    let mut vertices = Vec::new();
    for segment in 0..BEAN_SEGMENTS {
        let next = segment + 1;
        for side in [-1.0, 1.0] {
            let (edge, face) = (BEAN_DEPTH * 0.5 * side, BEAN_DEPTH * side);
            let middle = centre.extend(face);
            let bevel = [
                rim(segment, 1.0, edge),
                rim(next, 1.0, edge),
                rim(next, 0.75, face),
                rim(segment, 0.75, face),
            ];
            let outwards = ((bevel[0] + bevel[1]) / 2.0 - middle)
                .with_z(0.0)
                .normalize();
            let slope = (outwards + Vec3::Z * side).normalize();
            vertices.extend(solid(bevel, slope, colour));
            let cap = [
                middle,
                rim(segment, 0.75, face),
                rim(next, 0.75, face),
                middle,
            ];
            vertices.extend(solid(cap, Vec3::Z * side, colour));
        }
        let wall = [
            rim(segment, 1.0, -BEAN_DEPTH * 0.5),
            rim(next, 1.0, -BEAN_DEPTH * 0.5),
            rim(next, 1.0, BEAN_DEPTH * 0.5),
            rim(segment, 1.0, BEAN_DEPTH * 0.5),
        ];
        let outwards = ((wall[0] + wall[1]) / 2.0 - centre.extend(0.0))
            .with_z(0.0)
            .normalize();
        vertices.extend(solid(wall, outwards, colour));
    }
    vertices
}

fn solid(corners: [Vec3; 4], normal: Vec3, colour: Vec3) -> [Vertex; 6] {
    quad(corners, normal, [Vec2::ZERO; 4], [colour; 4])
}

fn fill(colour: Vec3) -> [Vertex; 6] {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    solid(corners.map(|(x, y)| vec3(x, y, 0.0)), Vec3::Z, colour)
}

fn camera(renderer: &Renderer) -> Mat4 {
    perspective(40f32.to_radians(), renderer.aspect_ratio(), 0.1, 50.0)
        * look_at_mat4(vec3(0.0, 0.0, 3.9), Vec3::ZERO, Vec3::Y)
}

fn progress(seconds: f32, start: f32, duration: f32) -> f32 {
    ((seconds - start) / duration).clamp(0.0, 1.0)
}

fn ease_out(progress: f32) -> f32 {
    1.0 - (1.0 - progress).powi(3)
}
