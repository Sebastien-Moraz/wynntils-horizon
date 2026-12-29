//! Wynncraft items, read from their name and lore.
//!
//! Two tooltip layouts are understood: the glyph-based one the server sends today, where tier and
//! rerolls are banners drawn with private-use characters and stats read `Walk Speed … +14%`, and
//! the older all-text one, where they read `Mythic Wand [3]` and `+14% Walk Speed`.
//!
//! Formatting codes are optional: they only serve to guess a rarity the lore doesn't state.

use crate::core::text_strip::clean;

/// Drawn before the name of an unidentified item.
const UNIDENTIFIED_GLYPH: char = '\u{E008}';
/// Starts the lore line that tracks a shiny item's statistic.
const SHINY_GLYPH: char = '\u{E04F}';
/// Name colours of crafting ingredients and materials.
const INGREDIENT_COLOR: &str = "§#20aa20ff";
const MATERIAL_COLOR: &str = "§#3cb0e6ff";

const ELEMENTS: [&str; 5] = ["Earth", "Thunder", "Water", "Fire", "Air"];
const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
const MAX_POWDER_TIER: u8 = 6;

/// An item's tier. Items without one, such as powders, are `Normal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rarity {
    Normal,
    Unique,
    Rare,
    Legendary,
    Fabled,
    Mythic,
    Set,
    Crafted,
}

impl Rarity {
    const ALL: [Self; 8] = [
        Self::Normal,
        Self::Unique,
        Self::Rare,
        Self::Legendary,
        Self::Fabled,
        Self::Mythic,
        Self::Set,
        Self::Crafted,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Unique => "Unique",
            Self::Rare => "Rare",
            Self::Legendary => "Legendary",
            Self::Fabled => "Fabled",
            Self::Mythic => "Mythic",
            Self::Set => "Set",
            Self::Crafted => "Crafted",
        }
    }

    /// Translucent slot background, as `0xAARRGGBB`. Fully transparent for `Normal`.
    pub fn highlight_argb(self) -> u32 {
        match self {
            Self::Normal => 0x0000_0000,
            Self::Unique => 0x55FF_FF55,
            Self::Rare => 0x55FF_55FF,
            Self::Legendary => 0x5555_FFFF,
            Self::Fabled => 0x55FF_5555,
            Self::Mythic => 0x55AA_00AA,
            Self::Set => 0x5555_FF55,
            Self::Crafted => 0x5500_AAAA,
        }
    }

    /// Slot border, as `0xAARRGGBB`: the highlight's colour, nearly opaque. Fully transparent for
    /// `Normal`.
    pub fn border_argb(self) -> u32 {
        match self {
            Self::Normal => 0x0000_0000,
            other => other.highlight_argb() | 0xDD00_0000,
        }
    }

    pub fn from_str_insensitive(s: &str) -> Option<Self> {
        let s = s.trim();
        Self::ALL
            .into_iter()
            .find(|rarity| rarity.name().eq_ignore_ascii_case(s))
    }

    /// The rarity whose items have names in this legacy colour.
    fn from_color_code(code: char) -> Option<Self> {
        Some(match code {
            'f' => Self::Normal,
            'e' => Self::Unique,
            'd' => Self::Rare,
            'b' => Self::Legendary,
            'c' => Self::Fabled,
            '5' => Self::Mythic,
            'a' => Self::Set,
            '3' => Self::Crafted,
            _ => return None,
        })
    }
}

/// What an item is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Weapon,
    Armour,
    Accessory,
    Ingredient,
    Powder {
        tier: u8,
        element: String,
    },
    Tome,
    Charm,
    /// Any player-made item, whatever its slot.
    Crafted,
    EmeraldPouch {
        tier: u8,
    },
    /// Any item still to be identified, whatever its slot.
    Unidentified,
    /// A Wynncraft item of no other kind, such as a crafting material.
    Unknown,
}

/// A weapon's base attack speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AttackSpeed {
    SuperFast,
    VeryFast,
    Fast,
    Normal,
    Slow,
    VerySlow,
    SuperSlow,
}

impl AttackSpeed {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "Super Fast" => Self::SuperFast,
            "Very Fast" => Self::VeryFast,
            "Fast" => Self::Fast,
            "Normal" => Self::Normal,
            "Slow" => Self::Slow,
            "Very Slow" => Self::VerySlow,
            "Super Slow" => Self::SuperSlow,
            _ => return None,
        })
    }
}

/// What a stat's value counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatUnit {
    Percent,
    Per3s,
    Per4s,
    Per5s,
    Tier,
    Raw,
}

impl StatUnit {
    const SUFFIXES: [(&str, Self); 6] = [
        ("%", Self::Percent),
        ("/3s", Self::Per3s),
        ("/4s", Self::Per4s),
        ("/5s", Self::Per5s),
        (" tiers", Self::Tier),
        (" tier", Self::Tier),
    ];

    /// Splits a unit off the start of `text`.
    fn split(text: &str) -> Option<(Self, &str)> {
        Self::SUFFIXES.iter().find_map(|&(suffix, unit)| {
            let rest = text.strip_prefix(suffix)?;
            (!rest.starts_with(char::is_alphanumeric)).then_some((unit, rest))
        })
    }
}

/// One rolled statistic of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentifiedStat {
    /// Name as displayed, without value or unit, like `Walk Speed`.
    pub name: String,
    pub value: i32,
    pub unit: StatUnit,
    /// Roll quality, from 0 to 3. Only the all-text layout has stars.
    pub stars: u8,
    /// Index of the stat's line in the lore given to [`parse`].
    pub line_index: usize,
}

