use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, TryIter, channel};
use std::thread;

use crate::catalog::{Artwork, Game};
use crate::cover_art::{Image, paint_cover, paint_disc};
use crate::png_image::read_png;

pub struct LoadedArtwork {
    pub game: usize,
    pub cover: Image,
    pub disc: Image,
}

pub struct ArtworkLoader {
    wanted: Sender<Vec<usize>>,
    loaded: Receiver<LoadedArtwork>,
}

impl ArtworkLoader {
    pub fn start(games: &[Game]) -> Self {
        let artwork = games.iter().map(|game| game.artwork.clone()).collect();
        let (wanted, wanted_receiver) = channel();
        let (loaded_sender, loaded) = channel();
        thread::spawn(move || load_latest_wanted(artwork, wanted_receiver, loaded_sender));
        Self { wanted, loaded }
    }

    pub fn want_only(&self, games: Vec<usize>) {
        self.wanted
            .send(games)
            .expect("the loader thread outlives the menu");
    }

    pub fn finished(&self) -> TryIter<'_, LoadedArtwork> {
        self.loaded.try_iter()
    }
}

fn load_latest_wanted(
    artwork: Vec<Artwork>,
    wanted: Receiver<Vec<usize>>,
    loaded: Sender<LoadedArtwork>,
) {
    while let Ok(request) = wanted.recv() {
        let mut remaining = request.into_iter();
        while let Some(game) = remaining.next() {
            let (cover, disc) = load(&artwork[game]);
            if loaded.send(LoadedArtwork { game, cover, disc }).is_err() {
                return;
            }
            if let Some(newer) = wanted.try_iter().last() {
                remaining = newer.into_iter();
            }
        }
    }
}

fn load(artwork: &Artwork) -> (Image, Image) {
    match artwork {
        Artwork::Drawn(cat) => (paint_cover(cat), paint_disc(cat)),
        Artwork::Files { cover, disc } => (read_or_blank(cover), read_or_blank(disc)),
    }
}

fn read_or_blank(path: &Path) -> Image {
    read_png(path).unwrap_or_else(|error| {
        eprintln!("Failed to load {}: {error}", path.display());
        Image::blank()
    })
}
