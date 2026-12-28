use std::fs;
use std::path::{Path, PathBuf};

use glam::{Vec3, vec3};

const STRAY_FURS: [Vec3; 3] = [
    Vec3::new(0.95, 0.50, 0.15),
    Vec3::new(0.80, 0.80, 0.82),
    Vec3::new(0.25, 0.25, 0.30),
];

#[derive(Clone)]
pub struct Game {
    pub title: String,
    pub year: String,
    pub genre: String,
    pub accent: Vec3,
    pub artwork: Artwork,
    pub playlist: Option<PathBuf>,
}

#[derive(Clone)]
pub enum Artwork {
    Drawn(CatPortrait),
    Files { cover: PathBuf, disc: PathBuf },
}

#[derive(Clone)]
pub struct CatPortrait {
    pub fur: Vec3,
    pub accent: Vec3,
    pub pattern: CoverPattern,
}

#[derive(Clone, Copy)]
pub enum CoverPattern {
    Sunburst,
    Stripes,
    Dots,
    Checkers,
}

pub fn load_games(library_dir: &Path) -> Result<Vec<Game>, String> {
    let list = library_dir.join("games.tsv");
    let rows = fs::read_to_string(&list)
        .map_err(|error| format!("Failed to read {}: {error}", list.display()))?;
    let games = rows
        .lines()
        .map(|row| parse_game(row, library_dir).ok_or(format!("Invalid game: {row}")))
        .collect::<Result<Vec<_>, _>>()?;
    if games.is_empty() {
        return Err(format!("No games in {}", list.display()));
    }
    Ok(games)
}

pub fn placeholder_games() -> Vec<Game> {
    use CoverPattern::*;
    vec![
        cat_game(
            "Meowtal Gear Solid",
            1998,
            "Stealth",
            (0.45, 0.50, 0.48),
            (0.15, 0.45, 0.35),
            Stripes,
        ),
        cat_game(
            "Final Fluffasy VII",
            1997,
            "RPG",
            (0.95, 0.80, 0.35),
            (0.10, 0.55, 0.60),
            Sunburst,
        ),
        cat_game(
            "Cat Bandicoot",
            1996,
            "Platformer",
            (0.95, 0.50, 0.15),
            (0.20, 0.35, 0.85),
            Dots,
        ),
        cat_game(
            "Tomb Clawer",
            1996,
            "Adventure",
            (0.55, 0.35, 0.22),
            (0.75, 0.55, 0.20),
            Checkers,
        ),
        cat_game(
            "Silent Hiss",
            1999,
            "Horror",
            (0.80, 0.80, 0.82),
            (0.50, 0.10, 0.12),
            Stripes,
        ),
        cat_game(
            "Spyro the Kitten",
            1998,
            "Platformer",
            (0.60, 0.35, 0.80),
            (0.85, 0.60, 0.15),
            Sunburst,
        ),
        cat_game(
            "Gran Purrismo 2",
            1999,
            "Racing",
            (0.25, 0.25, 0.30),
            (0.80, 0.15, 0.20),
            Checkers,
        ),
        cat_game(
            "Pawrappa",
            1996,
            "Rhythm",
            (0.95, 0.90, 0.80),
            (0.85, 0.35, 0.60),
            Dots,
        ),
    ]
}

pub fn steps_to_next_letter(games: &[Game], selected: usize, direction: i32) -> i32 {
    let count = games.len() as i32;
    let initial_at = |steps: i32| {
        let index = (selected as i32 + steps).rem_euclid(count) as usize;
        initial(&games[index].title)
    };
    let starts_a_letter = |steps: &i32| initial_at(*steps) != initial_at(*steps - 1);
    (1..count)
        .map(|distance| distance * direction)
        .find(starts_a_letter)
        .unwrap_or(0)
}

pub fn initial(title: &str) -> char {
    let first = title.chars().next().unwrap_or(' ').to_ascii_uppercase();
    if first.is_ascii_alphabetic() {
        first
    } else {
        '#'
    }
}