/// A Wynncraft item, as far as its tooltip tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WynnItem {
    /// Name without icons, `Unidentified`/`Shiny` prefix, or reroll, durability and star suffix.
    pub name: String,
    /// Name as given to [`parse`].
    pub raw_name: String,
    pub rarity: Rarity,
    pub kind: ItemKind,
    /// `false` only for items still to be identified.
    pub identified: bool,
    pub shiny: bool,
    pub rerolls: Option<u32>,
    pub combat_level: Option<u32>,
    /// Required class with its donator skin, like `Mage/Dark Wizard`.
    pub class_req: Option<String>,
    pub attack_speed: Option<AttackSpeed>,
    /// Used and total powder slots.
    pub powder_slots: Option<(u8, u8)>,
    pub stats: Vec<IdentifiedStat>,
}

/// Reads an item from its display name and lore, or `None` if nothing marks it as Wynncraft's.
pub fn parse<S: AsRef<str>>(raw_name: &str, lore: &[S]) -> Option<WynnItem> {
    let mut name = parse_name(raw_name);
    if let Some(kind) = powder_kind(&name.text).or_else(|| emerald_pouch_kind(&name.text)) {
        return Some(simple_item(raw_name, name.text, kind));
    }

    let facts = LoreFacts::read(lore);
    let color = name_rarity(raw_name);
    let profession_item = if facts.ingredient || raw_name.contains(INGREDIENT_COLOR) {
        Some(ItemKind::Ingredient)
    } else if facts.material || raw_name.contains(MATERIAL_COLOR) {
        Some(ItemKind::Unknown)
    } else {
        None
    };
    if let Some(kind) = profession_item {
        return Some(WynnItem {
            combat_level: facts.combat_level,
            stats: facts.stats,
            ..simple_item(raw_name, name.text, kind)
        });
    }

    let named_kind = kind_from_name(&name.text);
    let unidentified = name.unidentified || facts.sealed;
    let stated_rarity = if facts.crafted {
        Some(Rarity::Crafted)
    } else {
        facts.rarity
    };
    let is_gear = stated_rarity.is_some()
        || facts.class_req.is_some()
        || facts.attack_speed.is_some()
        || facts.powder_slots.is_some()
        // Quests also state a combat level, and any plugin can colour a name.
        || (color.is_some()
            && (unidentified
                || named_kind.is_some()
                || (facts.combat_level.is_some() && !facts.stats.is_empty())));
    if !is_gear {
        return None;
    }

    let rarity = stated_rarity.or(color).unwrap_or(Rarity::Normal);
    let mut shiny = facts.shiny;
    // "Shiny Coin" is an ordinary item; only mythics come in a shiny variant.
    if (shiny || rarity == Rarity::Mythic)
        && let Some(rest) = name.text.strip_prefix("Shiny ")
    {
        name.text = rest.to_owned();
        shiny = true;
    }

    let kind = if unidentified {
        ItemKind::Unidentified
    } else if rarity == Rarity::Crafted {
        ItemKind::Crafted
    } else if let Some(kind) = facts.kind {
        kind
    } else if facts.class_req.is_some() || facts.attack_speed.is_some() {
        ItemKind::Weapon
    } else if facts.powder_slots.is_some() {
        // Accessories have no powder slots.
        ItemKind::Armour
    } else {
        named_kind.unwrap_or(ItemKind::Unknown)
    };

    Some(WynnItem {
        name: name.text,
        raw_name: raw_name.to_owned(),
        rarity,
        kind,
        identified: !unidentified,
        shiny,
        rerolls: name.rerolls.or(facts.rerolls),
        combat_level: facts.combat_level,
        class_req: facts.class_req,
        attack_speed: facts.attack_speed,
        powder_slots: facts.powder_slots,
        stats: facts.stats,
    })
}

/// An item with neither a tier nor anything to roll.
fn simple_item(raw_name: &str, name: String, kind: ItemKind) -> WynnItem {
    WynnItem {
        name,
        raw_name: raw_name.to_owned(),
        rarity: Rarity::Normal,
        kind,
        identified: true,
        shiny: false,
        rerolls: None,
        combat_level: None,
        class_req: None,
        attack_speed: None,
        powder_slots: None,
        stats: Vec::new(),
    }
}

struct ParsedName {
    text: String,
    unidentified: bool,
    rerolls: Option<u32>,
}

fn parse_name(raw: &str) -> ParsedName {
    let cleaned = clean(raw);
    // Icons drawn with ordinary symbols, as in "⬡ Warp" and "✤ Earth Powder VI".
    let mut text =
        cleaned.trim_start_matches(|c: char| !c.is_ascii() && !c.is_alphanumeric() || c == ' ');
    let mut unidentified = raw.contains(UNIDENTIFIED_GLYPH);
    if let Some(rest) = text.strip_prefix("Unidentified ") {
        text = rest;
        unidentified = true;
    }

    let mut rerolls = None;
    if let Some((before, inside)) = split_bracket_suffix(text) {
        rerolls = inside.parse().ok();
        // Rerolls, "[100%]" durability, "[3/3]" charges and "[✫✫✫]" ingredient stars all change
        // between copies of one item. A pouch's "[Tier VII]" doesn't.
        if !before.is_empty() && !inside.contains(char::is_alphabetic) {
            text = before;
        }
    }
    ParsedName {
        text: text.to_owned(),
        unidentified,
        rerolls,
    }
}

/// Splits `Warp [3]` into `Warp` and `3`.
fn split_bracket_suffix(text: &str) -> Option<(&str, &str)> {
    let (before, inside) = text.strip_suffix(']')?.rsplit_once('[')?;
    Some((before.trim_end(), inside.trim()))
}

