//! Item Guess, the items an unidentified box can hold, and the session's profession XP.

// Until the tooltips, commands and HUD are wired to it.
#![allow(dead_code)]

use crate::core::items::Rarity;
use crate::core::json::{self, JsonValue};
use crate::core::text_strip::clean;
use crate::features::config_store::data_dir;

/// The file [`crate::features::api_sync`] caches the item database in.
const CACHE_FILE: &str = "items_cache.json";

/// How many possible items a tooltip names.
const SHOWN_NAMES: usize = 6;

/// The slot of a piece of gear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearType {
    Spear,
    Wand,
    Dagger,
    Bow,
    Relik,
    Helmet,
    Chestplate,
    Leggings,
    Boots,
    Ring,
    Bracelet,
    Necklace,
}

impl GearType {
    const ALL: [Self; 12] = [
        Self::Spear,
        Self::Wand,
        Self::Dagger,
        Self::Bow,
        Self::Relik,
        Self::Helmet,
        Self::Chestplate,
        Self::Leggings,
        Self::Boots,
        Self::Ring,
        Self::Bracelet,
        Self::Necklace,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spear => "Spear",
            Self::Wand => "Wand",
            Self::Dagger => "Dagger",
            Self::Bow => "Bow",
            Self::Relik => "Relik",
            Self::Helmet => "Helmet",
            Self::Chestplate => "Chestplate",
            Self::Leggings => "Leggings",
            Self::Boots => "Boots",
            Self::Ring => "Ring",
            Self::Bracelet => "Bracelet",
            Self::Necklace => "Necklace",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|gear| gear.name().eq_ignore_ascii_case(name))
    }
}

/// An item a box can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuessEntry {
    pub name: String,
    pub rarity: Rarity,
    pub gear_type: GearType,
    pub combat_level: u16,
}

impl GuessEntry {
    /// `None` for anything but gear that drops unidentified.
    fn from_json(name: &str, item: &JsonValue) -> Option<Self> {
        let text = |key| item.get(key).and_then(JsonValue::as_str);
        if !matches!(text("type"), Some("weapon" | "armour" | "accessory"))
            || text("dropRestriction") == Some("never")
            || item.get("identified") == Some(&JsonValue::Bool(true))
        {
            return None;
        }
        let rarity = text("rarity").or_else(|| text("tier"))?;
        let rarity = if rarity.eq_ignore_ascii_case("common") {
            Rarity::Normal
        } else {
            Rarity::from_str_insensitive(rarity)?
        };
        let level = item.get("requirements")?.get("level")?.as_i64()?;
        Some(Self {
            name: clean(name),
            rarity,
            gear_type: GearType::from_name(text("subType")?)?,
            combat_level: u16::try_from(level).ok()?,
        })
    }
}

/// What a box's name and lore say about its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnidentifiedBox {
    pub gear_type: GearType,
    pub rarity: Rarity,
    pub min_level: u16,
    pub max_level: u16,
}

/// Reads an `Unidentified <GearType>` box. `None` for any other item, including an unidentified
/// item that already has its name, and for a box without a rarity or a level range.
///
/// The rarity the lore states wins over the colour of the name.
pub fn parse_unidentified_box(item_name: &str, lore_lines: &[String]) -> Option<UnidentifiedBox> {
    let name = clean(item_name);
    // Icons drawn with ordinary symbols, as in "⬡ Unidentified Bow".
    let name = name.trim_start_matches(|c: char| !c.is_alphanumeric());
    let gear_type = GearType::from_name(name.strip_prefix("Unidentified ")?)?;
    let lore: Vec<String> = lore_lines.iter().map(|line| clean(line)).collect();
    let rarity = lore
        .iter()
        .find_map(|line| lore_rarity(line))
        .or_else(|| name_rarity(item_name))?;
    let (min_level, max_level) = lore.iter().find_map(|line| level_range(line))?;
    Some(UnidentifiedBox {
        gear_type,
        rarity,
        min_level,
        max_level,
    })
}

/// Reads `- Tier: Mythic` or `Mythic Item`.
fn lore_rarity(line: &str) -> Option<Rarity> {
    let line = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    let word = line
        .strip_prefix("Tier:")
        .or_else(|| line.strip_prefix("Rarity:"))
        .or_else(|| line.strip_suffix(" Item"))?
        .trim();
    if word.eq_ignore_ascii_case("common") {
        return Some(Rarity::Normal);
    }
    Rarity::from_str_insensitive(word)
}

