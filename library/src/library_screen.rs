use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::Duration;

use glam::camera::rh::proj::opengl::{orthographic, perspective};
use glam::camera::rh::view::look_at_mat4;
use glam::{EulerRot, Mat4, Quat, Vec3, vec3};

use crate::artwork_loader::{ArtworkLoader, LoadedArtwork};
use crate::carousel::Carousel;
use crate::catalog::{Game, steps_to_next_letter};
use crate::cover_art::Image;
use crate::geometry::{backdrop, disc, jewel_case};
use crate::input::Navigation;
use crate::renderer::{Mesh, Renderer, Shading, Texture};
use crate::text::{GLYPH_SIZE, fit_title, font_atlas, layout_centred};

const ENTRANCE_SECONDS: f32 = 1.6;
const ENTRANCE_SPIN: f32 = -4.0;
const LABELS_APPEAR: f32 = 0.6;
const SCREEN_MARGIN: f32 = 16.0;
const WHITE: Vec3 = Vec3::ONE;
const DIM: Vec3 = Vec3::new(0.62, 0.62, 0.72);
const MOST_CASES_ON_RING: usize = 10;
const CASE_SPACING: f32 = 1.75;
const SMALLEST_RING_RADIUS: f32 = 1.2;
const FOG_BRIGHTNESS: f32 = 0.35;
const DISC_TURNS_PER_SECOND: f32 = 0.35;

pub struct LibraryScreen {
    games: Vec<Game>,
    carousel: Carousel,
    backdrop_colour: Vec3,
    seconds: f32,
    entrance: f32,
    loader: ArtworkLoader,
    wanted_artwork: Vec<usize>,
    artwork: HashMap<usize, ArtworkTextures>,
    missing_artwork: Texture,
    font: Texture,
    blank: Texture,
    case_mesh: Mesh,
    disc_mesh: Mesh,
}

impl LibraryScreen {
    pub fn new(games: Vec<Game>, renderer: &Renderer) -> Result<Self, String> {
        Ok(Self {
            carousel: Carousel::new(games.len()),
            backdrop_colour: Vec3::ZERO,
            seconds: 0.0,
            entrance: 1.0,
            loader: ArtworkLoader::start(&games),
            wanted_artwork: Vec::new(),
            artwork: HashMap::new(),
            missing_artwork: upload(renderer, &Image::blank())?,
            font: upload(renderer, &font_atlas())?,
            blank: renderer.create_texture(1, 1, &[255; 4])?,
            case_mesh: renderer.create_mesh(&jewel_case())?,
            disc_mesh: renderer.create_mesh(&disc())?,
            games,
        })
    }

    pub fn enter(&mut self) {
        self.entrance = 0.0;
    }

    pub fn navigate(&mut self, navigation: Navigation) {
        let steps = match navigation {
            Navigation::Browse(steps) => steps,
            Navigation::SkipLetter(direction) => {
                steps_to_next_letter(&self.games, self.carousel.selected(), direction)
            }
        };
        self.carousel.browse(steps);
    }

    pub fn update(&mut self, elapsed: Duration) {
        self.seconds += elapsed.as_secs_f32();
        self.entrance = (self.entrance + elapsed.as_secs_f32() / ENTRANCE_SECONDS).min(1.0);
        self.carousel.update(elapsed);
        let accent = self.selected_game().accent;
        self.backdrop_colour = self
            .backdrop_colour
            .lerp(accent, 1.0 - (-4.0 * elapsed.as_secs_f32()).exp());
    }

    pub fn draw(&mut self, renderer: &Renderer) -> Result<(), String> {
        self.load_artwork(renderer)?;
        self.draw_backdrop(renderer);
        renderer.clear_depth();
        self.draw_carousel(renderer);
        renderer.clear_depth();
        if self.entrance >= LABELS_APPEAR {
            self.draw_labels(renderer);
        }
        Ok(())
    }

    pub fn load_artwork(&mut self, renderer: &Renderer) -> Result<(), String> {
        let visible = self.visible_games();
        let finished: Vec<LoadedArtwork> = self.loader.finished().collect();
        for LoadedArtwork { game, cover, disc } in finished {
            if visible.contains(&game) && !self.artwork.contains_key(&game) {
                let textures = ArtworkTextures {
                    cover: upload(renderer, &cover)?,
                    disc: upload(renderer, &disc)?,
                };
                self.artwork.insert(game, textures);
            }
        }
        for (_, textures) in self.artwork.extract_if(|game, _| !visible.contains(game)) {
            renderer.delete_texture(textures.cover);
            renderer.delete_texture(textures.disc);
        }
        if visible != self.wanted_artwork {
            let missing = visible.iter().copied();
            self.loader.want_only(
                missing
                    .filter(|game| !self.artwork.contains_key(game))
                    .collect(),
            );
            self.wanted_artwork = visible;
        }
        Ok(())
    }

    fn visible_games(&self) -> Vec<usize> {
        let distance = |game: &usize| self.carousel.offset_from_centre(*game).abs();
        let mut visible: Vec<usize> = (0..self.games.len())
            .filter(|game| self.scale_on_ring(self.carousel.offset_from_centre(*game)) > 0.0)
            .collect();
        visible.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        visible
    }