/// The rarity suggested by the colour of the name's first letter.
fn name_rarity(raw: &str) -> Option<Rarity> {
    let mut color = None;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '§' {
            if c.is_alphanumeric() {
                return color.and_then(Rarity::from_color_code);
            }
            continue;
        }
        match chars.next()?.to_ascii_lowercase() {
            '#' => {
                for _ in 0..8 {
                    if chars.next_if(char::is_ascii_hexdigit).is_none() {
                        break;
                    }
                }
                color = None;
            }
            code if code.is_ascii_hexdigit() => color = Some(code),
            'r' => color = None,
            _ => {}
        }
    }
    None
}

fn powder_kind(name: &str) -> Option<ItemKind> {
    let (element, tier) = name.split_once(" Powder ")?;
    let tier = parse_tier(tier).filter(|&tier| tier <= MAX_POWDER_TIER)?;
    ELEMENTS.contains(&element).then(|| ItemKind::Powder {
        tier,
        element: element.to_owned(),
    })
}

fn emerald_pouch_kind(name: &str) -> Option<ItemKind> {
    let (before, inside) = split_bracket_suffix(name)?;
    if before != "Emerald Pouch" {
        return None;
    }
    let tier = parse_tier(inside.strip_prefix("Tier ")?)?;
    Some(ItemKind::EmeraldPouch { tier })
}

/// Reads a tier written in Roman or Arabic numerals.
fn parse_tier(text: &str) -> Option<u8> {
    (1..)
        .zip(ROMAN)
        .find_map(|(tier, roman)| (roman == text).then_some(tier))
        .or_else(|| text.parse().ok().filter(|&tier| tier > 0))
}

fn kind_from_name(name: &str) -> Option<ItemKind> {
    if name.starts_with("Tome of ") || name.contains(" Tome of ") {
        return Some(ItemKind::Tome);
    }
    if name.starts_with("Charm of the ") {
        return Some(ItemKind::Charm);
    }
    kind_from_type(name.rsplit(' ').next()?)
}

/// The kind of an item type, as written after its rarity.
fn kind_from_type(word: &str) -> Option<ItemKind> {
    Some(match word.to_ascii_lowercase().as_str() {
        "wand" | "spear" | "bow" | "dagger" | "relik" | "weapon" => ItemKind::Weapon,
        "helmet" | "chestplate" | "leggings" | "boots" | "armour" | "armor" => ItemKind::Armour,
        "ring" | "bracelet" | "necklace" | "accessory" => ItemKind::Accessory,
        "tome" => ItemKind::Tome,
        "charm" => ItemKind::Charm,
        _ => return None,
    })
}

/// Everything the lore says about an item.
#[derive(Default)]
struct LoreFacts {
    rarity: Option<Rarity>,
    kind: Option<ItemKind>,
    crafted: bool,
    ingredient: bool,
    material: bool,
    sealed: bool,
    shiny: bool,
    rerolls: Option<u32>,
    combat_level: Option<u32>,
    class_req: Option<String>,
    attack_speed: Option<AttackSpeed>,
    powder_slots: Option<(u8, u8)>,
    stats: Vec<IdentifiedStat>,
}

impl LoreFacts {
    fn read<S: AsRef<str>>(lore: &[S]) -> Self {
        let mut facts = Self::default();
        let mut has_banners = false;
        // A set's bonuses look like the item's own stats.
        let mut in_set_bonus = false;

        for (line_index, raw) in lore.iter().enumerate() {
            let raw = raw.as_ref();
            let line = clean(raw);
            let banners = decode_banners(raw);
            if !banners.is_empty() {
                has_banners = true;
                in_set_bonus = banners[0] == "SET" && parse_fraction(&line).is_some();
                facts.read_banners(&banners, raw, &line);
                continue;
            }
            if raw.contains(SHINY_GLYPH) {
                facts.shiny = true;
                continue;
            }
            if line.is_empty() {
                // Only the all-text layout ends the bonuses with a blank line.
                in_set_bonus &= has_banners;
                continue;
            }
            if line.starts_with("Set Bonus") {
                in_set_bonus = true;
                continue;
            }
            if facts.read_line(&line) || in_set_bonus {
                continue;
            }
            // With banners, a leading value is the item's base health: "+5,230 Health".
            let stat = parse_trailing_value(&line)
                .or_else(|| (!has_banners).then(|| parse_leading_value(&line)).flatten());
            if let Some((name, value)) = stat {
                facts.stats.push(IdentifiedStat {
                    name,
                    value: value.amount,
                    unit: value.unit,
                    stars: value.stars,
                    line_index,
                });
            }
        }
        facts
    }

    fn read_banners(&mut self, banners: &[String], raw: &str, line: &str) {
        if raw.contains(SHINY_GLYPH) {
            // Its banner counts the rerolls of the tracked statistic, not of the item.
            self.shiny = true;
        } else if let Some(rarity) = Rarity::from_str_insensitive(&banners[0])
            // The banner of an item's set starts with "SET" too, but counts the equipped pieces.
            && parse_fraction(line).is_none()
        {
            if self.rarity.is_none() {
                self.rarity = Some(rarity);
                self.crafted |= rarity == Rarity::Crafted;
                self.kind = banners[1..].iter().find_map(|text| kind_from_type(text));
            }
        } else if banners[0] == "POWDER SLOTS" {
            self.powder_slots = self.powder_slots.or_else(|| parse_fraction(line));
        } else if self.rerolls.is_none() {
            self.rerolls = banners[0].parse().ok();
        }
    }