fn parse_game(row: &str, library_dir: &Path) -> Option<Game> {
    let columns: Vec<_> = row.split('\t').collect();
    let (details, playlist) = columns.split_first_chunk()?;
    let [title, year, genre, accent, image_file] = *details;
    let playlist = match playlist {
        [] => None,
        [playlist] => Some(library_dir.join(playlist)),
        _ => return None,
    };
    let accent = parse_colour(accent)?;
    let artwork = if image_file.is_empty() {
        Artwork::Drawn(cat_for(title, accent))
    } else {
        Artwork::Files {
            cover: library_dir.join("covers").join(image_file),
            disc: library_dir.join("discs").join(image_file),
        }
    };
    Some(Game {
        title: title.to_string(),
        year: year.to_string(),
        genre: genre.to_string(),
        accent,
        artwork,
        playlist,
    })
}

fn cat_for(title: &str, accent: Vec3) -> CatPortrait {
    use CoverPattern::*;
    let number = title.bytes().map(usize::from).sum::<usize>();
    CatPortrait {
        fur: STRAY_FURS[number % STRAY_FURS.len()],
        accent,
        pattern: [Sunburst, Stripes, Dots, Checkers][number % 4],
    }
}

fn parse_colour(hex: &str) -> Option<Vec3> {
    let channel = |start: usize| {
        let value = u8::from_str_radix(hex.get(start..start + 2)?, 16).ok()?;
        Some(f32::from(value) / 255.0)
    };
    Some(vec3(channel(0)?, channel(2)?, channel(4)?))
}

fn cat_game(
    title: &str,
    year: u16,
    genre: &str,
    fur: (f32, f32, f32),
    accent: (f32, f32, f32),
    pattern: CoverPattern,
) -> Game {
    let accent = Vec3::from(accent);
    Game {
        title: title.to_string(),
        year: year.to_string(),
        genre: genre.to_string(),
        accent,
        artwork: Artwork::Drawn(CatPortrait {
            fur: Vec3::from(fur),
            accent,
            pattern,
        }),
        playlist: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn games(titles: &[&str]) -> Vec<Game> {
        titles
            .iter()
            .map(|title| {
                parse_game(
                    &format!("{title}\t1998\tRPG\tff8000\tcat.png"),
                    Path::new("/"),
                )
            })
            .collect::<Option<_>>()
            .unwrap()
    }

    #[test]
    fn skipping_forward_lands_on_the_next_letter() {
        let games = games(&["Azteclaw", "Catnip", "Claws", "Meow"]);
        assert_eq!(steps_to_next_letter(&games, 1, 1), 2);
        assert_eq!(steps_to_next_letter(&games, 3, 1), 1);
    }

    #[test]
    fn skipping_back_lands_on_the_start_of_a_letter() {
        let games = games(&["Azteclaw", "Catnip", "Claws", "Meow"]);
        assert_eq!(steps_to_next_letter(&games, 2, -1), -1);
        assert_eq!(steps_to_next_letter(&games, 3, -1), -2);
    }

    #[test]
    fn skipping_stays_put_when_all_share_a_letter() {
        assert_eq!(steps_to_next_letter(&games(&["Meow", "Mew"]), 0, 1), 0);
        assert_eq!(steps_to_next_letter(&games(&["Meow"]), 0, 1), 0);
    }

    #[test]
    fn numbers_and_symbols_share_a_group() {
        let games = games(&["007 Paws", "3 Kittens", "Azteclaw"]);
        assert_eq!(steps_to_next_letter(&games, 0, 1), 2);
    }

    #[test]
    fn games_without_artwork_get_a_cat() {
        let artwork = |row| parse_game(row, Path::new("/")).unwrap().artwork;
        assert!(matches!(artwork("Meow\t\t\tff8000\t"), Artwork::Drawn(_)));
        assert!(matches!(
            artwork("Meow\t\t\tff8000\tcat.png"),
            Artwork::Files { .. }
        ));
    }

    #[test]
    fn only_games_with_a_playlist_can_be_played() {
        let playlist = |row| parse_game(row, Path::new("/cats")).unwrap().playlist;
        assert_eq!(playlist("Meow\t1998\tRPG\tff8000\tcat.png"), None);
        assert_eq!(
            playlist("Meow\t1998\tRPG\tff8000\tcat.png\tplaylists/pal/Meow.m3u"),
            Some(PathBuf::from("/cats/playlists/pal/Meow.m3u"))
        );
    }

    #[test]
    fn rejects_malformed_rows() {
        assert!(parse_game("Meow\t1998", Path::new("/")).is_none());
        assert!(parse_game("Meow\t1998\tRPG\tpurple\tcat.png", Path::new("/")).is_none());
    }
}
