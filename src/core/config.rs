//! The player's settings, saved as TOML.
//!
//! The parser reads the part of TOML these settings need, and never fails: whatever it doesn't
//! understand is skipped, and the setting keeps its default. Dotted keys, inline tables and
//! multi-line strings are among what it skips.

use std::fmt::Write as _;

use crate::core::waypoints::{Waypoint, WaypointKind};

/// Every saved setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub hud_enabled: bool,
    pub hide_vanilla_hud: bool,
    pub hud_x: f32,
    pub hud_y: f32,
    pub rarity_highlights: bool,
    pub tooltip_rolls: bool,
    pub spell_macros_enabled: bool,
    /// Client ticks between the clicks of a spell.
    pub spell_tick_interval: u8,
    pub show_waypoints_3d: bool,
    pub show_waypoints_minimap: bool,
    pub show_pois: bool,
    /// Inventory slots whose item can't be dropped or moved.
    pub locked_slots: Vec<u8>,
    pub waypoints: Vec<Waypoint>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hud_enabled: true,
            hide_vanilla_hud: false,
            hud_x: 4.0,
            hud_y: 4.0,
            rarity_highlights: true,
            tooltip_rolls: true,
            spell_macros_enabled: true,
            spell_tick_interval: 2,
            show_waypoints_3d: true,
            show_waypoints_minimap: true,
            show_pois: false,
            locked_slots: Vec::new(),
            waypoints: Vec::new(),
        }
    }
}

impl Config {
    /// Locks an unlocked slot or unlocks a locked one. Returns whether it is now locked.
    pub fn toggle_locked_slot(&mut self, slot: u8) -> bool {
        if self.is_slot_locked(slot) {
            self.locked_slots.retain(|&locked| locked != slot);
            false
        } else {
            self.locked_slots.push(slot);
            true
        }
    }

    pub fn is_slot_locked(&self, slot: u8) -> bool {
        self.locked_slots.contains(&slot)
    }

    /// The settings as a TOML document that [`from_toml`](Self::from_toml) reads back.
    pub fn to_toml(&self) -> String {
        let default = Self::default();
        let locked_slots: Vec<String> = self.locked_slots.iter().map(u8::to_string).collect();
        let mut out = format!(
            "# Wynntils Horizon settings\n\
             \n\
             [hud]\n\
             enabled = {}\n\
             hide_vanilla = {}\n\
             x = {:?}\n\
             y = {:?}\n\
             \n\
             [features]\n\
             rarity_highlights = {}\n\
             tooltip_rolls = {}\n\
             spell_macros_enabled = {}\n\
             spell_tick_interval = {}\n\
             show_waypoints_3d = {}\n\
             show_waypoints_minimap = {}\n\
             show_pois = {}\n\
             \n\
             [inventory]\n\
             locked_slots = [{}]\n",
            self.hud_enabled,
            self.hide_vanilla_hud,
            finite_or(self.hud_x, default.hud_x),
            finite_or(self.hud_y, default.hud_y),
            self.rarity_highlights,
            self.tooltip_rolls,
            self.spell_macros_enabled,
            self.spell_tick_interval,
            self.show_waypoints_3d,
            self.show_waypoints_minimap,
            self.show_pois,
            locked_slots.join(", "),
        );
        for wp in &self.waypoints {
            // Writing to a `String` can't fail.
            let _ = write!(
                out,
                "\n\
                 [[waypoints]]\n\
                 name = {}\n\
                 x = {}\n\
                 y = {}\n\
                 z = {}\n\
                 color = 0x{:08X}\n\
                 kind = \"{}\"\n\
                 enabled = {}\n",
                quote(&wp.name),
                wp.x,
                wp.y,
                wp.z,
                wp.color,
                wp.kind.id(),
                wp.enabled,
            );
        }
        out
    }

