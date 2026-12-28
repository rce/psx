mod artwork;
mod metadata;
mod naming;

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use artwork::{accent_colour, shrink, shrink_disc};
use metadata::Metadata;
use naming::{display_title, game_key};
use rayon::prelude::*;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

struct Artwork {
    name: String,
    cover: PathBuf,
    disc: PathBuf,
}

fn main() -> Result<()> {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [artwork_dir, metadata_file, output_dir] = arguments.as_slice() else {
        return Err("Usage: importer <artwork dir> <metadata file> <output dir>".into());
    };

    let games = one_artwork_per_game(find_artwork(artwork_dir)?);
    let metadata = Metadata::parse(&fs::read_to_string(metadata_file)?);

    fs::create_dir_all(output_dir.join("covers"))?;
    fs::create_dir_all(output_dir.join("discs"))?;
    let imported: Vec<Result<String>> = games
        .par_iter()
        .map(|artwork| {
            import_game(artwork, &metadata, output_dir)
                .map_err(|error| format!("{}: {error}", artwork.name).into())
        })
        .collect();

    let (rows, failures): (Vec<_>, Vec<_>) = imported.into_iter().partition(|game| game.is_ok());
    for failure in failures.iter().filter_map(|failure| failure.as_ref().err()) {
        eprintln!("Skipped {failure}");
    }
    let mut rows: Vec<String> = rows.into_iter().flatten().collect();
    rows.sort_by_key(|row| row.to_lowercase());
    fs::write(output_dir.join("games.tsv"), rows.join("\n") + "\n")?;

    let without_details = rows.iter().filter(|row| row.contains("\t\t")).count();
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

    let details = metadata.find(&artwork.name);
    let [red, green, blue] = accent_colour(&cover);
    Ok([
        display_title(&artwork.name),
        details.year,
        details.genre,
        format!("{red:02x}{green:02x}{blue:02x}"),
        image_file,
    ]
    .join("\t"))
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
