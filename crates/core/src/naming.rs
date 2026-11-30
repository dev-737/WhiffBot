pub const MIN_NAME_LENGTH: usize = 3;
pub const MAX_NAME_LENGTH: usize = 32;

const RESERVED_WORDS: &[&str] = &[
    "admin",
    "administrator",
    "moderator",
    "mod",
    "mods",
    "staff",
    "owner",
    "discord",
    "official",
    "everyone",
    "here",
    "system",
    "support",
    "helper",
];

const ALLOWED_PUNCTUATION: &[char] = &[' ', '-', '_', '\'', '.', '&', '!', '?'];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    TooShort,
    TooLong,
    ForbiddenCharacters,
    Reserved,
    Blocked,
}

impl std::fmt::Display for NameProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let explanation = match self {
            NameProblem::TooShort => "is too short (at least 3 characters)",
            NameProblem::TooLong => "is too long (at most 32 characters)",
            NameProblem::ForbiddenCharacters => {
                "can only use letters, numbers, spaces and - _ ' . & ! ?"
            }
            NameProblem::Reserved => "looks like a staff or system name",
            NameProblem::Blocked => "contains a word this server doesn't allow",
        };
        formatter.write_str(explanation)
    }
}

pub fn tidy_clan_name(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn validate_clan_name(raw: &str, blocked_words: &[String]) -> Result<String, NameProblem> {
    let name = tidy_clan_name(raw);
    let length = name.chars().count();

    if length < MIN_NAME_LENGTH {
        return Err(NameProblem::TooShort);
    }
    if length > MAX_NAME_LENGTH {
        return Err(NameProblem::TooLong);
    }
    if !name
        .chars()
        .all(|character| character.is_alphanumeric() || ALLOWED_PUNCTUATION.contains(&character))
    {
        return Err(NameProblem::ForbiddenCharacters);
    }
    if !name.chars().any(char::is_alphanumeric) {
        return Err(NameProblem::ForbiddenCharacters);
    }

    let words = skeleton_words(&name);
    if words.iter().any(|word| RESERVED_WORDS.contains(&word.as_str())) {
        return Err(NameProblem::Reserved);
    }

    let squashed: String = words.concat();
    let contains_blocked_word = blocked_words
        .iter()
        .map(|word| skeleton_words(word).concat())
        .filter(|word| !word.is_empty())
        .any(|word| squashed.contains(&word));
    if contains_blocked_word {
        return Err(NameProblem::Blocked);
    }

    Ok(name)
}

fn skeleton_words(text: &str) -> Vec<String> {
    text.split(|character: char| character.is_whitespace() || "-_.&'!?".contains(character))
        .map(|word| word.chars().filter_map(undisguise).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect()
}

fn undisguise(character: char) -> Option<char> {
    let plain = match character.to_lowercase().next().unwrap_or(character) {
        '0' => 'o',
        '1' | '!' | '|' => 'i',
        '3' => 'e',
        '4' | '@' => 'a',
        '5' | '$' => 's',
        '7' => 't',
        '8' => 'b',
        other => other,
    };
    plain.is_alphanumeric().then_some(plain)
}