/// The rarity of the colour in force where `Unidentified` is written.
fn name_rarity(raw: &str) -> Option<Rarity> {
    let (before, _) = raw.split_once("Unidentified")?;
    let mut rarity = None;
    let mut chars = before.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '§' {
            continue;
        }
        let code = chars.next()?.to_ascii_lowercase();
        rarity = match code {
            '#' => {
                let mut hex = String::new();
                while hex.len() < 8 {
                    let Some(digit) = chars.next_if(char::is_ascii_hexdigit) else {
                        break;
                    };
                    hex.push(digit.to_ascii_lowercase());
                }
                match hex.get(..6) {
                    Some("ffffff") => Some(Rarity::Normal),
                    Some("ffff55") => Some(Rarity::Unique),
                    Some("ff55ff") => Some(Rarity::Rare),
                    Some("55ffff") => Some(Rarity::Legendary),
                    Some("ff5555") => Some(Rarity::Fabled),
                    Some("aa00aa") => Some(Rarity::Mythic),
                    Some("55ff55") => Some(Rarity::Set),
                    _ => None,
                }
            }
            'f' => Some(Rarity::Normal),
            'e' => Some(Rarity::Unique),
            'd' => Some(Rarity::Rare),
            'b' => Some(Rarity::Legendary),
            'c' => Some(Rarity::Fabled),
            '5' => Some(Rarity::Mythic),
            'a' => Some(Rarity::Set),
            // Bold and the like keep the colour.
            'k'..='o' => rarity,
            _ => None,
        };
    }
    rarity
}

/// Reads `Lv. Range: 88-92`, `Lv. 88-92` or `88-92 Level Range`.
fn level_range(line: &str) -> Option<(u16, u16)> {
    let line = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    let range = line
        .strip_prefix("Lv. Range:")
        .or_else(|| line.strip_prefix("Lv."))
        .or_else(|| line.strip_suffix("Level Range"))?;
    let (min, max) = range.split_once(['-', '–'])?;
    let min: u16 = min.trim().parse().ok()?;
    let max: u16 = max.trim().parse().ok()?;
    (min <= max).then_some((min, max))
}

/// The gear of the item database that boxes are matched against.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemGuessIndex {
    /// Sorted by level, then name.
    entries: Vec<GuessEntry>,
}

impl ItemGuessIndex {
    /// Reads an answer of `/v3/item/database`: an object of items by name, or an array of items,
    /// either of which may be a page's `results`.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let document = json::parse(json)?;
        let root = document.get("results").unwrap_or(&document);
        let mut entries: Vec<GuessEntry> = match root {
            JsonValue::Object(members) => members
                .iter()
                .filter_map(|(name, item)| GuessEntry::from_json(name, item))
                .collect(),
            JsonValue::Array(items) => items
                .iter()
                .filter_map(|item| {
                    let name = item.get("displayName").or_else(|| item.get("name"))?;
                    GuessEntry::from_json(name.as_str()?, item)
                })
                .collect(),
            _ => Vec::new(),
        };
        if entries.is_empty() {
            return Err("no gear in the item database".to_owned());
        }
        entries.sort_by(|a, b| {
            (a.combat_level, a.name.as_str()).cmp(&(b.combat_level, b.name.as_str()))
        });
        Ok(Self { entries })
    }

    /// [`from_json`](Self::from_json) from the database cached on disk.
    pub fn load_cached() -> Result<Self, String> {
        let json = std::fs::read_to_string(data_dir().join(CACHE_FILE))
            .map_err(|err| format!("Item database not downloaded yet: {err}"))?;
        Self::from_json(&json)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The items the box can hold, by level then name.
    pub fn guess(&self, box_info: &UnidentifiedBox) -> Vec<&GuessEntry> {
        let levels = box_info.min_level..=box_info.max_level;
        self.entries
            .iter()
            .filter(|entry| {
                entry.gear_type == box_info.gear_type
                    && entry.rarity == box_info.rarity
                    && levels.contains(&entry.combat_level)
            })
            .collect()
    }

    /// The line to add to a box's tooltip. None for other items, or while the index is empty.
    pub fn tooltip_lines(&self, item_name: &str, lore_lines: &[String]) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let Some(box_info) = parse_unidentified_box(item_name, lore_lines) else {
            return Vec::new();
        };
        let matches = self.guess(&box_info);
        if matches.is_empty() {
            return vec!["Possible (0): no known item".to_owned()];
        }
        let names: Vec<&str> = matches
            .iter()
            .take(SHOWN_NAMES)
            .map(|entry| entry.name.as_str())
            .collect();
        let mut line = format!("Possible ({}): {}", matches.len(), names.join(", "));
        let hidden = matches.len() - names.len();
        if hidden > 0 {
            line.push_str(&format!(", +{hidden} more"));
        }
        vec![line]
    }
}