    /// Reads a line of text that isn't a stat. Returns whether it was recognised.
    fn read_line(&mut self, line: &str) -> bool {
        // Requirements start with a "✔" or "✖".
        let line = line.trim_start_matches(|c: char| !c.is_ascii() || c == ' ');
        if let Some((rarity, kind, rerolls)) = parse_tier_line(line) {
            self.rarity = self.rarity.or(Some(rarity));
            self.crafted |= rarity == Rarity::Crafted;
            self.kind = self.kind.take().or(kind);
            self.rerolls = self.rerolls.or(rerolls);
        } else if let Some(level) = parse_combat_level(line) {
            self.combat_level = Some(level);
        } else if let Some(class) = line
            .strip_prefix("Class Req: ")
            .or_else(|| line.strip_prefix("Class Type "))
        {
            self.class_req = Some(class.to_owned());
        } else if let Some(speed) = parse_attack_speed(line) {
            self.attack_speed = Some(speed);
        } else if let Some(slots) = parse_powder_slots(line) {
            self.powder_slots = Some(slots);
        } else if line == "Crafting Ingredient" {
            self.ingredient = true;
        } else if line == "Crafting Material" {
            self.material = true;
        } else if line.starts_with("Crafted by ") {
            self.crafted = true;
        } else if line.contains("Item Identifier") || line.contains("powers have been sealed") {
            self.sealed = true;
        } else {
            return false;
        }
        true
    }
}

/// Decodes the words drawn as banners: letters and digits on a coloured background, each a glyph
/// of its own, between an opening and a closing one.
fn decode_banners(raw: &str) -> Vec<String> {
    let mut banners = Vec::new();
    let mut open: Option<String> = None;
    for c in raw.chars() {
        let decoded = match c {
            '\u{E060}' => {
                open = Some(String::new());
                continue;
            }
            '\u{E062}' => {
                banners.extend(open.take().filter(|text| !text.is_empty()));
                continue;
            }
            '\u{E061}' => Some(' '),
            '\u{E030}'..='\u{E049}' => char::from_u32(u32::from(c) - 0xE030 + u32::from('A')),
            '\u{E050}'..='\u{E059}' => char::from_u32(u32::from(c) - 0xE050 + u32::from('0')),
            _ => None,
        };
        if let (Some(text), Some(decoded)) = (&mut open, decoded) {
            text.push(decoded);
        }
    }
    banners
}

/// Reads `Mythic Wand [3]`, or the `- Tier: Mythic` of an unidentified box.
fn parse_tier_line(line: &str) -> Option<(Rarity, Option<ItemKind>, Option<u32>)> {
    if let Some(tier) = line.trim_start_matches("- ").strip_prefix("Tier: ") {
        return Some((Rarity::from_str_insensitive(tier)?, None, None));
    }
    let (text, inside) = split_bracket_suffix(line).unwrap_or((line, ""));
    let (rarity, item_type) = text.split_once(' ')?;
    let rarity = Rarity::from_str_insensitive(rarity)?;
    let kind = kind_from_type(item_type.rsplit(' ').next()?);
    let untyped = matches!(
        item_type,
        "Item" | "Raid Reward" | "Potion" | "Food" | "Scroll"
    );
    (kind.is_some() || untyped).then(|| (rarity, kind, inside.parse().ok()))
}

/// Reads `Combat Lv. Min: 99` and `Combat Level 99`.
fn parse_combat_level(line: &str) -> Option<u32> {
    let rest = line.strip_prefix("Combat ")?;
    let rest = rest
        .strip_prefix("Lv.")
        .or_else(|| rest.strip_prefix("Level"))?
        .trim_start();
    let rest = rest.strip_prefix("Min").unwrap_or(rest);
    rest.trim_start_matches([':', ' ']).parse().ok()
}

/// Reads `Very Fast Attack Speed` and `Very Fast (3.1 hits/s)`.
fn parse_attack_speed(line: &str) -> Option<AttackSpeed> {
    let name = line.strip_suffix(" Attack Speed").or_else(|| {
        let (name, rate) = line.split_once(" (")?;
        rate.ends_with("hits/s)").then_some(name)
    })?;
    AttackSpeed::from_name(name)
}

/// Reads `[0/2] Powder Slots`, whatever powders are listed after it.
fn parse_powder_slots(line: &str) -> Option<(u8, u8)> {
    let (slots, _) = line.split_once("] Powder Slots")?;
    parse_fraction(slots.strip_prefix('[')?)
}

fn parse_fraction(text: &str) -> Option<(u8, u8)> {
    let (used, max) = text.split_once('/')?;
    Some((used.trim().parse().ok()?, max.trim().parse().ok()?))
}

struct StatValue {
    amount: i32,
    unit: StatUnit,
    stars: u8,
}

/// Reads the value at the start of `text`, like `+185**` or `-20%`, and returns what follows it.
/// A crafted item's `+10%/12%` gives its current value, 10%.
fn split_value(text: &str) -> Option<(StatValue, &str)> {
    let (negative, digits) = match text.strip_prefix('+') {
        Some(rest) => (false, rest),
        None => (true, text.strip_prefix('-')?),
    };
    let (amount, mut rest) = split_number(digits)?;
    let mut unit = None;
    if let Some((found, after)) = StatUnit::split(rest) {
        (unit, rest) = (Some(found), after);
    }
    if let Some(max) = rest.strip_prefix('/')
        && let Some((_, after)) = split_number(max.trim_start_matches(['+', '-']))
    {
        rest = after;
        if let Some((found, after)) = StatUnit::split(rest) {
            unit = unit.or(Some(found));
            rest = after;
        }
    }

    let after_stars = rest.trim_start().trim_start_matches('*');
    let stars = count_stars(rest.trim_start().len() - after_stars.len());
    // Whatever else is glued to the number makes it something other than a stat, as in "+8.33/s".
    if stars == 0 && !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    let value = StatValue {
        amount: if negative { -amount } else { amount },
        unit: unit.unwrap_or(StatUnit::Raw),
        stars,
    };
    Some((value, after_stars.trim_start()))
}

