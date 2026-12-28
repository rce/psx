use std::f32::consts::TAU;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};

const CASE_HALF_SIZE: Vec3 = Vec3::new(0.64, 0.625, 0.05);
const CASE_PLASTIC: Vec3 = Vec3::new(0.09, 0.09, 0.11);
const CASE_FACE_CELLS: usize = 3;
const DISC_RADIUS: f32 = 0.56;
const DISC_HOLE_RADIUS: f32 = 0.075;
const DISC_HALF_THICKNESS: f32 = 0.012;
const DISC_SEGMENTS: usize = 20;
const DISC_UNDERSIDE: Vec3 = Vec3::new(0.05, 0.04, 0.09);
const BACKDROP_COLUMNS: usize = 6;
const BACKDROP_ROWS: usize = 5;
const BLANK_UV: Vec2 = Vec2::ZERO;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub colour: Vec3,
}

pub fn jewel_case() -> Vec<Vertex> {
    let Vec3 { x, y, z } = CASE_HALF_SIZE;
    let plastic = |corners, normal| quad(corners, normal, [BLANK_UV; 4], [CASE_PLASTIC; 4]);

    let mut vertices = cover_face(-x, x, y, z, Vec3::Z);
    vertices.extend(cover_face(x, -x, y, -z, Vec3::NEG_Z));
    for side in [-1.0, 1.0] {
        vertices.extend(plastic(
            [
                vec3(side * x, y, z),
                vec3(side * x, y, -z),
                vec3(side * x, -y, -z),
                vec3(side * x, -y, z),
            ],
            Vec3::X * side,
        ));
        vertices.extend(plastic(
            [
                vec3(-x, side * y, -z),
                vec3(x, side * y, -z),
                vec3(x, side * y, z),
                vec3(-x, side * y, z),
            ],
            Vec3::Y * side,
        ));
    }
    vertices
}

pub fn disc() -> Vec<Vertex> {
    let rim = |segment: usize| Vec2::from_angle(segment as f32 / DISC_SEGMENTS as f32 * TAU);
    let mut vertices = Vec::new();
    for segment in 0..DISC_SEGMENTS {
        let (from, to) = (rim(segment), rim(segment + 1));
        let ring = [
            from * DISC_HOLE_RADIUS,
            from * DISC_RADIUS,
            to * DISC_RADIUS,
            to * DISC_HOLE_RADIUS,
        ];
        let label_uv = ring.map(|point| vec2(point.x, -point.y) / (2.0 * DISC_RADIUS) + 0.5);
        vertices.extend(quad(
            ring.map(|point| point.extend(DISC_HALF_THICKNESS)),
            Vec3::Z,
            label_uv,
            [Vec3::ONE; 4],
        ));
        vertices.extend(quad(
            ring.map(|point| point.extend(-DISC_HALF_THICKNESS)),
            Vec3::NEG_Z,
            [BLANK_UV; 4],
            [DISC_UNDERSIDE; 4],
        ));
    }
    vertices
}

pub fn backdrop(tint: Vec3, seconds: f32) -> Vec<Vertex> {
    let corner = |column: usize, row: usize| {
        let across = column as f32 / BACKDROP_COLUMNS as f32;
        let up = row as f32 / BACKDROP_ROWS as f32;
        let wave = (across * 5.0 + up * 3.0 + seconds * 0.7).sin() * 0.5 + 0.5;
        let glow = (1.0 - (up - 0.55).abs() * 1.7).max(0.0);
        let position = vec3(across * 2.0 - 1.0, up * 2.0 - 1.0, 0.0);
        (position, tint * (0.06 + glow * (0.25 + 0.4 * wave)))
    };
    let mut vertices = Vec::new();
    for column in 0..BACKDROP_COLUMNS {
        for row in 0..BACKDROP_ROWS {
            let corners = [
                corner(column, row),
                corner(column + 1, row),
                corner(column + 1, row + 1),
                corner(column, row + 1),
            ];
            vertices.extend(quad(
                corners.map(|(position, _)| position),
                Vec3::Z,
                [BLANK_UV; 4],
                corners.map(|(_, colour)| colour),
            ));
        }
    }
    vertices
}

fn cover_face(left: f32, right: f32, half_height: f32, z: f32, normal: Vec3) -> Vec<Vertex> {
    let cell = |column: usize, row: usize| {
        let uv = vec2(column as f32, row as f32) / CASE_FACE_CELLS as f32;
        let x = left + (right - left) * uv.x;
        (vec3(x, half_height * (1.0 - 2.0 * uv.y), z), uv)
    };
    let mut vertices = Vec::new();
    for column in 0..CASE_FACE_CELLS {
        for row in 0..CASE_FACE_CELLS {
            let corners = [
                cell(column, row),
                cell(column + 1, row),
                cell(column + 1, row + 1),
                cell(column, row + 1),
            ];
            vertices.extend(quad(
                corners.map(|(position, _)| position),
                normal,
                corners.map(|(_, uv)| uv),
                [Vec3::ONE; 4],
            ));
        }
    }
    vertices
}

pub fn quad(corners: [Vec3; 4], normal: Vec3, uvs: [Vec2; 4], colours: [Vec3; 4]) -> [Vertex; 6] {
    [0, 1, 2, 0, 2, 3].map(|corner| Vertex {
        position: corners[corner],
        normal,
        uv: uvs[corner],
        colour: colours[corner],
    })
}