    /// Reads settings from a TOML document. Missing, unknown or malformed settings are left at
    /// their default, and a waypoint without a valid name and position is dropped.
    pub fn from_toml(input: &str) -> Self {
        let mut config = Self::default();
        let mut drafts: Vec<WaypointDraft> = Vec::new();
        let mut section = Section::Other;

        let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);
        let mut lines = input
            .lines()
            .map(|line| strip_comment(line).trim())
            .peekable();
        while let Some(line) = lines.next() {
            if let Some(header) = Section::from_header(line) {
                section = header;
                if section == Section::Waypoint {
                    drafts.push(WaypointDraft::default());
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().trim_matches(['"', '\'']);
            let mut value = value.trim().to_owned();
            if value.starts_with('[') {
                // An array may span lines. One that is never closed ends where a setting starts.
                while is_unclosed(&value) {
                    let Some(next) = lines.next_if(|line| !starts_setting(line)) else {
                        break;
                    };
                    value.push(' ');
                    value.push_str(next);
                }
            }
            match section {
                Section::Hud => config.set_hud(key, &value),
                Section::Features => config.set_feature(key, &value),
                Section::Inventory => {
                    if key == "locked_slots"
                        && let Some(slots) = parse_slots(&value)
                    {
                        config.locked_slots = slots;
                    }
                }
                Section::Waypoint => {
                    if let Some(draft) = drafts.last_mut() {
                        draft.set(key, &value);
                    }
                }
                Section::Other => {}
            }
        }

        config.waypoints = drafts
            .into_iter()
            .filter_map(WaypointDraft::finish)
            .collect();
        config
    }

    fn set_hud(&mut self, key: &str, value: &str) {
        match key {
            "enabled" => assign(&mut self.hud_enabled, parse_bool(value)),
            "hide_vanilla" => assign(&mut self.hide_vanilla_hud, parse_bool(value)),
            "x" => assign(&mut self.hud_x, parse_float(value)),
            "y" => assign(&mut self.hud_y, parse_float(value)),
            _ => {}
        }
    }

    fn set_feature(&mut self, key: &str, value: &str) {
        let flag = match key {
            "rarity_highlights" => &mut self.rarity_highlights,
            "tooltip_rolls" => &mut self.tooltip_rolls,
            "spell_macros_enabled" => &mut self.spell_macros_enabled,
            "show_waypoints_3d" => &mut self.show_waypoints_3d,
            "show_waypoints_minimap" => &mut self.show_waypoints_minimap,
            "show_pois" => &mut self.show_pois,
            "spell_tick_interval" => {
                assign(&mut self.spell_tick_interval, parse_int(value));
                return;
            }
            _ => return,
        };
        assign(flag, parse_bool(value));
    }
}

/// The table that the following settings belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Hud,
    Features,
    Inventory,
    Waypoint,
    /// The top level, or a table that is unknown or malformed.
    Other,
}

impl Section {
    /// The table a line opens, if it is a table header.
    fn from_header(line: &str) -> Option<Self> {
        let inner = line.strip_prefix('[')?;
        let array_table = inner
            .strip_prefix('[')
            .and_then(|inner| inner.strip_suffix("]]"));
        if let Some(name) = array_table {
            return Some(match name.trim() {
                "waypoints" => Self::Waypoint,
                _ => Self::Other,
            });
        }
        Some(match inner.strip_suffix(']').map(str::trim) {
            Some("hud") => Self::Hud,
            Some("features") => Self::Features,
            Some("inventory") => Self::Inventory,
            _ => Self::Other,
        })
    }
}

/// The settings read so far of one `[[waypoints]]` table.
#[derive(Default)]
struct WaypointDraft {
    name: Option<String>,
    x: Option<i32>,
    y: Option<i32>,
    z: Option<i32>,
    color: Option<u32>,
    kind: Option<WaypointKind>,
    enabled: Option<bool>,
}

impl WaypointDraft {
    fn set(&mut self, key: &str, value: &str) {
        match key {
            "name" => self.name = parse_string(value),
            "x" => self.x = parse_int(value),
            "y" => self.y = parse_int(value),
            "z" => self.z = parse_int(value),
            "color" => self.color = parse_int(value),
            "kind" => self.kind = parse_string(value).and_then(|id| WaypointKind::from_id(&id)),
            "enabled" => self.enabled = parse_bool(value),
            _ => {}
        }
    }

    fn finish(self) -> Option<Waypoint> {
        let kind = self.kind.unwrap_or_default();
        Some(Waypoint {
            name: self.name?,
            x: self.x?,
            y: self.y?,
            z: self.z?,
            color: self.color.unwrap_or(kind.default_color()),
            kind,
            enabled: self.enabled.unwrap_or(true),
        })
    }
}

fn assign<T>(setting: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *setting = value;
    }
}