/// Reads the digits at the start of `text`, with or without thousands separators.
fn split_number(text: &str) -> Option<(i32, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit() && c != ',')
        .unwrap_or(text.len());
    let (digits, rest) = text.split_at(end);
    Some((digits.replace(',', "").parse().ok()?, rest))
}

fn count_stars(count: usize) -> u8 {
    u8::try_from(count).map_or(3, |count| count.min(3))
}

/// Reads `+14% Walk Speed`, but not a range of possible rolls like `+9% to +30% Walk Speed`.
fn parse_leading_value(line: &str) -> Option<(String, StatValue)> {
    let (mut value, rest) = split_value(line)?;
    let name = rest.trim_end_matches('*');
    if value.stars == 0 {
        value.stars = count_stars(rest.len() - name.len());
    }
    let name = name.trim_end();
    let is_name = name.starts_with(char::is_alphanumeric)
        && name.contains(char::is_alphabetic)
        && !name.starts_with("to ")
        && !name.contains(':');
    is_name.then(|| (name.to_owned(), value))
}

/// Reads `Walk Speed +14%`.
fn parse_trailing_value(line: &str) -> Option<(String, StatValue)> {
    let sign = line.rfind(' ').and_then(|last| {
        // The value itself has a space in "+1 tier".
        [last, line[..last].rfind(' ').unwrap_or(last)]
            .into_iter()
            .find(|&space| line[space + 1..].starts_with(['+', '-']))
    })?;
    let (name, value) = (&line[..sign], &line[sign + 1..]);
    let (value, rest) = split_value(value)?;
    // Stat names are capitalised, unlike a sentence that happens to end with a value.
    let is_name = name.contains(char::is_alphabetic)
        && !name.contains(':')
        && name.split(' ').all(|word| {
            matches!(word, "from" | "of" | "and")
                || word.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit())
        });
    (is_name && rest.is_empty()).then(|| (name.to_owned(), value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::text_strip::{live_dump, strip_codes};

    const NO_LORE: [&str; 0] = [];

    fn stat(name: &str, value: i32, unit: StatUnit, stars: u8, line: usize) -> IdentifiedStat {
        IdentifiedStat {
            name: name.to_owned(),
            value,
            unit,
            stars,
            line_index: line,
        }
    }

    /// Draws `text` as the server does: a background glyph per character, then the text over it.
    fn banner(text: &str) -> String {
        let mut out = String::from("\u{E060}\u{CFFFF}");
        for c in text.chars() {
            let base = match c {
                ' ' => 0xE061,
                '0'..='9' => 0xE050 + u32::from(c) - u32::from('0'),
                _ => 0xE030 + u32::from(c) - u32::from('A'),
            };
            out.extend(char::from_u32(base));
            out.push('\u{CFFFF}');
        }
        out.push_str("\u{E062}\u{CFFE6}§0");
        for c in text.chars().filter(char::is_ascii_uppercase) {
            out.extend(char::from_u32(0xE000 + u32::from(c) - u32::from('A')));
        }
        out.push('\u{D0002}');
        out
    }

    #[test]
    fn rarity_names_round_trip() {
        for rarity in Rarity::ALL {
            let upper = rarity.name().to_uppercase();
            assert_eq!(Rarity::from_str_insensitive(&upper), Some(rarity));
        }
        assert_eq!(
            Rarity::from_str_insensitive(" mythic "),
            Some(Rarity::Mythic)
        );
        assert_eq!(Rarity::from_str_insensitive("epic"), None);
    }

    #[test]
    fn rarity_colors() {
        assert_eq!(Rarity::Mythic.highlight_argb(), 0x55AA_00AA);
        assert_eq!(Rarity::Mythic.border_argb(), 0xDDAA_00AA);
        assert_eq!(Rarity::Normal.highlight_argb(), 0);
        assert_eq!(Rarity::Normal.border_argb(), 0);
        for rarity in Rarity::ALL.into_iter().filter(|&r| r != Rarity::Normal) {
            assert_eq!(rarity.border_argb() >> 24, 0xDD);
            assert_eq!(
                rarity.border_argb() & 0xFF_FFFF,
                rarity.highlight_argb() & 0xFF_FFFF
            );
        }
    }

    #[test]
    fn mythic_wand() {
        let lore = [
            "§7Very Slow Attack Speed",
            "",
            "§f✣ Neutral Damage: 700-900",
            "§a✔ §7Class Req: Mage/Dark Wizard",
            "§a✔ §7Combat Lv. Min: 99",
            "§c✖ §7Agility Min: 130",
            "",
            "§a+185%§2** §7Spell Damage",
            "§a+14% §7Walk Speed",
            "§c-20% §7Health Regen",
            "§a+5/5s §7Mana Regen",
            "§a+2 tier §7Attack Speed",
            "§a+1,250§2*** §7Health",
            "",
            "§7[0/3] Powder Slots",
            "§5Mythic Wand",
        ];
        let item = parse("§5Warp §7[3]", &lore).unwrap();
        assert_eq!(item.name, "Warp");
        assert_eq!(item.raw_name, "§5Warp §7[3]");
        assert_eq!(item.rarity, Rarity::Mythic);
        assert_eq!(item.kind, ItemKind::Weapon);
        assert!(item.identified);
        assert!(!item.shiny);
        assert_eq!(item.rerolls, Some(3));
        assert_eq!(item.combat_level, Some(99));
        assert_eq!(item.class_req.as_deref(), Some("Mage/Dark Wizard"));
        assert_eq!(item.attack_speed, Some(AttackSpeed::VerySlow));
        assert_eq!(item.powder_slots, Some((0, 3)));
        assert_eq!(
            item.stats,
            [
                stat("Spell Damage", 185, StatUnit::Percent, 2, 7),
                stat("Walk Speed", 14, StatUnit::Percent, 0, 8),
                stat("Health Regen", -20, StatUnit::Percent, 0, 9),
                stat("Mana Regen", 5, StatUnit::Per5s, 0, 10),
                stat("Attack Speed", 2, StatUnit::Tier, 0, 11),
                stat("Health", 1250, StatUnit::Raw, 3, 12),
            ]
        );
    }

    /// Line formats from Wynntils' own test captures of the current tooltips.
    fn glyph_wand_lore() -> Vec<String> {
        vec![
            format!(
                "§f\u{D0026}§5{}§5\u{D0001}§#e0b3e6ff{}§5\u{D0001}",
                banner("MYTHIC"),
                banner("WAND")
            ),
            "§#e0b3e6ff1,009§f DPS".to_owned(),
            "§f\u{E007}§7 Very Fast §8(3.1 hits/s)".to_owned(),
            "§f\u{D0002}\u{CFFFF}\u{E005}\u{CFFFF} §730-60§f \u{E004}\u{CFFFF} §7125-145".to_owned(),
            "§f\u{E006}\u{CFFFF} Class Type\u{CFFC4}\u{D0053}§7Mage/Dark Wizard".to_owned(),
            "§f\u{E006}\u{CFFFF} Combat Level\u{CFFBB}\u{D0096}§798".to_owned(),
            format!(
                "§f\u{E04F}\u{CFFFF}§#c2f2f2ff Deaths\u{CFFD7}\u{D0088}§f0§#c2f2f2ff {}",
                banner("1")
            ),
            format!("§f\u{D008F}§#c2f2f2ff{}§f\u{CFFF6}\u{F005}", banner("12")),
            "§fLife Steal\u{CFFD5}\u{D0061}§#acfac6ff+535/3s§f §8\u{E023}\u{CFFF7}§#d7fe55ff\u{E019}"
                .to_owned(),
            "§fHealth\u{CFFE5}\u{D0068}§#acfac6ff+2,730§f §8\u{E023}\u{CFFF7}§#fee947ff\u{E014}"
                .to_owned(),
            "§fFire Damage\u{CFFCC}\u{D006E}§#faacacff-28%§f §8\u{E023}\u{CFFF7}§#c2fe55ff\u{E01A}"
                .to_owned(),
            "§fAttack Speed\u{CFFCC}\u{D006E}§#acfac6ff+1 tier".to_owned(),
        ]
    }

    fn assert_glyph_wand(item: &WynnItem) {
        assert_eq!(item.name, "Warp");
        assert_eq!(item.rarity, Rarity::Mythic);
        assert_eq!(item.kind, ItemKind::Weapon);
        assert!(item.identified);
        assert!(item.shiny);
        assert_eq!(item.rerolls, Some(12));
        assert_eq!(item.combat_level, Some(98));
        assert_eq!(item.class_req.as_deref(), Some("Mage/Dark Wizard"));
        assert_eq!(item.attack_speed, Some(AttackSpeed::VeryFast));
        assert_eq!(
            item.stats,
            [
                stat("Life Steal", 535, StatUnit::Per3s, 0, 8),
                stat("Health", 2730, StatUnit::Raw, 0, 9),
                stat("Fire Damage", -28, StatUnit::Percent, 0, 10),
                stat("Attack Speed", 1, StatUnit::Tier, 0, 11),
            ]
        );
    }

    #[test]
    fn mythic_wand_in_the_glyph_layout() {
        let item = parse("\u{CF000}§5Shiny Warp\u{CF000}", &glyph_wand_lore()).unwrap();
        assert_glyph_wand(&item);
    }

    #[test]
    fn glyph_layout_needs_no_formatting_codes() {
        let lore: Vec<String> = glyph_wand_lore().iter().map(|l| strip_codes(l)).collect();
        let item = parse("\u{CF000}Shiny Warp\u{CF000}", &lore).unwrap();
        assert_glyph_wand(&item);
    }

    #[test]
    fn glyph_layout_separates_base_health_set_bonuses_and_powders() {
        let lore = [
            format!("§f\u{D0026}§b{}{}", banner("LEGENDARY"), banner("HELMET")),
            "§f\u{D0002}§#cff9f9ff+5,135§f Health".to_owned(),
            "§fWalk Speed\u{CFFD5}\u{D0061}§#acfac6ff+9%".to_owned(),
            format!(
                "§b{}§#cff9f9ff{}\u{CFFC9}\u{D0089}§72/8",
                banner("SET"),
                banner("MORPH")
            ),
            String::new(),
            "§fXP Bonus\u{CFFD5}\u{D0061}§#acfac6ff+10%".to_owned(),
            format!(
                "§#e0b3e6ff{}§f\u{CFFAA}\u{D007E}§71/3",
                banner("POWDER SLOTS")
            ),
            "§f\u{E002}\u{CFFFF} §eThunder IV\u{D000A}".to_owned(),
        ];
        let item = parse("\u{CF000}§bMorph-Ruby\u{CF000}", &lore).unwrap();
        assert_eq!(item.rarity, Rarity::Legendary);
        assert_eq!(item.kind, ItemKind::Armour);
        assert_eq!(item.powder_slots, Some((1, 3)));
        assert_eq!(item.rerolls, None);
        assert_eq!(item.stats, [stat("Walk Speed", 9, StatUnit::Percent, 0, 2)]);
    }

    #[test]
    fn legendary_armour() {
        let lore = [
            "§4❤ Health: +2890",
            "§2✤ Earth§7 Defence: +120",
            "",
            "§a✔ §7Combat Lv. Min: 94",
            "",
            "§a+7 §7Strength",
            "§a+12%§2* §7Main Attack Damage",
            "",
            "§aSet Bonus:",
            "§a+10% §7XP Bonus",
            "",
            "§7[2/2] Powder Slots [§2✤ §e✦§7]",
            "§bLegendary Chestplate§7 [1]",
            "§8A relic of the old guard.",
        ];
        let item = parse("§bGolem Shell", &lore).unwrap();
        assert_eq!(item.name, "Golem Shell");
        assert_eq!(item.rarity, Rarity::Legendary);
        assert_eq!(item.kind, ItemKind::Armour);
        assert_eq!(item.rerolls, Some(1));
        assert_eq!(item.combat_level, Some(94));
        assert_eq!(item.class_req, None);
        assert_eq!(item.attack_speed, None);
        assert_eq!(item.powder_slots, Some((2, 2)));
        assert_eq!(
            item.stats,
            [
                stat("Strength", 7, StatUnit::Raw, 0, 5),
                stat("Main Attack Damage", 12, StatUnit::Percent, 1, 6),
            ]
        );
    }

    #[test]
    fn kinds_from_the_tier_line() {
        let kind = |line: &str| parse("Thing", &[line]).map(|item| (item.rarity, item.kind));
        assert_eq!(
            kind("§dRare Ring"),
            Some((Rarity::Rare, ItemKind::Accessory))
        );
        assert_eq!(
            kind("§cFabled Tome"),
            Some((Rarity::Fabled, ItemKind::Tome))
        );
        assert_eq!(
            kind("§eUnique Charm"),
            Some((Rarity::Unique, ItemKind::Charm))
        );
        assert_eq!(kind("§aSet Item"), Some((Rarity::Set, ItemKind::Unknown)));
        assert_eq!(kind("§7Rare sightings were reported"), None);
    }

    #[test]
    fn untyped_tier_line_falls_back_on_other_lines() {
        let kind = |line: &str| parse("§dThing", &["§dRare Item", line]).unwrap().kind;
        assert_eq!(kind("§7Fast Attack Speed"), ItemKind::Weapon);
        assert_eq!(kind("§7[0/2] Powder Slots"), ItemKind::Armour);
        assert_eq!(kind(""), ItemKind::Unknown);
    }

    #[test]
    fn unidentified_item() {
        let lore = [
            "§7Fast Attack Speed",
            "§a✔ §7Combat Lv. Min: 80",
            "§a+9%§2 to §a+30% §7Walk Speed",
            "§a+5§2 to §a12 §7Strength",
            "§7This §cFabled Item§7's powers have",
            "§7been sealed. Take it to an §fItem Identifier",
        ];
        let item = parse("§cUnidentified Renda Langit", &lore).unwrap();
        assert_eq!(item.name, "Renda Langit");
        assert_eq!(item.rarity, Rarity::Fabled);
        assert_eq!(item.kind, ItemKind::Unidentified);
        assert!(!item.identified);
        assert_eq!(item.combat_level, Some(80));
        assert_eq!(item.attack_speed, Some(AttackSpeed::Fast));
        assert_eq!(item.stats, []);
    }

    #[test]
    fn unidentified_marks() {
        let glyph = parse(
            "\u{CF000}§f\u{E008}\u{D0002}§5Shiny Lament\u{CF000}",
            &NO_LORE,
        )
        .unwrap();
        assert_eq!(glyph.name, "Lament");
        assert_eq!(glyph.rarity, Rarity::Mythic);
        assert_eq!(glyph.kind, ItemKind::Unidentified);
        assert!(glyph.shiny);

        let boxed = parse(
            "Unidentified Bow",
            &["§7- Lv. Range: 94-98", "§7- Tier: §5Mythic"],
        );
        let boxed = boxed.unwrap();
        assert_eq!(boxed.name, "Bow");
        assert_eq!(boxed.rarity, Rarity::Mythic);
        assert_eq!(boxed.combat_level, None);
        assert!(!boxed.identified);
    }

    #[test]
    fn only_mythics_lose_the_shiny_prefix() {
        let mythic = parse("§f⬡ §5Shiny Divzer", &["§5Mythic Bow"]).unwrap();
        assert_eq!((mythic.name.as_str(), mythic.shiny), ("Divzer", true));
        let coin = parse("§eShiny Coin", &["§eUnique Necklace"]).unwrap();
        assert_eq!((coin.name.as_str(), coin.shiny), ("Shiny Coin", false));
    }

    #[test]
    fn powder() {
        let lore = ["§7Tier 6", "§8Effect on Weapons:", "§a+14% §7Earth Damage"];
        for raw in [
            "§2✤ Earth Powder VI",
            "Earth Powder VI",
            "§2\u{E001} Earth Powder VI",
        ] {
            let item = parse(raw, &lore).unwrap();
            assert_eq!(item.name, "Earth Powder VI");
            assert_eq!(
                item.kind,
                ItemKind::Powder {
                    tier: 6,
                    element: "Earth".to_owned()
                }
            );
            assert_eq!(item.rarity, Rarity::Normal);
            assert!(item.identified);
            assert_eq!(item.stats, []);
        }
        assert_eq!(parse("Earth Powder VII", &NO_LORE), None);
        assert_eq!(parse("Blaze Powder", &NO_LORE), None);
    }

    #[test]
    fn emerald_pouch() {
        for raw in ["§aEmerald Pouch§2 [Tier VII]", "§aEmerald Pouch §2[Tier 7]"] {
            let item = parse(raw, &["§6§l1 024²"]).unwrap();
            assert_eq!(item.kind, ItemKind::EmeraldPouch { tier: 7 });
            assert_eq!(item.rarity, Rarity::Normal);
            assert_eq!(item.rerolls, None);
        }
        assert_eq!(parse("Emerald Pouch", &NO_LORE), None);
    }

    #[test]
    fn ingredients_and_materials() {
        let lore = [
            "§8Crafting Ingredient",
            "",
            "§a+3% §7Walk Speed",
            "§a+4§2 to §a6 §7Dexterity",
        ];
        let item = parse("§7Shimmering Sand§6 [§e✫§8✫✫§6]", &lore).unwrap();
        assert_eq!(item.name, "Shimmering Sand");
        assert_eq!(item.kind, ItemKind::Ingredient);
        assert_eq!(item.stats, [stat("Walk Speed", 3, StatUnit::Percent, 0, 2)]);

        let glyph = parse("\u{CF000}§#20aa20ffWorm Sign\u{CF000}", &NO_LORE).unwrap();
        assert_eq!(glyph.name, "Worm Sign");
        assert_eq!(glyph.kind, ItemKind::Ingredient);

        let material = parse("§fCopper Ingot§6 [§e✫§8✫✫§6]", &["§7Crafting Material"]).unwrap();
        assert_eq!(material.kind, ItemKind::Unknown);
    }

    #[test]
    fn crafted_item() {
        let lore = [
            "§7Normal Attack Speed",
            "§a✔ §7Combat Lv. Min: 103",
            "§a+10%§8/12% §7Walk Speed",
            "§a+8§8/9/3s §7Mana Steal",
            "§c-3§8/-4 §7Agility",
            "§7[1/3] Powder Slots [§b✽§7]",
            "§3Crafted Spear§8 [174/190 Durability]",
        ];
        let item = parse("§3§oStorm Pike§b§o [91%]", &lore).unwrap();
        assert_eq!(item.name, "Storm Pike");
        assert_eq!(item.rarity, Rarity::Crafted);
        assert_eq!(item.kind, ItemKind::Crafted);
        assert!(item.identified);
        assert_eq!(item.rerolls, None);
        assert_eq!(item.powder_slots, Some((1, 3)));
        assert_eq!(
            item.stats,
            [
                stat("Walk Speed", 10, StatUnit::Percent, 0, 2),
                stat("Mana Steal", 8, StatUnit::Per3s, 0, 3),
                stat("Agility", -3, StatUnit::Raw, 0, 4),
            ]
        );

        let signed = parse("Pike", &["§f\u{D000F}§#aed4d4ffCrafted by Someone"]).unwrap();
        assert_eq!(signed.rarity, Rarity::Crafted);
    }

    #[test]
    fn vanilla_items_are_rejected() {
        assert_eq!(parse("Diamond Sword", &NO_LORE), None);
        assert_eq!(parse("Bow", &NO_LORE), None);
        assert_eq!(parse("", &NO_LORE), None);
        assert_eq!(parse("§bExcalibur [3]", &NO_LORE), None);
        let attributes = [
            "Sharpness V",
            "",
            "When in Main Hand:",
            " 7 Attack Damage",
            " 1.6 Attack Speed",
            "+3 Armor",
            "+20% Mining Efficiency",
        ];
        assert_eq!(parse("Netherite Sword", &attributes), None);
    }

    #[test]
    fn quests_are_not_items() {
        let lore = ["§a✔ §7Combat Lv. Min: 80", "§a- §7Length: Long"];
        assert_eq!(parse("§eThe Qira Hive", &lore), None);
    }

    #[test]
    fn text_that_only_resembles_a_stat() {
        for line in [
            "+ 5% Walk Speed",
            "+5",
            "+5%",
            "+99999999999 Health",
            "Health +8.33/s",
            "Raises your damage by +20%",
            "❤ Health: +2890",
            "+",
            "-",
            " ",
            "+,% x",
        ] {
            let item = parse("Thing", &["Rare Item", line]).unwrap();
            assert_eq!(item.stats, [], "{line}");
        }
    }

    #[test]
    fn live_guardian() {
        let name = live_dump::value("held_item.name").unwrap();
        let item = parse(&name, &live_dump::lore()).unwrap();
        assert_eq!(item.name, "Guardian");
        assert_eq!(item.rarity, Rarity::Mythic);
        assert_eq!(item.kind, ItemKind::Weapon);
        assert_eq!(item.combat_level, Some(93));
        assert_eq!(item.class_req.as_deref(), Some("Warrior/Knight"));
        assert_eq!(item.attack_speed, Some(AttackSpeed::Normal));
        assert!(item.identified);
        use StatUnit::{Per5s, Percent, Raw};
        let expected = [
            ("Defence", 20, Raw),
            ("Thorns", 12, Percent),
            ("Mana Regen", 8, Per5s),
            ("Health", 5760, Raw),
            ("Health Regen", 900, Raw),
            ("Earth Defence", 23, Percent),
            ("Water Defence", 10, Percent),
            ("Fire Defence", 13, Percent),
        ];
        let expected: Vec<_> = (17..)
            .zip(expected)
            .map(|(line, (name, value, unit))| stat(name, value, unit, 0, line))
            .collect();
        assert_eq!(item.stats, expected);
    }
}