    fn selected_game(&self) -> &Game {
        &self.games[self.carousel.selected()]
    }

    fn draw_backdrop(&self, renderer: &Renderer) {
        renderer.draw_once(
            &backdrop(self.backdrop_colour, self.seconds),
            &self.blank,
            Mat4::IDENTITY,
            Shading::Flat,
        );
    }

    fn draw_carousel(&self, renderer: &Renderer) {
        let camera = camera(renderer.aspect_ratio());
        let shading = Shading::Lit {
            fog: self.backdrop_colour * FOG_BRIGHTNESS,
        };
        for &game in &self.wanted_artwork {
            let offset = self.carousel.offset_from_centre(game);
            let scale = self.scale_on_ring(offset) * self.opened();
            let (cover, print) = match self.artwork.get(&game) {
                Some(textures) => (&textures.cover, &textures.disc),
                None => (&self.missing_artwork, &self.missing_artwork),
            };
            let case = self.case_placement(offset) * Mat4::from_scale(Vec3::splat(scale));
            renderer.draw(&self.case_mesh, cover, camera, case, shading);

            let pulled_out = focus(offset);
            if pulled_out > 0.0 {
                let disc = case * self.disc_placement(pulled_out);
                renderer.draw(&self.disc_mesh, print, camera, disc, shading);
            }
        }
    }

    fn opened(&self) -> f32 {
        1.0 - (1.0 - self.entrance).powi(3)
    }

    fn cases_on_ring(&self) -> f32 {
        self.games.len().min(MOST_CASES_ON_RING) as f32
    }

    fn scale_on_ring(&self, offset: f32) -> f32 {
        if self.games.len() <= MOST_CASES_ON_RING {
            1.0
        } else {
            ((self.cases_on_ring() / 2.0 - offset.abs()) * 2.0).clamp(0.0, 1.0)
        }
    }

    fn case_placement(&self, offset: f32) -> Mat4 {
        let focus = focus(offset);
        let still_closed = 1.0 - self.opened();
        let angle = offset / self.cases_on_ring() * TAU + still_closed * ENTRANCE_SPIN;
        let radius = (self.cases_on_ring() * CASE_SPACING / TAU).max(SMALLEST_RING_RADIUS);
        let on_ring =
            vec3(angle.sin(), 0.0, angle.cos()) * radius * self.opened() - Vec3::Z * radius;
        let towards_viewer = vec3(-0.22, 0.1 + (self.seconds * 1.6).sin() * 0.03, 0.5) * focus;
        let sway = 0.18 + (self.seconds * 0.9).sin() * 0.2;
        Mat4::from_rotation_translation(
            Quat::from_euler(EulerRot::YXZ, angle + focus * sway, focus * -0.2, 0.0),
            on_ring + towards_viewer,
        )
    }

    fn disc_placement(&self, pulled_out: f32) -> Mat4 {
        let eased = pulled_out * pulled_out * (3.0 - 2.0 * pulled_out);
        Mat4::from_translation(vec3(eased * 0.56, 0.0, 0.0))
            * Mat4::from_rotation_z(-self.seconds * DISC_TURNS_PER_SECOND * TAU)
    }

    fn draw_labels(&self, renderer: &Renderer) {
        let (width, height) = renderer.resolution();
        let (centre, bottom) = (width as f32 / 2.0, height as f32);
        let game = self.selected_game();
        let details = format!("{}  {}", game.year, game.genre);
        let (title, title_scale) = fit_title(&game.title, width as f32 - 2.0 * SCREEN_MARGIN);
        let counter = format!("{} / {}", self.carousel.selected() + 1, self.games.len());

        let mut labels = Vec::new();
        for (text, y, scale, colour) in [
            (
                title.as_str(),
                bottom - 56.0 - GLYPH_SIZE * title_scale / 2.0,
                title_scale,
                WHITE,
            ),
            (details.trim(), bottom - 42.0, 1.0, DIM),
            (counter.as_str(), bottom - 16.0 - GLYPH_SIZE, 1.0, DIM),
        ] {
            labels.extend(layout_centred(
                text,
                centre + 1.0,
                y + 1.0,
                scale,
                Vec3::ZERO,
            ));
            labels.extend(layout_centred(text, centre, y, scale, colour));
        }
        let pixels = orthographic(0.0, width as f32, bottom, 0.0, -1.0, 1.0);
        renderer.draw_once(&labels, &self.font, pixels, Shading::Flat);
    }
}

struct ArtworkTextures {
    cover: Texture,
    disc: Texture,
}

fn upload(renderer: &Renderer, image: &Image) -> Result<Texture, String> {
    renderer.create_texture(image.width, image.height, &image.rgba)
}

fn focus(offset: f32) -> f32 {
    (1.0 - offset.abs()).max(0.0)
}

fn camera(aspect_ratio: f32) -> Mat4 {
    perspective(40f32.to_radians(), aspect_ratio, 0.1, 50.0)
        * look_at_mat4(vec3(0.0, 1.7, 4.1), vec3(0.0, -0.45, -0.6), Vec3::Y)
}
