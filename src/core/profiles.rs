//! Per-character and per-class profiles: settings laid over the player's [`Config`], saved as TOML.
//!
//! A profile is a `[[profiles]]` table with a `name`. One named after a character applies to that
//! character; one named after a class applies to the other characters of that class. As with the
//! settings, reading never fails: whatever isn't understood is skipped.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::core::config::Config;
pub use crate::core::tab_list::CharacterClass as WynnClass;

/// The settings a profile changes. `None` keeps the player's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileOverrides {
    pub spell_macros_enabled: Option<bool>,
    pub hud_enabled: Option<bool>,
    pub hide_vanilla_hud: Option<bool>,
    pub hud_x: Option<f32>,
    pub hud_y: Option<f32>,
    /// Replaces the locked slots, so an empty list locks none.
    pub locked_slots: Option<Vec<u8>>,
    /// Saved search queries. [`Config`] has none, so see [`ProfileStore::search_presets`].
    pub search_presets: Option<Vec<String>>,
}

impl ProfileOverrides {
    fn apply(&self, config: &mut Config) {
        let finite = |value: Option<f32>| value.filter(|value| value.is_finite());
        if let Some(value) = self.spell_macros_enabled {
            config.spell_macros_enabled = value;
        }
        if let Some(value) = self.hud_enabled {
            config.hud_enabled = value;
        }
        if let Some(value) = self.hide_vanilla_hud {
            config.hide_vanilla_hud = value;
        }
        if let Some(value) = finite(self.hud_x) {
            config.hud_x = value;
        }
        if let Some(value) = finite(self.hud_y) {
            config.hud_y = value;
        }
        if let Some(slots) = &self.locked_slots {
            config.locked_slots.clone_from(slots);
        }
    }

    /// Reads one setting. A malformed value changes nothing.
    fn set(&mut self, key: &str, value: &str) {
        let flag = || value.parse::<bool>().ok();
        let position = || value.parse::<f32>().ok().filter(|v| v.is_finite());
        match key {
            "spell_macros_enabled" => {
                self.spell_macros_enabled = flag().or(self.spell_macros_enabled);
            }
            "hud_enabled" => self.hud_enabled = flag().or(self.hud_enabled),
            "hide_vanilla_hud" => self.hide_vanilla_hud = flag().or(self.hide_vanilla_hud),
            "hud_x" => self.hud_x = position().or(self.hud_x),
            "hud_y" => self.hud_y = position().or(self.hud_y),
            "locked_slots" => {
                if let Some(elements) = array_elements(value) {
                    let mut slots = Vec::new();
                    for slot in elements.iter().filter_map(|e| e.parse::<u8>().ok()) {
                        if !slots.contains(&slot) {
                            slots.push(slot);
                        }
                    }
                    self.locked_slots = Some(slots);
                }
            }
            "search_presets" => {
                if let Some(elements) = array_elements(value) {
                    self.search_presets =
                        Some(elements.iter().filter_map(|e| parse_string(e)).collect());
                }
            }
            _ => {}
        }
    }
}

/// The player's profiles, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileStore {
    profiles: BTreeMap<String, ProfileOverrides>,
}

impl ProfileStore {
    /// Adds a profile, replacing any of the same name.
    pub fn insert(&mut self, name: impl Into<String>, overrides: ProfileOverrides) {
        self.profiles.insert(name.into(), overrides);
    }

    pub fn remove(&mut self, name: &str) -> Option<ProfileOverrides> {
        self.profiles.remove(name)
    }

    pub fn get(&self, name: &str) -> Option<&ProfileOverrides> {
        self.profiles.get(name)
    }

    /// The profile to use: the one named after the character, else the one named after the class,
    /// in any letter case.
    pub fn auto_select(&self, character: Option<&str>, class: Option<WynnClass>) -> Option<&str> {
        let by_character = character.and_then(|name| self.profiles.get_key_value(name));
        by_character
            .map(|(name, _)| name)
            .or_else(|| {
                let class = class?.name();
                self.profiles
                    .keys()
                    .find(|name| name.eq_ignore_ascii_case(class))
            })
            .map(String::as_str)
    }

    /// `base` with the active profile's settings. No profile, or an unknown one, changes nothing.
    ///
    /// The result is for reading: saving it would make the profile's settings the player's own.
    pub fn resolve(&self, base: &Config, active_profile: Option<&str>) -> Config {
        let mut config = base.clone();
        if let Some(overrides) = active_profile.and_then(|name| self.get(name)) {
            overrides.apply(&mut config);
        }
        config
    }

    /// The active profile's saved searches.
    pub fn search_presets(&self, active_profile: Option<&str>) -> &[String] {
        active_profile
            .and_then(|name| self.get(name))
            .and_then(|overrides| overrides.search_presets.as_deref())
            .unwrap_or_default()
    }