fn finite_or(value: f32, default: f32) -> f32 {
    if value.is_finite() { value } else { default }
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

/// Whether an array still misses a closing bracket.
fn is_unclosed(array: &str) -> bool {
    let count = |bracket| unquoted(array).filter(|&(_, c)| c == bracket).count();
    count('[') > count(']')
}

/// Whether a line can't be inside an array of plain values.
fn starts_setting(line: &str) -> bool {
    unquoted(line).any(|(_, c)| c == '=')
        || Section::from_header(line).is_some_and(|section| section != Section::Other)
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// A decimal, `0x`, `0o` or `0b` integer that fits in `T`.
fn parse_int<T: TryFrom<i64>>(value: &str) -> Option<T> {
    let value = value.replace('_', "");
    let (negative, digits) = match value.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, value.strip_prefix('+').unwrap_or(&value)),
    };
    let (radix, digits) = match digits.get(..2) {
        Some("0x" | "0X") => (16, &digits[2..]),
        Some("0o") => (8, &digits[2..]),
        Some("0b") => (2, &digits[2..]),
        _ => (10, digits),
    };
    // `from_str_radix` would take a second sign.
    if digits.starts_with(['+', '-']) {
        return None;
    }
    let magnitude = i64::from_str_radix(digits, radix).ok()?;
    T::try_from(if negative { -magnitude } else { magnitude }).ok()
}

/// A finite float, or a decimal integer.
fn parse_float(value: &str) -> Option<f32> {
    let float: f32 = value.replace('_', "").parse().ok()?;
    float.is_finite().then_some(float)
}

/// The distinct valid slots of an array. A bad element doesn't unlock the others.
fn parse_slots(value: &str) -> Option<Vec<u8>> {
    let elements = value.strip_prefix('[')?;
    let elements = elements.split(']').next().unwrap_or(elements);
    let mut slots = Vec::new();
    for slot in elements
        .split(',')
        .filter_map(|element| parse_int(element.trim()))
    {
        if !slots.contains(&slot) {
            slots.push(slot);
        }
    }
    Some(slots)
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
                'b' => '\u{8}',
                't' => '\t',
                'n' => '\n',
                'f' => '\u{C}',
                'r' => '\r',
                'e' => '\u{1B}',
                'x' => parse_code_point(&mut chars, 2)?,
                'u' => parse_code_point(&mut chars, 4)?,
                'U' => parse_code_point(&mut chars, 8)?,
                c @ ('"' | '\\') => c,
                _ => return None,
            }),
            c => out.push(c),
        }
    }
}

/// The character with the code point in the next `digits` hexadecimal digits.
fn parse_code_point(chars: &mut std::str::Chars<'_>, digits: usize) -> Option<char> {
    let mut code = 0;
    for _ in 0..digits {
        code = code << 4 | chars.next()?.to_digit(16)?;
    }
    char::from_u32(code)
}