/// A gathering or crafting profession.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profession {
    Farming,
    Fishing,
    Mining,
    Woodcutting,
    Alchemism,
    Armouring,
    Cooking,
    Jeweling,
    Scribing,
    Tailoring,
    Weaponsmithing,
    Woodworking,
}

impl Profession {
    /// In declaration order, which [`ProfessionTracker`] indexes by.
    pub const ALL: [Self; 12] = [
        Self::Farming,
        Self::Fishing,
        Self::Mining,
        Self::Woodcutting,
        Self::Alchemism,
        Self::Armouring,
        Self::Cooking,
        Self::Jeweling,
        Self::Scribing,
        Self::Tailoring,
        Self::Weaponsmithing,
        Self::Woodworking,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Farming => "Farming",
            Self::Fishing => "Fishing",
            Self::Mining => "Mining",
            Self::Woodcutting => "Woodcutting",
            Self::Alchemism => "Alchemism",
            Self::Armouring => "Armouring",
            Self::Cooking => "Cooking",
            Self::Jeweling => "Jeweling",
            Self::Scribing => "Scribing",
            Self::Tailoring => "Tailoring",
            Self::Weaponsmithing => "Weaponsmithing",
            Self::Woodworking => "Woodworking",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|profession| profession.name().eq_ignore_ascii_case(name))
    }
}

/// Reads an XP gain, such as `[+28 Ⓔ Scribing XP] [56%]` or `+450 Mining XP (Lv. 72)`, or a
/// level-up, which gains no XP: the profession, the XP gained and the level, if told.
///
/// The whole line has to be the notice, so that players can't fake one in chat.
pub fn parse_profession_xp_chat(plain: &str) -> Option<(Profession, u64, Option<u16>)> {
    let line = clean(plain);
    if let Some(rest) = line.strip_prefix("You are now level ") {
        let (level, name) = rest.split_once(" in ")?;
        // The name may follow the profession's icon.
        let profession = Profession::from_name(after_icon(name)?)?;
        return Some((profession, 0, Some(level.parse().ok()?)));
    }

    let mut notice = line.as_str();
    // A bonus multiplier, as in "x2.0 [+28 Ⓔ Scribing XP]".
    if let Some((first, rest)) = notice.split_once(' ')
        && first
            .strip_prefix('x')
            .is_some_and(|factor| factor.parse::<f32>().is_ok())
    {
        notice = rest;
    }
    let bracketed = notice.starts_with('[');
    let notice = notice.strip_prefix('[').unwrap_or(notice);
    let (amount, rest) = notice.strip_prefix('+')?.split_once(' ')?;
    let (name, mut tail) = rest.split_once(" XP")?;
    let profession = Profession::from_name(after_icon(name)?)?;
    if bracketed {
        tail = tail.strip_prefix(']')?;
    }
    let tail = tail.trim_start();
    if !(tail.is_empty() || tail.starts_with(['[', '('])) {
        return None;
    }
    let level = tail
        .strip_prefix("(Lv. ")
        .and_then(|tail| tail.split_once(')'))
        .and_then(|(level, _)| level.parse().ok());
    Some((profession, parse_amount(amount)?, level))
}

/// `text` without the one-symbol icon it may start with.
fn after_icon(text: &str) -> Option<&str> {
    match text.split_once(' ') {
        None => Some(text),
        Some((icon, name)) => {
            let mut chars = icon.chars();
            let symbol = chars.next().is_some_and(|c| !c.is_ascii());
            (symbol && chars.next().is_none()).then_some(name)
        }
    }
}

