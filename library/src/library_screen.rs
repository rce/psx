use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::time::Duration;

use glam::camera::rh::proj::opengl::{orthographic, perspective};
use glam::camera::rh::view::look_at_mat4;
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3, vec2, vec3};

use crate::artwork_loader::{ArtworkLoader, LoadedArtwork};
use crate::carousel::{Carousel, LARGEST_CLOSED_RING, Placement};
use crate::catalog::{Game, initial, steps_to_next_letter};
use crate::cover_art::Image;
use crate::geometry::{Vertex, backdrop, disc, jewel_case, quad};
use crate::input::Navigation;
use crate::renderer::{Mesh, Renderer, Shading, Texture};
use crate::search::{Search, SearchEdit};
use crate::text::{GLYPH_SIZE, fit_title, font_atlas, layout_centred, layout_from};

pub const LEAVING_TIME: Duration = Duration::from_millis(500);

const ENTRANCE_SECONDS: f32 = 1.6;
const ENTRANCE_SPIN: f32 = -4.0;
const LABELS_APPEAR: f32 = 0.6;
const SCREEN_MARGIN: f32 = 16.0;
const WHITE: Vec3 = Vec3::ONE;
const DIM: Vec3 = Vec3::new(0.62, 0.62, 0.72);
const PRELOADED_NEIGHBOURS: i32 = 10;
const PRELOADED_AFTER_SKIP: i32 = 3;
const ARTWORK_APPEARS_SECONDS: f32 = 0.25;
const SEARCH_TOP: f32 = 12.0;
const SEARCH_PANEL: Vec3 = Vec3::new(0.05, 0.05, 0.08);
const BUTTON_SIZE: Vec2 = Vec2::new(20.0, 12.0);
const BUTTON_FACE: Vec3 = Vec3::new(0.62, 0.62, 0.66);
const BUTTON_SHADE: Vec3 = Vec3::new(0.32, 0.32, 0.36);
const BUTTON_INK: Vec3 = Vec3::new(0.10, 0.10, 0.12);
const CASE_SPACING: f32 = 1.6;
const SMALLEST_RING_RADIUS: f32 = 1.2;
const FOG_BRIGHTNESS: f32 = 0.35;
const DISC_TURNS_PER_SECOND: f32 = 0.35;

pub struct LibraryScreen {
    games: Vec<Game>,
    carousel: Carousel,
    backdrop_colour: Vec3,
    seconds: f32,
    entrance: f32,
    leaving: bool,
    loader: ArtworkLoader,
    wanted_artwork: Vec<usize>,
    artwork: HashMap<usize, ArtworkTextures>,
    search: Option<Search>,
    previous_letter: LetterSkip,
    next_letter: LetterSkip,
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
            leaving: false,
            loader: ArtworkLoader::start(&games),
            wanted_artwork: Vec::new(),
            artwork: HashMap::new(),
            search: None,
            previous_letter: LetterSkip::find(&games, 0, -1),
            next_letter: LetterSkip::find(&games, 0, 1),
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

    pub fn has_entered(&self) -> bool {
        self.entrance >= LABELS_APPEAR
    }

    pub fn leave(&mut self) {
        self.leaving = true;
    }

    pub fn select(&mut self, game: usize) {
        self.show(Some(game));
    }

    pub fn selected(&self) -> usize {
        self.carousel.selected()
    }

    pub fn navigate(&mut self, navigation: Navigation) {
        let steps = match navigation {
            Navigation::Browse(steps) => {
                if let Some(search) = &self.search {
                    let next = search.step(self.carousel.selected(), steps);
                    return self.show(next);
                }
                steps
            }
            Navigation::SkipLetter(..0) => self.previous_letter.steps,
            Navigation::SkipLetter(_) => self.next_letter.steps,
        };
        self.carousel.browse(steps);
        self.refresh_letter_skips();
    }

    pub fn edit_search(&mut self, edit: SearchEdit) {
        match edit {
            SearchEdit::Type(text) => {
                if self.search.is_none() && text.trim().is_empty() {
                    return;
                }
                let search = self
                    .search
                    .get_or_insert_with(|| Search::start(self.carousel.selected()));
                let found = search.type_text(&text, &self.games);
                self.show(found);
            }
            SearchEdit::Erase => {
                if let Some(search) = &mut self.search {
                    let found = search.erase(&self.games);
                    let emptied = search.query.is_empty();
                    self.show(found);
                    if emptied {
                        self.cancel_search();
                    }
                }
            }
        }
    }

