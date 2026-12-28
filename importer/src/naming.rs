const REGIONS: [&str; 6] = ["USA", "Europe", "Japan", "World", "Australia", "UK"];

pub fn display_title(name: &str) -> String {
    let (title, tags) = split_tags(name);
    let title = move_article_to_front(title);
    tags.into_iter()
        .filter(|tag| !is_release_detail(tag))
        .fold(title, |title, tag| format!("{title} ({tag})"))
}

pub fn game_key(name: &str) -> String {
    let (title, tags) = split_tags(name);
    let kept = tags
        .into_iter()
        .filter(|tag| is_region(tag) || !is_release_detail(tag));
    std::iter::once(title)
        .chain(kept)
        .map(letters_and_digits)
        .collect::<Vec<_>>()
        .join("|")
}

pub fn title_key(name: &str) -> String {
    letters_and_digits(split_tags(name).0)
}

pub fn disc_number(name: &str) -> Option<u32> {
    split_tags(name).1.into_iter().find_map(|tag| {
        let number = tag.strip_prefix("Disc ")?.split(' ').next()?;
        number.parse().ok()
    })
}

fn split_tags(name: &str) -> (&str, Vec<&str>) {
    let (title, tags) = name.split_once(" (").unwrap_or((name, ""));
    let tags = tags
        .split(" (")
        .map(|tag| tag.trim_end_matches(')'))
        .filter(|tag| !tag.is_empty())
        .collect();
    (title, tags)
}

fn is_release_detail(tag: &str) -> bool {
    is_region(tag) || is_language_list(tag) || tag.starts_with("Rev ") || tag.starts_with("Disc ")
}

fn is_region(tag: &str) -> bool {
    tag.split(", ").all(|region| REGIONS.contains(&region))
}

fn is_language_list(tag: &str) -> bool {
    tag.split([',', '+']).all(|language| {
        language.len() == 2 && language.starts_with(|first: char| first.is_ascii_uppercase())
    })
}

fn move_article_to_front(title: &str) -> String {
    for article in ["The", "An", "A"] {
        let suffix = format!(", {article}");
        if let Some(start) = title.strip_suffix(&suffix) {
            return format!("{article} {start}");
        }
        if let Some((start, subtitle)) = title.split_once(&format!("{suffix} - ")) {
            return format!("{article} {start} - {subtitle}");
        }
    }
    title.to_string()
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

    #[test]
    fn titles_leave_out_release_details() {
        assert_eq!(display_title("Purrsona (USA) (Disc 1) (Rev 1)"), "Purrsona");
        assert_eq!(display_title("Pawrappa (USA) (En,Fr,De)"), "Pawrappa");
        assert_eq!(
            display_title("Gran Purrismo 2 (USA) (Arcade Mode)"),
            "Gran Purrismo 2 (Arcade Mode)"
        );
    }

    #[test]
    fn articles_move_to_the_front() {
        assert_eq!(display_title("Cat's Tail, A (USA)"), "A Cat's Tail");
        assert_eq!(
            display_title("Meow Files, The - Nine Lives (USA)"),
            "The Meow Files - Nine Lives"
        );
    }

    #[test]
    fn discs_and_revisions_share_a_game() {
        assert_eq!(
            game_key("Purrsona (USA) (Disc 1)"),
            game_key("Purrsona (USA) (Disc 2) (Rev 1)")
        );
        assert_ne!(game_key("Purrsona (USA)"), game_key("Purrsona 2 (USA)"));
    }

    #[test]
    fn disc_numbers_come_from_the_tags() {
        assert_eq!(disc_number("Purrsona (Europe) (Disc 2)"), Some(2));
        assert_eq!(disc_number("Purrsona (Europe) (Disc 3 of 4)"), Some(3));
        assert_eq!(disc_number("Purrsona 2 (Europe)"), None);
    }

    #[test]
    fn title_keys_ignore_punctuation_and_case() {
        assert_eq!(
            title_key("Cat-Man: Returns (USA)"),
            title_key("Cat Man - RETURNS")
        );
    }
}