    /// The profiles as a TOML document that [`from_toml`](Self::from_toml) reads back.
    /// A position that isn't a finite number is left out.
    pub fn to_toml(&self) -> String {
        let mut out = String::from("# Wynntils Horizon profiles\n");
        for (name, profile) in &self.profiles {
            let _ = write!(out, "\n[[profiles]]\nname = {}\n", quote(name));
            // Writing to a `String` can't fail.
            let mut line = |key: &str, value: Option<String>| {
                if let Some(value) = value {
                    let _ = writeln!(out, "{key} = {value}");
                }
            };
            let flag = |value: Option<bool>| value.map(|v| v.to_string());
            let position =
                |value: Option<f32>| value.filter(|v| v.is_finite()).map(|v| format!("{v:?}"));
            line("spell_macros_enabled", flag(profile.spell_macros_enabled));
            line("hud_enabled", flag(profile.hud_enabled));
            line("hide_vanilla_hud", flag(profile.hide_vanilla_hud));
            line("hud_x", position(profile.hud_x));
            line("hud_y", position(profile.hud_y));
            line(
                "locked_slots",
                profile.locked_slots.as_ref().map(|slots| {
                    let slots: Vec<String> = slots.iter().map(u8::to_string).collect();
                    format!("[{}]", slots.join(", "))
                }),
            );
            line(
                "search_presets",
                profile.search_presets.as_ref().map(|presets| {
                    let presets: Vec<String> = presets.iter().map(|p| quote(p)).collect();
                    format!("[{}]", presets.join(", "))
                }),
            );
        }
        out
    }

    /// Reads profiles from a TOML document. A profile without a valid name is dropped, and the
    /// last of two with the same name wins.
    pub fn from_toml(input: &str) -> Self {
        // `None` outside a `[[profiles]]` table.
        let mut draft: Option<(Option<String>, ProfileOverrides)> = None;
        let mut store = Self::default();

        let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);
        let mut lines = input
            .lines()
            .map(|line| strip_comment(line).trim())
            .peekable();
        while let Some(line) = lines.next() {
            if line.starts_with('[') {
                store.finish(draft.take());
                if line == "[[profiles]]" {
                    draft = Some(Default::default());
                }
                continue;
            }
            let (Some((name, profile)), Some((key, value))) = (&mut draft, line.split_once('='))
            else {
                continue;
            };
            let key = key.trim();
            let mut value = value.trim().to_owned();
            if value.starts_with('[') {
                // An array may span lines. One that is never closed ends where a setting starts.
                while !unquoted(&value).any(|(_, c)| c == ']') {
                    let Some(next) = lines.next_if(|line| {
                        *line != "[[profiles]]" && !unquoted(line).any(|(_, c)| c == '=')
                    }) else {
                        break;
                    };
                    value.push(' ');
                    value.push_str(next);
                }
            }
            if key == "name" {
                *name = parse_string(&value).or(name.take());
            } else {
                profile.set(key, &value);
            }
        }
        store.finish(draft);
        store
    }

    fn finish(&mut self, draft: Option<(Option<String>, ProfileOverrides)>) {
        if let Some((Some(name), profile)) = draft {
            self.insert(name, profile);
        }
    }
}

/// The characters outside quoted strings, with their byte offsets.
fn unquoted(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quote = None;
    let mut escaped = false;
    text.char_indices().filter(move |&(_, c)| {
        let Some(open) = quote else {
            if matches!(c, '"' | '\'') {
                quote = Some(c);
            }
            return quote.is_none();
        };
        if escaped {
            escaped = false;
        } else if c == '\\' && open == '"' {
            escaped = true;
        } else if c == open {
            quote = None;
        }
        false
    })
}

fn strip_comment(line: &str) -> &str {
    match unquoted(line).find(|&(_, c)| c == '#') {
        Some((start, _)) => &line[..start],
        None => line,
    }
}

/// The trimmed, non-empty elements of an array of plain values.
fn array_elements(value: &str) -> Option<Vec<&str>> {
    let body = value.strip_prefix('[')?;
    let mut elements = Vec::new();
    let mut start = 0;
    let mut end = body.len();
    for (at, c) in unquoted(body) {
        if c == ',' {
            elements.push(&body[start..at]);
            start = at + 1;
        } else if c == ']' {
            end = at;
            break;
        }
    }
    elements.push(&body[start..end]);
    Some(
        elements
            .into_iter()
            .map(str::trim)
            .filter(|element| !element.is_empty())
            .collect(),
    )
}

/// A `"basic"` string with escapes, or a `'literal'` one without.
fn parse_string(value: &str) -> Option<String> {
    if let Some(literal) = value.strip_prefix('\'') {
        let literal = literal.strip_suffix('\'')?;
        return (!literal.contains('\'')).then(|| literal.to_owned());
    }
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return chars.as_str().is_empty().then_some(out),
            '\\' => out.push(match chars.next()? {
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                c @ ('"' | '\\') => c,
                escape @ ('u' | 'U') => {
                    let mut code = 0;
                    for _ in 0..if escape == 'u' { 4 } else { 8 } {
                        code = code << 4 | chars.next()?.to_digit(16)?;
                    }
                    char::from_u32(code)?
                }
                _ => return None,
            }),
            c => out.push(c),
        }
    }
}

