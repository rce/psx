use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::artwork::{accent_colour, shrink, shrink_disc};
use crate::copy_protection::has_libcrypt;
use crate::disc_image::read_serial;
use crate::metadata::Metadata;
use crate::naming::{disc_number, game_key, title_key};
use crate::{Artwork, Result, create_library_dirs, find_artwork, game_row, write_game_list};

const GAMES_DIR_FROM_PLAYLIST: &str = "../../games";
const ACCENT_WITHOUT_ARTWORK: [u8; 3] = [190, 120, 60];

pub fn print_serials(games_dir: &Path) -> Result<()> {
    let serials: BTreeSet<String> = find_disc_images(games_dir)?
        .par_iter()
        .filter_map(|path| read_serial(path).ok().flatten())
        .collect();
    for serial in serials {
        println!("{serial}");
    }
    Ok(())
}

pub fn import(
    games_dir: &Path,
    covers_dir: &Path,
    artwork_dir: &Path,
    metadata_file: &Path,
    output_dir: &Path,
) -> Result<()> {
    let metadata = Metadata::parse(&fs::read_to_string(metadata_file)?);
    let artwork = ArtworkByTitle::new(find_artwork(artwork_dir)?);
    let discs = find_disc_images(games_dir)?
        .par_iter()
        .map(|path| identify(path, games_dir, &metadata))
        .collect();

    create_library_dirs(output_dir)?;
    for region in [Region::Pal, Region::Ntsc] {
        fs::create_dir_all(output_dir.join(region.playlist_dir()))?;
    }
    let imported = group_into_games(discs)
        .par_iter()
        .map(|discs| {
            let row = import_game(&discs[0], covers_dir, &artwork, &metadata, output_dir)
                .map_err(|error| format!("{}: {error}", discs[0].name))?;
            Ok(format!("{row}\t{}", write_playlist(discs, output_dir)?))
        })
        .collect();
    write_game_list(imported, output_dir)
}

struct GameDisc {
    path: PathBuf,
    file_name: String,
    serial: Option<String>,
    name: String,
}

impl GameDisc {
    fn number(&self) -> u32 {
        disc_number(&self.name)
            .or_else(|| disc_number(&self.file_name))
            .unwrap_or(1)
    }

    fn region(&self) -> Region {
        match &self.serial {
            Some(serial) if serial.starts_with("SLE") || serial.starts_with("SCE") => Region::Pal,
            _ => Region::Ntsc,
        }
    }
}

enum Region {
    Pal,
    Ntsc,
}

impl Region {
    fn playlist_dir(&self) -> &'static str {
        match self {
            Region::Pal => "playlists/pal",
            Region::Ntsc => "playlists/ntsc",
        }
    }
}

fn identify(path: &Path, games_dir: &Path, metadata: &Metadata) -> GameDisc {
    let file_name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let serial = read_serial(path).unwrap_or_else(|error| {
        eprintln!("Failed to read {}: {error}", path.display());
        None
    });
    if serial.as_deref().is_some_and(has_libcrypt) && !path.with_extension("sbi").exists() {
        eprintln!("{file_name} is copy-protected and may not run without {file_name}.sbi");
    }
    let known_name = serial
        .as_deref()
        .and_then(|serial| metadata.name_of(serial));
    GameDisc {
        path: path.strip_prefix(games_dir).unwrap_or(path).to_path_buf(),
        name: known_name.unwrap_or(&file_name).to_string(),
        serial,
        file_name,
    }
}

fn group_into_games(mut discs: Vec<GameDisc>) -> Vec<Vec<GameDisc>> {
    discs.sort_by_cached_key(|disc| (disc.number(), disc.serial.clone(), disc.path.clone()));
    let mut releases_seen: HashMap<(String, u32), usize> = HashMap::new();
    let mut games: BTreeMap<(String, usize), Vec<GameDisc>> = BTreeMap::new();
    for disc in discs {
        let game = game_key(&disc.name);
        let release = releases_seen
            .entry((game.clone(), disc.number()))
            .or_default();
        games.entry((game, *release)).or_default().push(disc);
        *release += 1;
    }
    games.into_values().collect()
}

fn write_playlist(discs: &[GameDisc], output_dir: &Path) -> Result<String> {
    let first = &discs[0];
    let playlist = format!("{}/{}.m3u", first.region().playlist_dir(), first.file_name);
    let entries: String = discs
        .iter()
        .map(|disc| format!("{GAMES_DIR_FROM_PLAYLIST}/{}\n", disc.path.display()))
        .collect();
    fs::write(output_dir.join(&playlist), entries)?;
    Ok(playlist)
}