/// Reads `123`, `1,234` or `12.5`, without the fraction.
fn parse_amount(text: &str) -> Option<u64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if !fraction.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    whole.replace(',', "").parse().ok()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Progress {
    xp: u64,
    level: Option<u16>,
    /// Whether anything was heard of the profession this session.
    seen: bool,
}

/// The profession XP gained this session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfessionTracker {
    progress: [Progress; 12],
    last_active: Option<Profession>,
}

impl ProfessionTracker {
    /// Records the notice in a chat line, and tells whether there was one.
    pub fn on_chat(&mut self, plain: &str) -> bool {
        let Some((profession, xp, level)) = parse_profession_xp_chat(plain) else {
            return false;
        };
        self.record(profession, xp, level);
        true
    }

    /// Adds `xp` to a profession. A level of `None` keeps the one known.
    pub fn record(&mut self, profession: Profession, xp: u64, level: Option<u16>) {
        let progress = &mut self.progress[profession as usize];
        progress.xp = progress.xp.saturating_add(xp);
        progress.level = level.or(progress.level);
        progress.seen = true;
        self.last_active = Some(profession);
    }

    pub fn xp(&self, profession: Profession) -> u64 {
        self.progress[profession as usize].xp
    }

    pub fn level(&self, profession: Profession) -> Option<u16> {
        self.progress[profession as usize].level
    }

    /// The session's average, 0 before a second has passed.
    pub fn xp_per_hour(&self, profession: Profession, elapsed_secs: u64) -> u64 {
        let rate = (u128::from(self.xp(profession)) * 3600)
            .checked_div(u128::from(elapsed_secs))
            .unwrap_or(0);
        u64::try_from(rate).unwrap_or(u64::MAX)
    }

    /// One line per profession heard of, for `/wynn prof`.
    pub fn format_summary(&self, elapsed_secs: u64) -> Vec<String> {
        let lines: Vec<String> = Profession::ALL
            .into_iter()
            .filter(|&profession| self.progress[profession as usize].seen)
            .map(|profession| self.line(profession, elapsed_secs))
            .collect();
        if lines.is_empty() {
            return vec!["No profession XP gained this session.".to_owned()];
        }
        lines
    }