    pub fn accept_search(&mut self) -> bool {
        self.search.take().is_some()
    }

    pub fn cancel_search(&mut self) -> bool {
        let Some(search) = self.search.take() else {
            return false;
        };
        self.show(Some(search.started_from));
        true
    }

    fn show(&mut self, game: Option<usize>) {
        if let Some(game) = game {
            self.carousel.browse_to(game);
            self.refresh_letter_skips();
        }
    }

    fn refresh_letter_skips(&mut self) {
        let selected = self.carousel.selected();
        self.previous_letter = LetterSkip::find(&self.games, selected, -1);
        self.next_letter = LetterSkip::find(&self.games, selected, 1);
    }

    pub fn update(&mut self, elapsed: Duration) {
        self.seconds += elapsed.as_secs_f32();
        let entrance_speed = if self.leaving {
            -1.0 / LEAVING_TIME.as_secs_f32()
        } else {
            1.0 / ENTRANCE_SECONDS
        };
        self.entrance = (self.entrance + elapsed.as_secs_f32() * entrance_speed).clamp(0.0, 1.0);
        self.carousel.update(elapsed);
        for textures in self.artwork.values_mut() {
            textures.shown_for += elapsed.as_secs_f32();
        }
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
        if self.has_entered() {
            self.draw_labels(renderer);
        }
        Ok(())
    }

    pub fn load_artwork(&mut self, renderer: &Renderer) -> Result<(), String> {
        let wanted = self.artwork_to_keep();
        let finished: Vec<LoadedArtwork> = self.loader.finished().collect();
        for LoadedArtwork { game, cover, disc } in finished {
            if wanted.contains(&game) && !self.artwork.contains_key(&game) {
                let textures = ArtworkTextures {
                    cover: upload(renderer, &cover)?,
                    disc: upload(renderer, &disc)?,
                    shown_for: 0.0,
                };
                self.artwork.insert(game, textures);
            }
        }
        for (_, textures) in self.artwork.extract_if(|game, _| !wanted.contains(game)) {
            renderer.delete_texture(textures.cover);
            renderer.delete_texture(textures.disc);
        }
        if wanted != self.wanted_artwork {
            let missing = wanted
                .iter()
                .copied()
                .filter(|game| !self.artwork.contains_key(game));
            self.loader.want_only(missing.collect());
            self.wanted_artwork = wanted;
        }
        Ok(())
    }

    fn artwork_to_keep(&self) -> Vec<usize> {
        let around = |centre: i32, reach: i32| {
            (0..=reach).flat_map(move |distance| [centre + distance, centre - distance])
        };
        let nearby = around(0, PRELOADED_NEIGHBOURS)
            .chain(around(self.next_letter.steps, PRELOADED_AFTER_SKIP))
            .chain(around(self.previous_letter.steps, PRELOADED_AFTER_SKIP))
            .map(|steps| self.carousel.game_at(steps));
        let passing_by = self.carousel.placements().into_iter().map(|case| case.game);

        let mut seen = HashSet::new();
        nearby
            .chain(passing_by)
            .filter(|game| seen.insert(*game))
            .collect()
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
        let fog = self.backdrop_colour * FOG_BRIGHTNESS;
        for Placement {
            game,
            offset,
            visibility,
        } in self.carousel.placements()
        {
            let Some(textures) = self.artwork.get(&game) else {
                continue;
            };
            let appeared = (textures.shown_for / ARTWORK_APPEARS_SECONDS).min(1.0);
            let shading = Shading::Lit {
                fog,
                visibility: visibility * appeared,
            };
            let case = self.case_placement(offset) * Mat4::from_scale(Vec3::splat(self.opened()));
            renderer.draw(&self.case_mesh, &textures.cover, camera, case, shading);

            let pulled_out = focus(offset);
            if pulled_out > 0.0 {
                let disc = case * self.disc_placement(pulled_out);
                renderer.draw(&self.disc_mesh, &textures.disc, camera, disc, shading);
            }
        }
    }

    fn opened(&self) -> f32 {
        1.0 - (1.0 - self.entrance).powi(3)
    }

