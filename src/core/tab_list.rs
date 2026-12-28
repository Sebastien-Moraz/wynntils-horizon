//! The tab list: the world the player is on, and their character when it is shown.

use super::text_strip::clean;

/// The server regions a world id starts with.
const REGIONS: [&str; 6] = ["WC", "NA", "EU", "AS", "SA", "OC"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterClass {
    Archer,
    Assassin,
    Mage,
    Shaman,
    Warrior,
}

impl CharacterClass {
    /// A class from its name, or its donator skin's.
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "Archer" | "Hunter" => Self::Archer,
            "Assassin" | "Ninja" => Self::Assassin,
            "Mage" | "Dark Wizard" => Self::Mage,
            "Shaman" | "Skyseer" => Self::Shaman,
            "Warrior" | "Knight" => Self::Warrior,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Archer => "Archer",
            Self::Assassin => "Assassin",
            Self::Mage => "Mage",
            Self::Shaman => "Shaman",
            Self::Warrior => "Warrior",
        }
    }
}

/// The player's character, as far as the list tells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Character {
    pub name: Option<String>,
    pub class: Option<CharacterClass>,
    pub level: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabList {
    /// `WC12`, `EU5`...
    pub world: Option<String>,
    pub character: Option<Character>,
}

/// Reads the tab list as the server sent it. Header and footer may hold several lines.
pub fn parse<S: AsRef<str>>(header: &str, entries: &[S], footer: &str) -> TabList {
    let around = || header.lines().chain(footer.lines());
    let entries = || entries.iter().map(AsRef::as_ref);
    TabList {
        // A player may be called `WC12`, so an entry must say `Global [WC12]`.
        world: entries()
            .chain(around())
            .find_map(|line| global_world(&clean(line)))
            .or_else(|| around().find_map(|line| find_world(&clean(line)))),
        character: character(around().chain(entries()).map(clean)),
    }
}

/// `Global [NA32]`, the heading of the list's player column.
fn global_world(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("Global [")?;
    let (world, _) = rest.split_once(']')?;
    (!world.is_empty()).then(|| world.to_owned())
}

/// The first word of a cleaned line that is a world id.
pub fn find_world(line: &str) -> Option<String> {
    line.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| is_world_id(word))
        .map(str::to_owned)
}

fn is_world_id(word: &str) -> bool {
    REGIONS.iter().any(|region| {
        word.strip_prefix(region).is_some_and(|number| {
            (1..=3).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
        })
    })
}

/// The character from `Class:`, `Level:` and `Character:` lines, or one like `Archer Lv. 105`.
/// Party and friend entries hold other words, so they are never taken for it.
fn character(lines: impl Iterator<Item = String>) -> Option<Character> {
    let mut found = Character::default();
    for line in lines {
        if let Some((label, value)) = line.split_once(':') {
            let value = value.trim();
            match label.trim() {
                "Class" => found.class = found.class.or(CharacterClass::from_name(value)),
                "Level" | "Combat Level" => found.level = found.level.or(value.parse().ok()),
                "Character" if !value.is_empty() => {
                    found.name.get_or_insert_with(|| value.to_owned());
                }
                _ => {}
            }
        } else if let Some((class, level)) = class_and_level(&line) {
            found.class.get_or_insert(class);
            found.level.get_or_insert(level);
        }
    }
    (found != Character::default()).then_some(found)
}

/// `Archer Lv. 105`, `Archer [Lv. 105]` or `[Lv. 105] Archer`, and nothing else on the line.
fn class_and_level(line: &str) -> Option<(CharacterClass, u32)> {
    let line = line.replace(['[', ']'], " ");
    let (before, after) = line.split_once("Lv.")?;
    let after = after.trim_start();
    let digits = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    let level = after[..digits].parse().ok()?;
    let class = match (before.trim(), after[digits..].trim()) {
        (class, "") | ("", class) => CharacterClass::from_name(class)?,
        _ => return None,
    };
    Some((class, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [&str; 0] = [];

    #[test]
    fn world_from_the_global_heading() {
        let list = parse("", &["§e  §lFriends", "§f  §lGlobal [NA32]", "WC12"], "");
        assert_eq!(list.world.as_deref(), Some("NA32"));
        assert_eq!(list.character, None);
    }

    #[test]
    fn a_player_name_is_not_a_world() {
        assert_eq!(parse("", &["WC12", "§7EU5"], "").world, None);
    }

    #[test]
    fn world_from_header_or_footer() {
        assert_eq!(
            parse("§6play.wynncraft.com\n§7World §fWC12", &NONE, "").world,
            Some("WC12".into())
        );
        assert_eq!(parse("", &NONE, "Server: EU5").world, Some("EU5".into()));
        assert_eq!(parse("WC WC1234 XWC1 NAB", &NONE, "").world, None);
    }

    #[test]
    fn labelled_character() {
        let list = parse(
            "Class: Dark Wizard\nCombat Level: 105",
            &["Character: Bob"],
            "",
        );
        assert_eq!(
            list.character,
            Some(Character {
                name: Some("Bob".into()),
                class: Some(CharacterClass::Mage),
                level: Some(105),
            })
        );
    }

    #[test]
    fn class_and_level_on_one_line() {
        for line in ["§aArcher Lv. 7", "Hunter [Lv. 7]", "[Lv. 7] Archer"] {
            let character = parse("", &[line], "").character.unwrap();
            assert_eq!(character.class, Some(CharacterClass::Archer), "{line}");
            assert_eq!(character.level, Some(7), "{line}");
        }
    }

    #[test]
    fn other_players_are_not_the_character() {
        for line in [
            "Steve Archer Lv. 7",
            "Party: [Lv. 12]",
            "Archer Lv. x",
            "Lv.",
        ] {
            assert_eq!(parse("", &[line], "").character, None, "{line}");
        }
    }
}