    /// The line of the profession last heard of.
    pub fn hud_summary(&self, elapsed_secs: u64) -> Option<String> {
        self.last_active
            .map(|profession| self.line(profession, elapsed_secs))
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn line(&self, profession: Profession, elapsed_secs: u64) -> String {
        let level = self
            .level(profession)
            .map(|level| format!(" Lv. {level}"))
            .unwrap_or_default();
        format!(
            "{}{level}: +{} XP ({} XP/h)",
            profession.name(),
            self.xp(profession),
            self.xp_per_hour(profession, elapsed_secs)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of the API's entries, with other items a box can't hold.
    const ITEMS: &str = r#"{
        "Spring": {"type": "weapon", "subType": "bow", "tier": "mythic", "requirements": {"level": 92}},
        "Stratiformis": {"type": "weapon", "subType": "bow", "tier": "mythic", "requirements": {"level": 88}},
        "Grandmother": {"type": "weapon", "subType": "bow", "tier": "mythic", "requirements": {"level": 92}},
        "Too High": {"type": "weapon", "subType": "bow", "tier": "mythic", "requirements": {"level": 93}},
        "Too Low": {"type": "weapon", "subType": "bow", "tier": "mythic", "requirements": {"level": 87}},
        "Other Rarity": {"type": "weapon", "subType": "bow", "tier": "rare", "requirements": {"level": 90}},
        "Other Type": {"type": "weapon", "subType": "wand", "tier": "mythic", "requirements": {"level": 90}},
        "Never Dropped": {"type": "weapon", "subType": "bow", "tier": "mythic", "dropRestriction": "never", "requirements": {"level": 90}},
        "Pre Identified": {"type": "weapon", "subType": "bow", "tier": "mythic", "identified": true, "requirements": {"level": 90}},
        "Plain Ring": {"type": "accessory", "subType": "ring", "tier": "common", "requirements": {"level": 10}},
        "Some Tome": {"type": "tome", "tier": "mythic", "requirements": {"level": 90}}
    }"#;

    fn lore(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|&line| line.to_owned()).collect()
    }

    fn parsed(name: &str, lines: &[&str]) -> Option<UnidentifiedBox> {
        parse_unidentified_box(name, &lore(lines))
    }

    fn mythic_bow() -> UnidentifiedBox {
        UnidentifiedBox {
            gear_type: GearType::Bow,
            rarity: Rarity::Mythic,
            min_level: 88,
            max_level: 92,
        }
    }

    #[test]
    fn parses_the_box_layouts() {
        for line in ["§7- Lv. Range: §f88-92", "Lv. 88-92"] {
            assert_eq!(parsed("§5Unidentified Bow", &[line]), Some(mythic_bow()));
        }
        // The glyph layout, whose first colour is the icon's.
        let name = "\u{CF000}§f\u{E008}\u{D0002}§5Unidentified Bow\u{CF000}";
        let line = "§#a0a0a0ff88-92 §fLevel Range";
        assert_eq!(parsed(name, &[line]), Some(mythic_bow()));
        let hex = "§#aa00aaff§lUnidentified Bow";
        assert_eq!(parsed(hex, &[line]), Some(mythic_bow()));
        // The lore alone, or against the name's colour.
        let lines = ["- Lv. Range: 88-92", "- Tier: §5Mythic"];
        for name in ["Unidentified Bow", "§fUnidentified Bow"] {
            assert_eq!(parsed(name, &lines), Some(mythic_bow()));
        }
    }

    #[test]
    fn parses_every_gear_type() {
        for gear in GearType::ALL {
            let name = format!("§eUnidentified {}", gear.name());
            let found = parsed(&name, &["Lv. 1-5"]).unwrap();
            assert_eq!((found.gear_type, found.rarity), (gear, Rarity::Unique));
        }
    }

    #[test]
    fn other_items_are_not_boxes() {
        let range = ["Lv. Range: 88-92"];
        assert_eq!(parsed("§5Unidentified Warp", &range), None);
        assert_eq!(parsed("§5Bow", &range), None);
        assert_eq!(parsed("Unidentified Bow", &range), None);
        assert_eq!(parsed("§5Unidentified Bow", &[]), None);
        assert_eq!(parsed("§5Unidentified Bow", &["Lv. Range: 92-88"]), None);
        assert_eq!(parsed("§5Unidentified Bow", &["Combat Lv. Min: 80"]), None);
    }

    #[test]
    fn guesses_by_type_rarity_and_level() {
        let index = ItemGuessIndex::from_json(ITEMS).unwrap();
        let names: Vec<&str> = index
            .guess(&mythic_bow())
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, ["Stratiformis", "Grandmother", "Spring"]);

        let ring = parsed("§fUnidentified Ring", &["Lv. 8-12"]).unwrap();
        assert_eq!(index.guess(&ring)[0].name, "Plain Ring");
    }