    fn cases_on_ring(&self) -> f32 {
        self.games.len().min(LARGEST_CLOSED_RING) as f32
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
        renderer.clear_depth();
        self.draw_letter_skips(renderer, pixels);
        if let Some(search) = &self.search {
            renderer.clear_depth();
            self.draw_search(search, renderer, pixels);
        }
    }

    fn draw_search(&self, search: &Search, renderer: &Renderer, pixels: Mat4) {
        let centre = renderer.resolution().0 as f32 / 2.0;
        let cursor = if self.seconds.fract() < 0.5 { "_" } else { " " };
        let query = format!("Search: {}{cursor}", search.query);
        let result = match search.position_of(self.carousel.selected()) {
            Some(position) => format!("{} of {}", position + 1, search.matches.len()),
            None => "No games found".to_string(),
        };

        let half_width = query.chars().count().max(16) as f32 * GLYPH_SIZE / 2.0 + 8.0;
        let panel = rectangle(
            vec2(centre - half_width, SEARCH_TOP),
            vec2(centre + half_width, SEARCH_TOP + 32.0),
            SEARCH_PANEL,
        );
        renderer.draw_once(&panel, &self.blank, pixels, Shading::Flat);
        let mut writing = layout_centred(&query, centre, SEARCH_TOP + 6.0, 1.0, WHITE);
        writing.extend(layout_centred(&result, centre, SEARCH_TOP + 18.0, 1.0, DIM));
        renderer.draw_once(&writing, &self.font, pixels, Shading::Flat);
    }

    fn draw_letter_skips(&self, renderer: &Renderer, pixels: Mat4) {
        let (width, height) = renderer.resolution();
        let top = height as f32 - 18.0 - BUTTON_SIZE.y;
        let right = width as f32 - SCREEN_MARGIN;
        let beside_button = BUTTON_SIZE.x + 6.0;

        let mut buttons = Vec::new();
        let mut writing = Vec::new();
        for (skip, name, button_left, letter_left) in [
            (
                &self.previous_letter,
                "L1",
                SCREEN_MARGIN,
                SCREEN_MARGIN + beside_button,
            ),
            (
                &self.next_letter,
                "R1",
                right - BUTTON_SIZE.x,
                right - beside_button - 2.0 * GLYPH_SIZE,
            ),
        ] {
            if skip.steps != 0 {
                let letter = skip.letter.to_string();
                buttons.extend(shoulder_button(vec2(button_left, top)));
                writing.extend(layout_from(
                    name,
                    button_left + 2.0,
                    top + 2.0,
                    1.0,
                    BUTTON_INK,
                ));
                writing.extend(layout_from(
                    &letter,
                    letter_left + 1.0,
                    top - 1.0,
                    2.0,
                    Vec3::ZERO,
                ));
                writing.extend(layout_from(&letter, letter_left, top - 2.0, 2.0, DIM));
            }
        }
        renderer.draw_once(&buttons, &self.blank, pixels, Shading::Flat);
        renderer.draw_once(&writing, &self.font, pixels, Shading::Flat);
    }
}

struct ArtworkTextures {
    cover: Texture,
    disc: Texture,
    shown_for: f32,
}

struct LetterSkip {
    steps: i32,
    letter: char,
}

impl LetterSkip {
    fn find(games: &[Game], selected: usize, direction: i32) -> Self {
        let steps = steps_to_next_letter(games, selected, direction);
        let landing = (selected as i32 + steps).rem_euclid(games.len() as i32) as usize;
        Self {
            steps,
            letter: initial(&games[landing].title),
        }
    }
}

fn shoulder_button(corner: Vec2) -> Vec<Vertex> {
    let end = corner + BUTTON_SIZE;
    let (across, down) = (Vec2::X, Vec2::Y);
    [
        rectangle(corner + across, end - across, BUTTON_SHADE),
        rectangle(corner + down, end - down, BUTTON_SHADE),
        rectangle(corner + across, end - across - down * 2.0, BUTTON_FACE),
        rectangle(corner + down, end - down * 3.0, BUTTON_FACE),
    ]
    .concat()
}

fn rectangle(from: Vec2, to: Vec2, colour: Vec3) -> [Vertex; 6] {
    let corners = [from, vec2(to.x, from.y), to, vec2(from.x, to.y)];
    quad(
        corners.map(|point| point.extend(0.0)),
        Vec3::Z,
        [Vec2::ZERO; 4],
        [colour; 4],
    )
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