/// A basic string holding `text`.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                // Every control character is below U+00A0. Writing to a `String` can't fail.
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

    fn custom(name: &str) -> Waypoint {
        Waypoint::new(name, 1, 2, 3, WaypointKind::Custom)
    }

    /// The name of the only waypoint in a document that gives it as `value`.
    fn parsed_name(value: &str) -> Option<String> {
        let input = format!("[[waypoints]]\nname = {value}\nx = 1\ny = 2\nz = 3\n");
        Config::from_toml(&input).waypoints.pop().map(|wp| wp.name)
    }

    #[test]
    fn defaults() {
        let config = Config::default();
        assert!(config.hud_enabled);
        assert!(!config.hide_vanilla_hud);
        assert_eq!((config.hud_x, config.hud_y), (4.0, 4.0));
        assert!(config.rarity_highlights);
        assert!(config.tooltip_rolls);
        assert!(config.spell_macros_enabled);
        assert_eq!(config.spell_tick_interval, 2);
        assert!(config.show_waypoints_3d);
        assert!(config.show_waypoints_minimap);
        assert!(!config.show_pois);
        assert!(config.locked_slots.is_empty());
        assert!(config.waypoints.is_empty());
    }

    #[test]
    fn toggles_locked_slots() {
        let mut config = Config::default();
        assert!(!config.is_slot_locked(5));
        assert!(config.toggle_locked_slot(5));
        assert!(config.toggle_locked_slot(0));
        assert!(config.is_slot_locked(5));
        assert!(!config.toggle_locked_slot(5));
        assert!(!config.is_slot_locked(5));
        assert_eq!(config.locked_slots, [0]);
    }

    #[test]
    fn writes_the_documented_format() {
        let config = Config {
            locked_slots: vec![0, 8],
            waypoints: vec![custom("Bank \"A\"")],
            ..Config::default()
        };
        assert_eq!(
            config.to_toml(),
            r#"# Wynntils Horizon settings

[hud]
enabled = true
hide_vanilla = false
x = 4.0
y = 4.0

[features]
rarity_highlights = true
tooltip_rolls = true
spell_macros_enabled = true
spell_tick_interval = 2
show_waypoints_3d = true
show_waypoints_minimap = true
show_pois = false

[inventory]
locked_slots = [0, 8]

[[waypoints]]
name = "Bank \"A\""
x = 1
y = 2
z = 3
color = 0xFF55FFFF
kind = "custom"
enabled = true
"#
        );
    }

    #[test]
    fn default_round_trips() {
        let config = Config::default();
        assert_eq!(Config::from_toml(&config.to_toml()), config);
    }

    #[test]
    fn every_setting_round_trips() {
        let config = Config {
            hud_enabled: false,
            hide_vanilla_hud: true,
            hud_x: -12.75,
            hud_y: 0.1,
            rarity_highlights: false,
            tooltip_rolls: false,
            spell_macros_enabled: false,
            spell_tick_interval: 255,
            show_waypoints_3d: false,
            show_waypoints_minimap: false,
            show_pois: true,
            locked_slots: vec![44, 0, 255],
            waypoints: vec![
                custom("Bank"),
                Waypoint {
                    name: "Nether".to_owned(),
                    x: i32::MIN,
                    y: -64,
                    z: i32::MAX,
                    color: 0,
                    kind: WaypointKind::Poi,
                    enabled: false,
                },
                Waypoint::new("Q", 0, 0, 0, WaypointKind::Quest),
                Waypoint::new("D", 0, 0, 0, WaypointKind::Death),
            ],
        };
        assert_eq!(Config::from_toml(&config.to_toml()), config);
        let crlf = config.to_toml().replace('\n', "\r\n");
        assert_eq!(Config::from_toml(&crlf), config);
    }

    #[test]
    fn awkward_names_round_trip() {
        for name in [
            "",
            " padded ",
            "quote \" and 'single'",
            "back\\slash\\",
            "\\\"",
            "# not a comment",
            "a = b",
            "]] [hud]",
            "line\nbreak\r\n\ttab",
            "\0\u{7}\u{1B}\u{7F}\u{85}",
            "Élan 城 🗺 \u{E006}\u{2028}",
            "\\u0041",
        ] {
            let config = Config {
                waypoints: vec![custom(name), custom("after")],
                ..Config::default()
            };
            let toml = config.to_toml();
            assert_eq!(Config::from_toml(&toml), config, "{toml}");
        }
    }

    #[test]
    fn extreme_positions_round_trip() {
        for x in [0.0, -0.5, 1.0 / 3.0, f32::MIN, f32::MAX, f32::MIN_POSITIVE] {
            let config = Config {
                hud_x: x,
                ..Config::default()
            };
            assert_eq!(Config::from_toml(&config.to_toml()), config, "{x:?}");
        }
    }

    #[test]
    fn positions_that_are_not_numbers_are_saved_as_the_default() {
        let config = Config {
            hud_x: f32::NAN,
            hud_y: f32::INFINITY,
            ..Config::default()
        };
        assert_eq!(config.to_toml(), Config::default().to_toml());
    }

    #[test]
    fn empty_input_is_the_default() {
        for input in ["", "\n\n", "# only a comment", "\u{FEFF}"] {
            assert_eq!(Config::from_toml(input), Config::default(), "{input:?}");
        }
    }

    #[test]
    fn reads_comments_spacing_and_partial_files() {
        let config = Config::from_toml(
            "\u{FEFF}[ hud ] # where it is\n\
             \t enabled=false# off\n\
             \n\
             x   =   10 # an integer\n\
             [features]\n\
             \"show_pois\" = true\n",
        );
        assert_eq!(
            config,
            Config {
                hud_enabled: false,
                hud_x: 10.0,
                show_pois: true,
                ..Config::default()
            }
        );
    }

    #[test]
    fn unknown_keys_and_sections_are_ignored() {
        let config = Config::from_toml(
            r#"
            enabled = false
            [hud]
            scale = 2.0
            future = ["a = b", { x = 9 }]
            nested = [
                [1, 2],
                ["x"],
            ]
            y = 8.5
            [hud.colors]
            enabled = false
            [[hud]]
            enabled = false
            [waypoints]
            name = "Not in an array of tables"
            [future]
            enabled = false
            x = 99
            "#,
        );
        assert_eq!(
            config,
            Config {
                hud_y: 8.5,
                ..Config::default()
            }
        );
    }

    #[test]
    fn malformed_values_keep_the_default() {
        let config = Config::from_toml(
            r#"
            [hud]
            enabled = "false"
            hide_vanilla = yes
            x = nan
            y = 1e99
            [features]
            rarity_highlights = 0
            tooltip_rolls =
            spell_macros_enabled
            spell_tick_interval = 256
            show_waypoints_3d = False
            = false
            ===
            "unterminated = false
            [inventory]
            locked_slots = 5
            "#,
        );
        assert_eq!(config, Config::default());
    }

    #[test]
    fn a_malformed_header_does_not_leak_into_the_previous_section() {
        let config = Config::from_toml("[hud]\nx = 1.0\n[features\nx = 2.0\n[hud]\ny = 3.0");
        assert_eq!((config.hud_x, config.hud_y), (1.0, 3.0));
    }

    #[test]
    fn the_last_of_repeated_settings_wins() {
        let config = Config::from_toml("[hud]\nx = 1\nx = 2\n[hud]\nx = oops");
        assert_eq!(config.hud_x, 2.0);
    }

    #[test]
    fn reads_locked_slots() {
        for (value, slots) in [
            ("[]", &[][..]),
            ("[1,2 , 3,]", &[1, 2, 3]),
            ("[\n  1, # first\n  2,\n]", &[1, 2]),
            ("[3, 1, 3]", &[3, 1]),
            ("[1, -1, 256, x, \"4\", 5]", &[1, 5]),
            ("[1, 2", &[1, 2]),
        ] {
            let input = format!("[inventory]\nlocked_slots = {value}\n[hud]\nx = 7\n");
            let config = Config::from_toml(&input);
            assert_eq!(config.locked_slots, slots, "{value}");
            assert_eq!(config.hud_x, 7.0, "{value}");
        }
    }

    #[test]
    fn reads_waypoint_colors() {
        for (value, color) in [
            ("0xFF00AAbb", 0xFF00_AABB),
            ("0xFF_00_AA_BB", 0xFF00_AABB),
            ("4294967295", 0xFFFF_FFFF),
            ("0", 0),
            // Malformed, so the kind's default.
            ("0x1FFFFFFFF", WaypointKind::Quest.default_color()),
            ("-1", WaypointKind::Quest.default_color()),
            ("0x-1", WaypointKind::Quest.default_color()),
            ("0x", WaypointKind::Quest.default_color()),
            ("\"red\"", WaypointKind::Quest.default_color()),
        ] {
            let input = format!(
                "[[waypoints]]\nname = 'A'\nx = 1\ny = 2\nz = 3\nkind = \"Quest\"\ncolor = {value}"
            );
            let config = Config::from_toml(&input);
            assert_eq!(config.waypoints[0].color, color, "{value}");
        }
    }

    #[test]
    fn waypoint_options_have_defaults() {
        let config =
            Config::from_toml("[[waypoints]]\nname = \"A\"\nx = +1\ny = 2\nz = 3\nkind = \"new\"");
        assert_eq!(config.waypoints, [custom("A")]);
    }

    #[test]
    fn incomplete_waypoints_are_dropped() {
        let config = Config::from_toml(
            r#"
            [[waypoints]]
            [[waypoints]]
            name = "No height"
            x = 1
            z = 3
            [[waypoints]]
            name = "Bad position"
            x = 1.5
            y = 2
            z = 3
            [[waypoints]]
            x = 1
            y = 2
            z = 3
            [[waypoints]]
            name = "Too far"
            x = 2147483648
            y = 2
            z = 3
            [[waypoints]]
            name = "Kept"
            x = 1
            y = 2
            z = 3
            "#,
        );
        assert_eq!(config.waypoints, [custom("Kept")]);
    }

    #[test]
    fn reads_strings() {
        for (value, name) in [
            (r#""a \"b\" \\ c""#, "a \"b\" \\ c"),
            (r#""\t\n\r\b\f\e""#, "\t\n\r\u{8}\u{C}\u{1B}"),
            (r#""\x41\u00e9\U0001F5FA""#, "Aé🗺"),
            (r"'C:\raw \n'", r"C:\raw \n"),
            (r#"'say "hi"' # comment"#, r#"say "hi""#),
            (r#""a # b" # c"#, "a # b"),
        ] {
            assert_eq!(parsed_name(value).as_deref(), Some(name), "{value}");
        }
    }

    #[test]
    fn rejects_malformed_strings() {
        for value in [
            "bare",
            "",
            "\"",
            "'",
            r#""open"#,
            r#""open\""#,
            r#""a" b"#,
            r#""bad \q""#,
            r#""\u12""#,
            r#""\uD800""#,
            r#""\u+041""#,
            "'a'b'",
        ] {
            assert_eq!(parsed_name(value), None, "{value}");
        }
    }

    #[test]
    fn truncated_files_never_panic() {
        let toml = Config {
            locked_slots: vec![1, 2],
            waypoints: vec![custom("É \"\\\n🗺")],
            ..Config::default()
        }
        .to_toml();
        for (end, _) in toml.char_indices() {
            Config::from_toml(&toml[..end]);
            Config::from_toml(&toml[end..]);
        }
    }
}
