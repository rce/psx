mod artwork;
mod copy_protection;
mod disc_image;
mod metadata;
mod naming;
mod own_games;

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use artwork::{accent_colour, shrink, shrink_disc};
use metadata::Metadata;
use naming::{display_title, game_key};
use rayon::prelude::*;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

const USAGE: &str = "Usage:
  importer test-library <artwork dir> <metadata file> <output dir>
  importer serials <games dir>
  importer own-games <games dir> <covers dir> <artwork dir> <metadata file> <output dir>";

struct Artwork {
    name: String,
    cover: PathBuf,
    disc: PathBuf,
}

fn main() -> Result<()> {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let (command, paths) = arguments.split_first().ok_or(USAGE)?;
    match (command.to_str(), paths) {
        (Some("test-library"), [artwork_dir, metadata_file, output_dir]) => {
            import_test_library(artwork_dir, metadata_file, output_dir)
        }
        (Some("serials"), [games_dir]) => own_games::print_serials(games_dir),
        (
            Some("own-games"),
            [
                games_dir,
                covers_dir,
                artwork_dir,
                metadata_file,
                output_dir,
            ],
        ) => own_games::import(
            games_dir,
            covers_dir,
            artwork_dir,
            metadata_file,
            output_dir,
        ),
        _ => Err(USAGE.into()),
    }
}

fn import_test_library(artwork_dir: &Path, metadata_file: &Path, output_dir: &Path) -> Result<()> {
    let games = one_artwork_per_game(find_artwork(artwork_dir)?);
    let metadata = Metadata::parse(&fs::read_to_string(metadata_file)?);

    create_library_dirs(output_dir)?;
    let imported = games
        .par_iter()
        .map(|artwork| {
            import_game(artwork, &metadata, output_dir)
                .map_err(|error| format!("{}: {error}", artwork.name).into())
        })
        .collect();
    write_game_list(imported, output_dir)
}

fn create_library_dirs(output_dir: &Path) -> Result<()> {
    fs::create_dir_all(output_dir.join("covers"))?;
    fs::create_dir_all(output_dir.join("discs"))?;
    Ok(())
}

fn write_game_list(imported: Vec<Result<String>>, output_dir: &Path) -> Result<()> {
    let (rows, failures): (Vec<_>, Vec<_>) = imported.into_iter().partition(|game| game.is_ok());
    for failure in failures.iter().filter_map(|failure| failure.as_ref().err()) {
        eprintln!("Skipped {failure}");
    }
    let mut rows: Vec<String> = rows.into_iter().flatten().collect();
    rows.sort_by_key(|row| row.to_lowercase());
    fs::write(output_dir.join("games.tsv"), rows.join("\n") + "\n")?;

    let without_details = rows
        .iter()
        .filter(|row| row.split('\t').skip(1).take(2).any(str::is_empty))
        .count();
    println!(
        "Imported {} games, {} skipped, {without_details} without year or genre",
        rows.len(),
        failures.len()
    );
    Ok(())
}

fn find_artwork(artwork_dir: &Path) -> Result<Vec<Artwork>> {
    let mut covers = images_by_name(&artwork_dir.join("2dbox-lq"))?;
    covers.extend(images_by_name(&artwork_dir.join("2dbox"))?);
    let mut discs = images_by_name(&artwork_dir.join("disc-lq"))?;
    discs.extend(images_by_name(&artwork_dir.join("disc"))?);

    Ok(covers
        .into_iter()
        .filter_map(|(name, cover)| {
            let disc = discs.remove(&name)?;
            Some(Artwork { name, cover, disc })
        })
        .collect())
}

fn one_artwork_per_game(artwork: Vec<Artwork>) -> Vec<Artwork> {
    let mut first_discs = BTreeMap::new();
    for candidate in artwork {
        first_discs
            .entry(game_key(&candidate.name))
            .or_insert(candidate);
    }
    first_discs.into_values().collect()
}

fn import_game(artwork: &Artwork, metadata: &Metadata, output_dir: &Path) -> Result<String> {
    let cover = shrink(&artwork.cover)?;
    let disc = shrink_disc(&artwork.disc)?;
    let image_file = format!("{}.png", artwork.name);
    cover.save(output_dir.join("covers").join(&image_file))?;
    disc.save(output_dir.join("discs").join(&image_file))?;

    Ok(game_row(
        &artwork.name,
        metadata,
        accent_colour(&cover),
        &image_file,
    ))
}

fn game_row(name: &str, metadata: &Metadata, accent: [u8; 3], image_file: &str) -> String {
    let details = metadata.find(name);
    let [red, green, blue] = accent;
    [
        display_title(name),
        details.year,
        details.genre,
        format!("{red:02x}{green:02x}{blue:02x}"),
        image_file.to_string(),
    ]
    .join("\t")
}

fn images_by_name(directory: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut images = BTreeMap::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "png")
            && let Some(name) = path.file_stem().and_then(|stem| stem.to_str())
        {
            images.insert(name.to_string(), path.clone());
        }
    }
    Ok(images)
}