/// A basic string holding `text`.
fn quote(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            // Every control character is below U+00A0. Writing to a `String` can't fail.
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> ProfileOverrides {
        ProfileOverrides {
            spell_macros_enabled: Some(false),
            hud_enabled: Some(false),
            hide_vanilla_hud: Some(true),
            hud_x: Some(-12.75),
            hud_y: Some(0.1),
            locked_slots: Some(vec![44, 0, 255]),
            search_presets: Some(vec!["rarity:mythic sort:level".into(), String::new()]),
        }
    }

    fn store(names: &[&str]) -> ProfileStore {
        let mut store = ProfileStore::default();
        for name in names {
            store.insert(*name, full());
        }
        store
    }

    #[test]
    fn resolves_overrides_over_the_base() {
        let base = Config {
            show_pois: true,
            locked_slots: vec![3],
            ..Config::default()
        };
        assert_eq!(
            store(&["Archer"]).resolve(&base, Some("Archer")),
            Config {
                spell_macros_enabled: false,
                hud_enabled: false,
                hide_vanilla_hud: true,
                hud_x: -12.75,
                hud_y: 0.1,
                locked_slots: vec![44, 0, 255],
                ..base
            }
        );
    }

    #[test]
    fn keeps_the_base_without_an_override() {
        let base = Config {
            locked_slots: vec![3],
            ..Config::default()
        };
        let mut store = store(&["Mage"]);
        store.insert("empty", ProfileOverrides::default());
        for active in [None, Some("unknown"), Some("empty")] {
            assert_eq!(store.resolve(&base, active), base, "{active:?}");
            assert!(store.search_presets(active).is_empty(), "{active:?}");
        }
        assert_eq!(store.search_presets(Some("Mage")).len(), 2);
    }

    #[test]
    fn selects_the_character_before_the_class() {
        let store = store(&["Steve", "archer"]);
        let archer = Some(WynnClass::Archer);
        assert_eq!(store.auto_select(Some("Steve"), archer), Some("Steve"));
        assert_eq!(store.auto_select(Some("Alex"), archer), Some("archer"));
        assert_eq!(store.auto_select(None, archer), Some("archer"));
        assert_eq!(store.auto_select(None, Some(WynnClass::Mage)), None);
        assert_eq!(store.auto_select(None, None), None);
    }

    #[test]
    fn toml_round_trips() {
        let mut store = store(&[
            "Archer",
            "Assassin",
            "Mage",
            "Shaman",
            "Warrior",
            "quote \" \\ # = ] , [[profiles]]\n\t\u{7}é🗺",
        ]);
        store.insert("empty", ProfileOverrides::default());
        store.insert(
            "lists",
            ProfileOverrides {
                locked_slots: Some(Vec::new()),
                search_presets: Some(vec!["a, \"b\" ] # c = d".into()]),
                ..ProfileOverrides::default()
            },
        );
        let toml = store.to_toml();
        assert_eq!(ProfileStore::from_toml(&toml), store, "{toml}");
        let crlf = toml.replace('\n', "\r\n");
        assert_eq!(ProfileStore::from_toml(&crlf), store);
    }

    #[test]
    fn reads_hand_written_files() {
        let read = ProfileStore::from_toml(
            "\u{FEFF}hud_x = 1\n\
             [[profiles]] # first\n\
             search_presets = [\n  'a', # one\n  \"b\",\n]\n\
             locked_slots = [1, 1, 256, x, 2]\n\
             hud_x = 7\nhud_x = nan\nhud_enabled = yes\nunknown = 1\n\
             name = 'Mage'\n\
             [other]\nhud_y = 3\n\
             [[profiles]]\nhud_y = 3\n",
        );
        let mut expected = ProfileStore::default();
        expected.insert(
            "Mage",
            ProfileOverrides {
                hud_x: Some(7.0),
                locked_slots: Some(vec![1, 2]),
                search_presets: Some(vec!["a".into(), "b".into()]),
                ..ProfileOverrides::default()
            },
        );
        assert_eq!(read, expected);
    }

    #[test]
    fn non_finite_positions_are_ignored() {
        let mut store = ProfileStore::default();
        store.insert(
            "Mage",
            ProfileOverrides {
                hud_x: Some(f32::NAN),
                hud_y: Some(f32::INFINITY),
                ..ProfileOverrides::default()
            },
        );
        let base = Config::default();
        assert_eq!(store.resolve(&base, Some("Mage")), base);
        assert!(!store.to_toml().contains("hud_"));
    }

    #[test]
    fn truncated_files_never_panic() {
        let toml = store(&["É \"\\\n🗺"]).to_toml();
        for (end, _) in toml.char_indices() {
            ProfileStore::from_toml(&toml[..end]);
            ProfileStore::from_toml(&toml[end..]);
        }
    }
}