fn import_game(
    game: &GameDisc,
    covers_dir: &Path,
    artwork: &ArtworkByTitle,
    metadata: &Metadata,
    output_dir: &Path,
) -> Result<String> {
    let same_title = artwork
        .find(&game.name)
        .or_else(|| artwork.find(&game.file_name));
    let cover_file = downloaded_cover(game, covers_dir)
        .or_else(|| same_title.map(|artwork| artwork.cover.clone()));
    let Some(cover_file) = cover_file else {
        eprintln!("No artwork for {}", game.name);
        return Ok(game_row(&game.name, metadata, ACCENT_WITHOUT_ARTWORK, ""));
    };

    let cover = shrink(&cover_file)?;
    let disc = match same_title {
        Some(artwork) => shrink_disc(&artwork.disc)?,
        None => cover.clone(),
    };
    let image_file = format!("{}.png", game.serial.as_ref().unwrap_or(&game.file_name));
    cover.save(output_dir.join("covers").join(&image_file))?;
    disc.save(output_dir.join("discs").join(&image_file))?;
    Ok(game_row(
        &game.name,
        metadata,
        accent_colour(&cover),
        &image_file,
    ))
}

fn downloaded_cover(game: &GameDisc, covers_dir: &Path) -> Option<PathBuf> {
    let cover = covers_dir.join(format!("{}.jpg", game.serial.as_ref()?));
    cover.exists().then_some(cover)
}

struct ArtworkByTitle {
    artwork: Vec<Artwork>,
    by_game: HashMap<String, usize>,
    by_title: HashMap<String, usize>,
}

impl ArtworkByTitle {
    fn new(artwork: Vec<Artwork>) -> Self {
        let mut by_game = HashMap::new();
        let mut by_title = HashMap::new();
        for (index, Artwork { name, .. }) in artwork.iter().enumerate() {
            by_game.entry(game_key(name)).or_insert(index);
            by_title.entry(title_key(name)).or_insert(index);
        }
        Self {
            artwork,
            by_game,
            by_title,
        }
    }

    fn find(&self, name: &str) -> Option<&Artwork> {
        self.by_game
            .get(&game_key(name))
            .or_else(|| self.by_title.get(&title_key(name)))
            .map(|index| &self.artwork[*index])
    }
}

fn find_disc_images(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut images = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            images.extend(find_disc_images(&path)?);
        } else if is_disc_image(&path) {
            images.push(path);
        }
    }
    Ok(images)
}

fn is_disc_image(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'));
    !hidden
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("chd"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artwork(name: &str) -> Artwork {
        Artwork {
            name: name.to_string(),
            cover: PathBuf::new(),
            disc: PathBuf::new(),
        }
    }

    fn disc(name: &str, serial: &str) -> GameDisc {
        GameDisc {
            path: PathBuf::from(format!("{name}.chd")),
            file_name: name.to_string(),
            serial: Some(serial.to_string()),
            name: name.to_string(),
        }
    }

    fn serials_by_game(discs: Vec<GameDisc>) -> Vec<Vec<String>> {
        group_into_games(discs)
            .into_iter()
            .map(|game| game.into_iter().filter_map(|disc| disc.serial).collect())
            .collect()
    }

    #[test]
    fn several_discs_become_one_game() {
        let games = serials_by_game(vec![
            disc("Final Fluffasy VII (Europe) (Disc 2 of 3)", "SCES-10867"),
            disc("Tomb Clawer (Europe)", "SLES-00718"),
            disc("Final Fluffasy VII (Europe) (Disc 1 of 3)", "SCES-00867"),
        ]);
        assert_eq!(
            games,
            [vec!["SCES-00867", "SCES-10867"], vec!["SLES-00718"]]
        );
    }

    #[test]
    fn releases_in_other_languages_stay_separate() {
        let games = serials_by_game(vec![
            disc("Final Fluffasy VII (Europe) (Disc 1 of 2)", "SCES-00868"),
            disc("Final Fluffasy VII (Europe) (Disc 1 of 2)", "SCES-00867"),
            disc("Final Fluffasy VII (Europe) (Disc 2 of 2)", "SCES-10867"),
            disc("Final Fluffasy VII (Europe) (Disc 2 of 2)", "SCES-10868"),
        ]);
        assert_eq!(
            games,
            [
                vec!["SCES-00867", "SCES-10867"],
                vec!["SCES-00868", "SCES-10868"]
            ]
        );
    }

    #[test]
    fn artwork_prefers_the_same_region_and_falls_back_to_the_title() {
        let artwork = ArtworkByTitle::new(vec![
            artwork("Tomb Clawer (Europe)"),
            artwork("Tomb Clawer (USA)"),
        ]);
        let found = |name| artwork.find(name).map(|artwork| artwork.name.as_str());
        assert_eq!(found("Tomb Clawer (USA)"), Some("Tomb Clawer (USA)"));
        assert_eq!(found("Tomb Clawer (Japan)"), Some("Tomb Clawer (Europe)"));
        assert_eq!(found("Dogs (Europe)"), None);
    }
}