    #[test]
    fn reads_the_array_form() {
        let json = r#"{"results": [{"displayName": "Warp", "type": "weapon", "subType": "wand",
            "rarity": "mythic", "requirements": {"level": 99}}]}"#;
        assert_eq!(ItemGuessIndex::from_json(json).unwrap().len(), 1);
        for json in ["", "[]", "{}", r#"{"error": "Too many requests"}"#] {
            assert!(ItemGuessIndex::from_json(json).is_err(), "{json}");
        }
    }

    #[test]
    fn formats_tooltip_lines() {
        let index = ItemGuessIndex::from_json(ITEMS).unwrap();
        let range = lore(&["Lv. Range: 88-92"]);
        assert_eq!(
            index.tooltip_lines("§5Unidentified Bow", &range),
            ["Possible (3): Stratiformis, Grandmother, Spring"]
        );
        assert_eq!(
            index.tooltip_lines("§5Unidentified Boots", &range),
            ["Possible (0): no known item"]
        );
        assert!(index.tooltip_lines("§5Warp", &range).is_empty());
        let empty = ItemGuessIndex::default();
        assert!(empty.tooltip_lines("§5Unidentified Bow", &range).is_empty());
    }

    #[test]
    fn long_guesses_are_capped() {
        let items: Vec<String> = (1..=8)
            .map(|i| {
                format!(
                    r#""Ring {i}": {{"type": "accessory", "subType": "ring", "tier": "rare",
                        "requirements": {{"level": {i}}}}}"#
                )
            })
            .collect();
        let index = ItemGuessIndex::from_json(&format!("{{{}}}", items.join(","))).unwrap();
        let lines = |range| index.tooltip_lines("§dUnidentified Ring", &lore(&[range]));
        assert_eq!(
            lines("Lv. 1-8"),
            ["Possible (8): Ring 1, Ring 2, Ring 3, Ring 4, Ring 5, Ring 6, +2 more"]
        );
        assert_eq!(
            lines("Lv. 1-6"),
            ["Possible (6): Ring 1, Ring 2, Ring 3, Ring 4, Ring 5, Ring 6"]
        );
    }

    #[test]
    fn parses_xp_gains() {
        let parse = parse_profession_xp_chat;
        assert_eq!(
            parse("[+123 Farming XP]"),
            Some((Profession::Farming, 123, None))
        );
        assert_eq!(
            parse("+450 Mining XP (Lv. 72)"),
            Some((Profession::Mining, 450, Some(72)))
        );
        assert_eq!(
            parse("§dx2.0 §7[+§d28 §fⒺ §7Scribing XP] §6[56%]"),
            Some((Profession::Scribing, 28, None))
        );
        assert_eq!(
            parse("[+1,234.5 Woodcutting XP]"),
            Some((Profession::Woodcutting, 1234, None))
        );
        for profession in Profession::ALL {
            let line = format!("[+5 {} XP]", profession.name());
            assert_eq!(parse(&line), Some((profession, 5, None)));
        }
    }

    #[test]
    fn parses_level_ups() {
        assert_eq!(
            parse_profession_xp_chat("§e   You are now level 40 in §fⒺ§e Cooking"),
            Some((Profession::Cooking, 0, Some(40)))
        );
        assert_eq!(
            parse_profession_xp_chat("You are now level 3 in Fishing"),
            Some((Profession::Fishing, 0, Some(3)))
        );
    }

    #[test]
    fn other_lines_are_not_gains() {
        for line in [
            "",
            "+450 Combat XP",
            "You are now level 40 in combat",
            "Steve: +450 Mining XP",
            "+450 Mining XP is a lot",
            "[+450 Mining XP",
            "+many Mining XP",
            "+4 more Mining XP",
        ] {
            assert_eq!(parse_profession_xp_chat(line), None, "{line}");
        }
    }

    #[test]
    fn tracks_the_session_and_its_rate() {
        let mut tracker = ProfessionTracker::default();
        assert_eq!(tracker.hud_summary(60), None);
        assert_eq!(
            tracker.format_summary(60),
            ["No profession XP gained this session."]
        );

        assert!(tracker.on_chat("+450 Mining XP (Lv. 72)"));
        assert!(tracker.on_chat("[+50 Mining XP]"));
        assert!(tracker.on_chat("[+100 Farming XP]"));
        assert!(!tracker.on_chat("hello"));

        assert_eq!(tracker.xp(Profession::Mining), 500);
        assert_eq!(tracker.level(Profession::Mining), Some(72));
        assert_eq!(tracker.xp_per_hour(Profession::Mining, 1800), 1000);
        assert_eq!(tracker.xp_per_hour(Profession::Mining, 0), 0);
        assert_eq!(
            tracker.hud_summary(1800).as_deref(),
            Some("Farming: +100 XP (200 XP/h)")
        );
        assert_eq!(
            tracker.format_summary(1800),
            [
                "Farming: +100 XP (200 XP/h)",
                "Mining Lv. 72: +500 XP (1000 XP/h)"
            ]
        );

        tracker.reset();
        assert_eq!(tracker, ProfessionTracker::default());
    }

    #[test]
    fn huge_amounts_saturate() {
        let mut tracker = ProfessionTracker::default();
        tracker.record(Profession::Mining, u64::MAX, None);
        tracker.record(Profession::Mining, 1, None);
        assert_eq!(tracker.xp(Profession::Mining), u64::MAX);
        assert_eq!(tracker.xp_per_hour(Profession::Mining, 1), u64::MAX);
    }
}
