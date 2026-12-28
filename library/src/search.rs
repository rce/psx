use crate::catalog::Game;

const LONGEST_QUERY: usize = 24;

pub enum SearchEdit {
    Type(String),
    Erase,
    Accept,
}

pub struct Search {
    pub query: String,
    pub started_from: usize,
    pub matches: Vec<usize>,
}

impl Search {
    pub fn start(selected: usize) -> Self {
        Self {
            query: String::new(),
            started_from: selected,
            matches: Vec::new(),
        }
    }

    pub fn type_text(&mut self, text: &str, games: &[Game]) -> Option<usize> {
        let typed = text.chars().filter(|character| !character.is_control());
        let room = LONGEST_QUERY.saturating_sub(self.query.chars().count());
        self.query.extend(typed.take(room));
        self.find(games)
    }

    pub fn erase(&mut self, games: &[Game]) -> Option<usize> {
        self.query.pop();
        self.find(games)
    }

    pub fn step(&self, selected: usize, steps: i32) -> Option<usize> {
        let count = self.matches.len() as i32;
        if count == 0 {
            return None;
        }
        let before = self.matches.partition_point(|game| *game < selected) as i32;
        let on_match = self.position_of(selected).is_some();
        let from = if steps > 0 && !on_match {
            before - 1
        } else {
            before
        };
        Some(self.matches[(from + steps).rem_euclid(count) as usize])
    }

    pub fn position_of(&self, game: usize) -> Option<usize> {
        self.matches.binary_search(&game).ok()
    }

    fn find(&mut self, games: &[Game]) -> Option<usize> {
        let query = letters_and_digits(&self.query);
        if query.is_empty() {
            self.matches.clear();
            return None;
        }
        let ranked: Vec<(MatchRank, usize)> = games
            .iter()
            .enumerate()
            .filter_map(|(index, game)| Some((rank(&game.title, &query)?, index)))
            .collect();
        self.matches = ranked.iter().map(|(_, game)| *game).collect();
        ranked.into_iter().min().map(|(_, game)| game)
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum MatchRank {
    TitleStart,
    WordStart,
    Anywhere,
}

fn rank(title: &str, query: &str) -> Option<MatchRank> {
    let squeezed = letters_and_digits(title);
    if squeezed.starts_with(query) {
        Some(MatchRank::TitleStart)
    } else if !squeezed.contains(query) {
        None
    } else if word_starts(title).any(|rest| letters_and_digits(rest).starts_with(query)) {
        Some(MatchRank::WordStart)
    } else {
        Some(MatchRank::Anywhere)
    }
}

fn word_starts(title: &str) -> impl Iterator<Item = &str> {
    title
        .match_indices(|character: char| !character.is_alphanumeric())
        .map(|(index, separator)| &title[index + separator.len()..])
}

fn letters_and_digits(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::placeholder_games;

    fn games(titles: &[&str]) -> Vec<Game> {
        titles
            .iter()
            .map(|title| Game {
                title: title.to_string(),
                ..placeholder_games().remove(0)
            })
            .collect()
    }

    fn best_match(titles: &[&str], query: &str) -> Option<usize> {
        Search::start(0).type_text(query, &games(titles))
    }

    #[test]
    fn prefers_title_starts_then_word_starts() {
        let titles = ["Concatenate", "Top Cat", "Cat Bandicoot"];
        assert_eq!(best_match(&titles, "cat"), Some(2));
        assert_eq!(best_match(&titles[..2], "cat"), Some(1));
        assert_eq!(best_match(&titles[..1], "cat"), Some(0));
        assert_eq!(best_match(&titles, "dog"), None);
    }

    #[test]
    fn ignores_case_spaces_and_punctuation() {
        assert_eq!(best_match(&["Mew", "S.C.A.R.S."], "scars"), Some(1));
        assert_eq!(
            best_match(&["Mew", "Cat-Man: Returns"], "CAT MAN RET"),
            Some(1)
        );
    }

    #[test]
    fn steps_through_matches_and_wraps_around() {
        let games = games(&["Cat 1", "Dog", "Cat 2", "Fish", "Cat 3"]);
        let mut search = Search::start(0);
        search.type_text("cat", &games);
        assert_eq!(search.step(0, 1), Some(2));
        assert_eq!(search.step(4, 1), Some(0));
        assert_eq!(search.step(0, -1), Some(4));
        assert_eq!(search.step(3, 1), Some(4));
        assert_eq!(search.step(3, -1), Some(2));
    }

    #[test]
    fn erasing_widens_the_search() {
        let games = games(&["Cat", "Catnip"]);
        let mut search = Search::start(0);
        assert_eq!(search.type_text("catn", &games), Some(1));
        assert_eq!(search.erase(&games), Some(0));
        assert_eq!(search.matches, [0, 1]);
    }

    #[test]
    fn nothing_matches_an_empty_query() {
        let mut search = Search::start(0);
        assert_eq!(search.type_text(" ", &games(&["Cat"])), None);
        assert_eq!(search.step(0, 1), None);
    }
}
