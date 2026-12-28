use std::collections::HashMap;

use crate::naming::{game_key, title_key};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Details {
    pub year: String,
    pub genre: String,
}

pub struct Metadata {
    by_game: HashMap<String, Details>,
    by_title: HashMap<String, Details>,
}

impl Metadata {
    pub fn parse(dat: &str) -> Self {
        let mut metadata = Self {
            by_game: HashMap::new(),
            by_title: HashMap::new(),
        };
        for entry in dat.split("\ngame (").skip(1) {
            let Some(name) = field(entry, "name") else {
                continue;
            };
            let details = Details {
                year: field(entry, "releaseyear").unwrap_or_default().to_string(),
                genre: field(entry, "genre").unwrap_or_default().to_string(),
            };
            metadata
                .by_game
                .entry(game_key(name))
                .or_insert(details.clone());
            metadata.by_title.entry(title_key(name)).or_insert(details);
        }
        metadata
    }

    pub fn find(&self, name: &str) -> Details {
        self.by_game
            .get(&game_key(name))
            .or_else(|| self.by_title.get(&title_key(name)))
            .cloned()
            .unwrap_or_default()
    }
}

fn field<'a>(entry: &'a str, key: &str) -> Option<&'a str> {
    entry.lines().find_map(|line| {
        line.trim_start()
            .strip_prefix(key)?
            .strip_prefix(" \"")?
            .strip_suffix('"')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAT: &str = "clrmamepro (\n)\n\ngame (\n\tname \"Tomb Clawer (Europe)\"\n\treleaseyear \"1997\"\n\tgenre \"Adventure\"\n)\n\ngame (\n\tname \"Tomb Clawer (USA)\"\n\treleaseyear \"1996\"\n\tgenre \"Adventure\"\n)\n";

    #[test]
    fn prefers_the_same_region() {
        let details = Metadata::parse(DAT).find("Tomb Clawer (USA) (Rev 6)");
        assert_eq!(details.year, "1996");
    }

    #[test]
    fn falls_back_to_the_same_title_elsewhere() {
        let details = Metadata::parse(DAT).find("Tomb Clawer (Japan)");
        assert_eq!(details.year, "1997");
    }

    #[test]
    fn unknown_games_have_no_details() {
        assert_eq!(Metadata::parse(DAT).find("Dogs (USA)"), Details::default());
    }
}
