//! Wynncraft items, read from their name and lore.
//!
//! Two tooltip layouts are understood: the glyph-based one the server sends today, where tier and
//! rerolls are banners drawn with private-use characters and stats read `Walk Speed … +14%`, and
//! the older all-text one, where they read `Mythic Wand [3]` and `+14% Walk Speed`.
//!
//! Formatting codes are optional: they only serve to guess a rarity the lore doesn't state, and to
//! tell a perfect roll. [`parse_styled`] also has the fonts, which tell the tooltip's sections and
//! the item's emblem from other glyphs.

use std::ops::Range;
use std::str::FromStr;

use crate::core::styled_text::StyledText;
use crate::core::text_strip::{clean, is_font_glyph};

/// Drawn before the name of an unidentified item.
const UNIDENTIFIED_GLYPH: char = '\u{E008}';
/// Starts the lore line that tracks a shiny item's statistic.
const SHINY_GLYPH: char = '\u{E04F}';
/// Name colours of crafting ingredients and materials.
const INGREDIENT_COLOR: &str = "§#20aa20ff";
const MATERIAL_COLOR: &str = "§#3cb0e6ff";
const INGREDIENT_RGB: u32 = 0x20_AA20;
const MATERIAL_RGB: u32 = 0x3C_B0E6;
/// The resource pack animates this colour as a rainbow, for perfect rolls.
const RAINBOW_RGB: u32 = 0x00_F000;
/// Of the flavour text.
const DARK_GRAY_RGB: u32 = 0x55_5555;
/// Of stat names, unlike the text of major IDs.
const WHITE_RGB: u32 = 0xFF_FFFF;

/// Draws the lines between the sections of a tooltip.
const DIVIDER_FONT: &str = "tooltip/divider";
/// Fonts of the item's picture. Their glyphs mean other things elsewhere: a spear is drawn with
/// [`UNIDENTIFIED_GLYPH`].
const EMBLEM_FONTS: [&str; 2] = ["tooltip/emblem/frame", "tooltip/emblem/sprite"];
/// Draws the icon before the name of a major ID.
const MAJOR_ID_FONT: &str = "tooltip/identification/major";
/// The same icon and the spacer after it, for text without fonts.
const MAJOR_ID_ICON: &str = "\u{E000}\u{D0002}";

/// A roll gauge is its full circle in dark gray, a spacer back over it, and the filled part.
const GAUGE_START: [char; 2] = ['\u{E023}', '\u{CFFF7}'];
/// Takes the place of the filled part of an empty gauge.
const EMPTY_GAUGE: char = '\u{D0009}';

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

    /// The rarity whose items have names in this colour, as `0xRRGGBB`.
    fn from_rgb(rgb: u32) -> Option<Self> {
        Some(match rgb {
            0xFF_FFFF => Self::Normal,
            0xFF_FF55 => Self::Unique,
            0xFF_55FF => Self::Rare,
            0x55_FFFF => Self::Legendary,
            0xFF_5555 => Self::Fabled,
            0xAA_00AA => Self::Mythic,
            0x55_FF55 => Self::Set,
            0x00_AAAA => Self::Crafted,
            _ => return None,
        })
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

/// The circle the server draws after a rolled stat, the fuller the better the roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollGauge {
    /// How much is filled, from 0 to [`Self::STAGES`].
    pub stage: u8,
    /// Whether it has the colour of perfect rolls. Unknown, so `false`, without formatting.
    pub perfect: bool,
}

impl RollGauge {
    pub const STAGES: u8 = 36;

    /// The roll as a percentage, to about 3 points.
    pub fn percent(self) -> f32 {
        if self.perfect {
            return 100.0;
        }
        100.0 * f32::from(self.stage) / f32::from(Self::STAGES)
    }

    /// Finds the gauge of a lore line.
    fn read(line: &StyledText) -> Option<Self> {
        let glyphs: Vec<(char, Option<u32>)> = line
            .parts()
            .iter()
            .flat_map(|part| part.text.chars().map(|c| (c, part.style.color)))
            .collect();
        glyphs.windows(3).find_map(|window| {
            let [(circle, _), (spacer, _), (filled, color)] = *window else {
                return None;
            };
            if [circle, spacer] != GAUGE_START {
                return None;
            }
            // The font draws each stage twice, filled counterclockwise and clockwise.
            let index = match filled {
                EMPTY_GAUGE => 0,
                '\u{E000}'..='\u{E023}' => u32::from(filled) - 0xE000 + 1,
                '\u{F000}'..='\u{F023}' => u32::from(filled) - 0xF000 + 1,
                _ => return None,
            };
            Some(Self {
                stage: u8::try_from(index).ok()?,
                perfect: color == Some(RAINBOW_RGB),
            })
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
    /// Only the glyph-based layout has gauges, and only for stats that roll.
    pub gauge: Option<RollGauge>,
    /// Index of the stat's line in the lore given to [`parse`].
    pub line_index: usize,
}

/// The statistic a shiny item keeps count of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShinyStat {
    /// What it counts, like `Mobs Killed`.
    pub name: String,
    pub count: u64,
    /// How many times the statistic itself was rerolled, if ever.
    pub rerolls: Option<u32>,
}

/// A special ability of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MajorId {
    pub name: String,
    /// Without its icons, on a single line.
    pub description: String,
}

/// What a part of a tooltip is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoreSectionKind {
    /// Emblem, tier and type.
    Header,
    /// Health, damage, attack speed, defences and durability.
    BaseStats,
    Requirements,
    /// Rolled stats, with the shiny statistic and the reroll count above them.
    Identifications,
    MajorIds,
    SetBonus,
    Powders,
    /// Flavour text, crafter's name, page dots, and anything unknown.
    Footer,
}

/// A part of a tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoreSection {
    pub kind: LoreSectionKind,
    /// Indexes of its lines in the lore, without the dividers around them.
    pub lines: Range<usize>,
}

/// A Wynncraft item, as far as its tooltip tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WynnItem {
    /// Name without icons, `Unidentified`/`Shiny` prefix, or reroll, durability and star suffix.
    pub name: String,
    /// Name as given to [`parse`], or the characters of the one given to [`parse_styled`].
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
    pub shiny_stat: Option<ShinyStat>,
    /// The item's own, not those of its set.
    pub major_ids: Vec<MajorId>,
    /// Current and maximum durability, of crafted items and gathering tools.
    pub durability: Option<(u32, u32)>,
    /// The parts of the lore, in order. Empty without dividers, whose font only [`parse_styled`]
    /// sees, and for powders and emerald pouches.
    pub sections: Vec<LoreSection>,
}

impl WynnItem {
    /// The average roll as the server's gauges show it, as a percentage, for items the API has no
    /// ranges for. `None` if no stat has a gauge.
    pub fn estimated_roll(&self) -> Option<f32> {
        let gauges = self.stats.iter().filter_map(|stat| stat.gauge);
        let (sum, count) = gauges.fold((0.0, 0_u16), |(sum, count), gauge| {
            (sum + gauge.percent(), count + 1)
        });
        (count > 0).then(|| sum / f32::from(count))
    }
}

/// Reads an item from its display name and lore, or `None` if nothing marks it as Wynncraft's.
pub fn parse<S: AsRef<str>>(raw_name: &str, lore: &[S]) -> Option<WynnItem> {
    let name = parse_name(raw_name, raw_name.contains(UNIDENTIFIED_GLYPH));
    let tint = NameTint {
        rarity: name_rarity(raw_name),
        ingredient: raw_name.contains(INGREDIENT_COLOR),
        material: raw_name.contains(MATERIAL_COLOR),
    };
    build(raw_name, name, tint, || {
        let lore = lore.iter().map(|line| line.as_ref());
        LoreFacts::read(lore.map(StyledText::from_legacy))
    })
}

/// Like [`parse`], from text that kept its colours and fonts.
pub fn parse_styled(name: &StyledText, lore: &[StyledText]) -> Option<WynnItem> {
    let raw_name = name.plain();
    let shown = without_emblem(name);
    let parsed = parse_name(&shown.plain(), shown.plain().contains(UNIDENTIFIED_GLYPH));
    let has_color = |rgb| shown.parts().iter().any(|p| p.style.color == Some(rgb));
    let tint = NameTint {
        rarity: text_color(&shown).and_then(Rarity::from_rgb),
        ingredient: has_color(INGREDIENT_RGB),
        material: has_color(MATERIAL_RGB),
    };
    build(&raw_name, parsed, tint, || {
        LoreFacts::read(lore.iter().map(without_emblem))
    })
}

/// What the colours of a name tell.
struct NameTint {
    rarity: Option<Rarity>,
    ingredient: bool,
    material: bool,
}

fn build(
    raw_name: &str,
    mut name: ParsedName,
    tint: NameTint,
    read_lore: impl FnOnce() -> LoreFacts,
) -> Option<WynnItem> {
    if let Some(kind) = powder_kind(&name.text).or_else(|| emerald_pouch_kind(&name.text)) {
        return Some(simple_item(raw_name, name.text, kind));
    }

    let facts = read_lore();
    let color = tint.rarity;
    let profession_item = if facts.ingredient || tint.ingredient {
        Some(ItemKind::Ingredient)
    } else if facts.material || tint.material {
        Some(ItemKind::Unknown)
    } else {
        None
    };
    if let Some(kind) = profession_item {
        return Some(WynnItem {
            combat_level: facts.combat_level,
            stats: facts.stats,
            sections: facts.sections,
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
        shiny_stat: facts.shiny_stat,
        major_ids: facts.major_ids,
        durability: facts.durability,
        sections: facts.sections,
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
        shiny_stat: None,
        major_ids: Vec::new(),
        durability: None,
        sections: Vec::new(),
    }
}

fn without_emblem(text: &StyledText) -> StyledText {
    let mut out = StyledText::default();
    for part in text.parts() {
        let font = part.style.font.as_deref();
        let is_emblem = font.is_some_and(|font| {
            let font = font.strip_prefix("minecraft:").unwrap_or(font);
            EMBLEM_FONTS.contains(&font)
        });
        if !is_emblem {
            out.push(&part.text, &part.style);
        }
    }
    out
}

/// The colour of the first letter or digit.
fn text_color(text: &StyledText) -> Option<u32> {
    let mut parts = text.parts().iter();
    let first = parts.find(|part| part.text.contains(char::is_alphanumeric))?;
    first.style.color
}

struct ParsedName {
    text: String,
    unidentified: bool,
    rerolls: Option<u32>,
}

fn parse_name(raw: &str, mut unidentified: bool) -> ParsedName {
    let cleaned = clean(raw);
    // Icons drawn with ordinary symbols, as in "⬡ Warp" and "✤ Earth Powder VI".
    let mut text =
        cleaned.trim_start_matches(|c: char| !c.is_ascii() && !c.is_alphanumeric() || c == ' ');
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
pub(crate) fn parse_tier(text: &str) -> Option<u8> {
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
    shiny_stat: Option<ShinyStat>,
    major_ids: Vec<MajorId>,
    durability: Option<(u32, u32)>,
    sections: Vec<LoreSection>,
}

impl LoreFacts {
    fn read(lore: impl Iterator<Item = StyledText>) -> Self {
        let mut facts = Self::default();
        let mut has_banners = false;
        // A set's bonuses look like the item's own stats.
        let mut in_set_bonus = false;
        // Whether the last line belongs to a major ID, whose text may go on.
        let mut in_major_id = false;
        let mut sections = SectionReader::default();

        for (line_index, styled) in lore.enumerate() {
            let raw = styled.plain();
            let line = clean(&raw);
            let was_in_major_id = std::mem::take(&mut in_major_id);
            if line.is_empty() && styled.has_font(DIVIDER_FONT) {
                in_set_bonus = false;
                sections.divide(line_index);
                continue;
            }
            let banners = decode_banners(&raw);
            if !banners.is_empty() {
                has_banners = true;
                in_set_bonus = banners[0] == "SET" && parse_fraction::<u8>(&line).is_some();
                sections.mark(facts.read_banners(&banners, &raw, &line));
                continue;
            }
            if raw.contains(SHINY_GLYPH) {
                facts.read_shiny(&raw, None);
                sections.mark(LoreSectionKind::Identifications);
                continue;
            }
            if line.is_empty() {
                // Only the all-text layout ends the bonuses with a blank line.
                in_set_bonus &= has_banners;
                sections.skip();
                continue;
            }
            if line.starts_with("Set Bonus") {
                in_set_bonus = true;
                sections.mark(LoreSectionKind::SetBonus);
                continue;
            }
            if let Some(major_id) = split_major_id(&styled, &raw) {
                in_major_id = true;
                if in_set_bonus {
                    sections.skip();
                } else {
                    facts.major_ids.push(major_id);
                    sections.mark(LoreSectionKind::MajorIds);
                }
                continue;
            }
            let color = text_color(&styled);
            // Only colours tell the text of a major ID from a stat.
            if was_in_major_id && color.is_some_and(|rgb| rgb != WHITE_RGB) {
                in_major_id = true;
                facts.continue_major_id(&line, in_set_bonus);
                sections.skip();
                continue;
            }
            facts.durability = facts.durability.or_else(|| parse_durability(&line));
            if let Some(kind) = facts.read_line(&line) {
                sections.mark(kind);
                continue;
            }
            if in_set_bonus {
                in_major_id = was_in_major_id;
                sections.skip();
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
                    gauge: RollGauge::read(&styled),
                    line_index,
                });
                sections.mark(LoreSectionKind::Identifications);
            } else if was_in_major_id && color.is_none() {
                in_major_id = true;
                facts.continue_major_id(&line, in_set_bonus);
                sections.skip();
            } else if is_requirement(&raw) {
                sections.mark(LoreSectionKind::Requirements);
            } else if color == Some(DARK_GRAY_RGB) {
                sections.mark(LoreSectionKind::Footer);
            } else {
                sections.mark_unknown();
            }
        }
        facts.sections = sections.finish();
        facts
    }

    /// Returns the section the banners are in.
    fn read_banners(&mut self, banners: &[String], raw: &str, line: &str) -> LoreSectionKind {
        if raw.contains(SHINY_GLYPH) {
            // Its banner counts the rerolls of the tracked statistic, not of the item.
            self.read_shiny(raw, banners[0].parse().ok());
        } else if let Some(rarity) = Rarity::from_str_insensitive(&banners[0])
            // The banner of an item's set starts with "SET" too, but counts the equipped pieces.
            && parse_fraction::<u8>(line).is_none()
        {
            if self.rarity.is_none() {
                self.rarity = Some(rarity);
                self.crafted |= rarity == Rarity::Crafted;
                self.kind = banners[1..].iter().find_map(|text| kind_from_type(text));
            }
            return LoreSectionKind::Header;
        } else if banners[0] == "SET" {
            return LoreSectionKind::SetBonus;
        } else if matches!(banners[0].as_str(), "POWDER SOCKETS" | "POWDER SLOTS") {
            self.powder_slots = self.powder_slots.or_else(|| parse_fraction(line));
            return LoreSectionKind::Powders;
        } else if self.rerolls.is_none() {
            self.rerolls = banners[0].parse().ok();
        }
        LoreSectionKind::Identifications
    }

    /// Reads a shiny item's `Mobs Killed … 12,458`, less the icon and the banner around it.
    fn read_shiny(&mut self, raw: &str, rerolls: Option<u32>) {
        self.shiny = true;
        let text = raw.split_once(SHINY_GLYPH).map_or(raw, |(_, text)| text);
        let text = clean(text.split('\u{E060}').next().unwrap_or(text));
        if self.shiny_stat.is_none()
            && let Some((name, count)) = text.rsplit_once(' ')
            && let Ok(count) = count.replace(',', "").parse()
        {
            self.shiny_stat = Some(ShinyStat {
                name: name.trim_end_matches(':').to_owned(),
                count,
                rerolls,
            });
        }
    }

    /// Adds a line to the text of the last major ID, unless it is one of the item's set.
    fn continue_major_id(&mut self, line: &str, in_set_bonus: bool) {
        if !in_set_bonus && let Some(major_id) = self.major_ids.last_mut() {
            if !major_id.description.is_empty() {
                major_id.description.push(' ');
            }
            major_id.description.push_str(line);
        }
    }

    /// Reads a line of text that isn't a stat, and returns its section if it was recognised.
    fn read_line(&mut self, line: &str) -> Option<LoreSectionKind> {
        // Requirements start with a "✔" or "✖".
        let line = line.trim_start_matches(|c: char| !c.is_ascii() || c == ' ');
        if let Some((rarity, kind, rerolls)) = parse_tier_line(line) {
            self.rarity = self.rarity.or(Some(rarity));
            self.crafted |= rarity == Rarity::Crafted;
            self.kind = self.kind.take().or(kind);
            self.rerolls = self.rerolls.or(rerolls);
            Some(LoreSectionKind::Header)
        } else if let Some(level) = parse_combat_level(line) {
            self.combat_level = Some(level);
            Some(LoreSectionKind::Requirements)
        } else if let Some(class) = line
            .strip_prefix("Class Req: ")
            .or_else(|| line.strip_prefix("Class Type "))
        {
            self.class_req = Some(class.to_owned());
            Some(LoreSectionKind::Requirements)
        } else if let Some(speed) = parse_attack_speed(line) {
            self.attack_speed = Some(speed);
            Some(LoreSectionKind::BaseStats)
        } else if let Some(slots) = parse_powder_slots(line) {
            self.powder_slots = Some(slots);
            Some(LoreSectionKind::Powders)
        } else if line == "Crafting Ingredient" {
            self.ingredient = true;
            Some(LoreSectionKind::Header)
        } else if line == "Crafting Material" {
            self.material = true;
            Some(LoreSectionKind::Header)
        } else if line.starts_with("Crafted by ") {
            self.crafted = true;
            Some(LoreSectionKind::Footer)
        } else if line.contains("Item Identifier") || line.contains("powers have been sealed") {
            self.sealed = true;
            Some(LoreSectionKind::Footer)
        } else {
            None
        }
    }
}

/// Collects the sections of a tooltip, from what each line turns out to be.
#[derive(Default)]
struct SectionReader {
    done: Vec<LoreSection>,
    /// Whether a divider was found.
    divided: bool,
    /// Where the current block, the lines between two dividers, starts.
    block_start: usize,
    /// The sections of the block, by the line they start at. Whatever comes before the first is
    /// part of it.
    block: Vec<(usize, LoreSectionKind)>,
    next_line: usize,
}

impl SectionReader {
    /// The next line is in a section of this kind.
    fn mark(&mut self, kind: LoreSectionKind) {
        if self.block.last().is_none_or(|&(_, last)| last != kind) {
            self.block.push((self.next_line, kind));
        }
        self.next_line += 1;
    }

    /// The next line is in the same section as the one before it.
    fn skip(&mut self) {
        self.next_line += 1;
    }

    /// The next line has text of its own, but nothing known.
    fn mark_unknown(&mut self) {
        let after_header = self
            .block
            .last()
            .is_some_and(|&(_, last)| last == LoreSectionKind::Header);
        // Base stats are the lines under the header that aren't read, such as damage.
        if after_header && !self.divided {
            self.mark(LoreSectionKind::BaseStats);
        } else {
            self.skip();
        }
    }

    /// The next line is a divider.
    fn divide(&mut self, line_index: usize) {
        self.end_block(line_index);
        self.divided = true;
        self.next_line = line_index + 1;
        self.block_start = self.next_line;
    }

    fn end_block(&mut self, end: usize) {
        let mut starts = std::mem::take(&mut self.block);
        if self.block_start == end {
            return;
        }
        match starts.first_mut() {
            Some((start, _)) => *start = self.block_start,
            None if self.divided => starts.push((self.block_start, LoreSectionKind::Footer)),
            None => starts.push((self.block_start, LoreSectionKind::Header)),
        }
        let ends: Vec<usize> = starts.iter().skip(1).map(|&(start, _)| start).collect();
        self.done
            .extend(starts.into_iter().zip(ends.into_iter().chain([end])).map(
                |((start, kind), end)| LoreSection {
                    kind,
                    lines: start..end,
                },
            ));
    }

    fn finish(mut self) -> Vec<LoreSection> {
        if !self.divided {
            return Vec::new();
        }
        self.end_block(self.next_line);
        self.done
    }
}

/// Reads the first line of a major ID: an icon, its name, a colon, and maybe some of its text.
fn split_major_id(line: &StyledText, raw: &str) -> Option<MajorId> {
    let (before, after) = raw.split_once(MAJOR_ID_ICON).or_else(|| {
        let icon = &line.parts_with_font(MAJOR_ID_FONT).next()?.text;
        raw.split_once(icon.as_str())
    })?;
    if !before.chars().all(|c| is_font_glyph(c) || c == ' ') {
        return None;
    }
    let text = clean(after);
    let (name, description) = text.split_once(':')?;
    name.starts_with(char::is_alphabetic).then(|| MajorId {
        name: name.to_owned(),
        description: description.trim_start().to_owned(),
    })
}

/// Whether a line has the glyphs of a requirement: a met or unmet mark, or five skills whose mark
/// is another when nothing is required.
fn is_requirement(raw: &str) -> bool {
    raw.contains("\u{E006}\u{CFFFF}")
        || raw.contains("\u{E007}\u{CFFFF}")
        || raw.matches("\u{E005}\u{CFFFF}").count() == 5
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

/// Reads `Durability 163/194`, and the `[174/190 Durability]` after an all-text tier.
fn parse_durability(line: &str) -> Option<(u32, u32)> {
    let fraction = line.strip_prefix("Durability ").or_else(|| {
        let (_, inside) = split_bracket_suffix(line)?;
        inside.strip_suffix(" Durability")
    })?;
    parse_fraction(fraction)
}

fn parse_fraction<T: FromStr>(text: &str) -> Option<(T, T)> {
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
    use crate::core::styled_text::PartStyle;
    use crate::core::text_strip::{live_dump, strip_codes};

    const NO_LORE: [&str; 0] = [];

    fn stat(name: &str, value: i32, unit: StatUnit, stars: u8, line: usize) -> IdentifiedStat {
        IdentifiedStat {
            name: name.to_owned(),
            value,
            unit,
            stars,
            gauge: None,
            line_index: line,
        }
    }

    fn gauged(mut stat: IdentifiedStat, stage: u8) -> IdentifiedStat {
        stat.gauge = Some(RollGauge {
            stage,
            perfect: false,
        });
        stat
    }

    /// A line in one font.
    fn in_font(font: &str, text: &str) -> StyledText {
        let style = PartStyle {
            font: Some(font.to_owned()),
            ..PartStyle::default()
        };
        let mut out = StyledText::default();
        out.push_legacy(text, &style);
        out
    }

    fn divider() -> StyledText {
        in_font("minecraft:tooltip/divider", "\u{E000}")
    }

    fn styled<S: AsRef<str>>(lines: &[S]) -> Vec<StyledText> {
        let lines = lines.iter();
        lines
            .map(|line| StyledText::from_legacy(line.as_ref()))
            .collect()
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
                gauged(stat("Life Steal", 535, StatUnit::Per3s, 0, 8), 26),
                gauged(stat("Health", 2730, StatUnit::Raw, 0, 9), 21),
                gauged(stat("Fire Damage", -28, StatUnit::Percent, 0, 10), 27),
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
            .zip([
                None,
                Some(6),
                Some(19),
                Some(22),
                Some(24),
                Some(29),
                Some(7),
                Some(12),
            ])
            .map(|((line, (name, value, unit)), stage)| {
                let stat = stat(name, value, unit, 0, line);
                stage.map_or(stat.clone(), |stage| gauged(stat, stage))
            })
            .collect();
        assert_eq!(item.stats, expected);
        // 119 of the 7 gauges' 252 stages.
        let estimate = item.estimated_roll().unwrap();
        assert!((estimate - 47.222).abs() < 0.01, "{estimate}");
        assert_eq!(item.sections, []);
    }

    /// A shiny spear on its stats page, with every section that page can have.
    fn styled_spear_lore() -> Vec<StyledText> {
        let line = StyledText::from_legacy;
        let mut emblem = in_font("minecraft:tooltip/emblem/frame", "\u{E060}");
        let sprite = in_font("minecraft:tooltip/emblem/sprite", "\u{E008}");
        emblem.push("\u{E008}", &sprite.parts()[0].style);
        let mut major = in_font(
            "minecraft:tooltip/identification/major",
            "§#f2c2c2ff\u{E000}",
        );
        major.push_legacy(
            "§#f2c2c2ff\u{D0002}Entropy: §7Meteor's speed is",
            &PartStyle::default(),
        );
        vec![
            emblem,
            line(&format!(
                "§f\u{D0026}§5{}{}",
                banner("MYTHIC"),
                banner("SPEAR")
            )),
            line(""),
            line("§f\u{E007}§7 Very Fast §8(3.1 hits/s)"),
            line("§f\u{D0002}\u{CFFFF}\u{E005}\u{CFFFF} §730-60§f \u{E004}\u{CFFFF} §7125-145"),
            divider(),
            line(&format!(
                "§f{}",
                "\u{D0008}\u{E005}\u{CFFFF}\u{D0003}§80§f".repeat(5)
            )),
            line("§f\u{E006}\u{CFFFF} Quest\u{CFFDC}\u{D003F}§7The Qira Hive §8(Lv. 80)"),
            line("§f\u{E006}\u{CFFFF} Combat Level\u{CFFBB}\u{D0096}§798"),
            divider(),
            line(&format!(
                "§f\u{E04F}\u{CFFFF}§#e0b3e6ff Mobs Killed\u{CFFC4}\u{D0075}§f12,458§#e0b3e6ff {}",
                banner("3")
            )),
            divider(),
            line(&format!(
                "§f\u{D008F}§#c2f2f2ff{}§f\u{CFFF6}\u{F005}",
                banner("12")
            )),
            line(
                "§fDefence\u{CFFDD}\u{D0073}§#acfac6ff+40§f §8\u{E023}\u{CFFF7}§#00f000ff\u{E023}",
            ),
            line("§fHeal Cost\u{CFFD7}\u{D0078}§#faacacff+4§f §8\u{E023}\u{CFFF7}\u{D0009}"),
            line(""),
            major,
            line("§6+50%§7 and gives you Walk Speed §6+20%"),
            line("§fAgility\u{CFFE6}\u{D0095}§#acfac6ff+2"),
            divider(),
            in_font(
                "minecraft:tooltip/page",
                "§#ffea80ff\u{E000}\u{D0004}\u{E000}",
            ),
        ]
    }

    #[test]
    fn styled_item() {
        let name = StyledText::from_legacy("\u{CF000}§5Shiny Hero\u{CF000}");
        let item = parse_styled(&name, &styled_spear_lore()).unwrap();
        assert_eq!(item.name, "Hero");
        assert_eq!(item.raw_name, "\u{CF000}Shiny Hero\u{CF000}");
        assert_eq!(item.rarity, Rarity::Mythic);
        assert_eq!(item.kind, ItemKind::Weapon);
        assert_eq!(item.rerolls, Some(12));
        assert_eq!(item.combat_level, Some(98));
        assert_eq!(item.attack_speed, Some(AttackSpeed::VeryFast));
        assert!(item.shiny);
        assert_eq!(
            item.shiny_stat,
            Some(ShinyStat {
                name: "Mobs Killed".to_owned(),
                count: 12458,
                rerolls: Some(3),
            })
        );
        assert_eq!(
            item.major_ids,
            [MajorId {
                name: "Entropy".to_owned(),
                description: "Meteor's speed is +50% and gives you Walk Speed +20%".to_owned(),
            }]
        );
        let mut perfect = gauged(stat("Defence", 40, StatUnit::Raw, 0, 13), 36);
        perfect.gauge.as_mut().unwrap().perfect = true;
        assert_eq!(
            item.stats,
            [
                perfect,
                gauged(stat("Heal Cost", 4, StatUnit::Raw, 0, 14), 0),
                stat("Agility", 2, StatUnit::Raw, 0, 18),
            ]
        );
        assert_eq!(item.estimated_roll(), Some(50.0));
    }

    #[test]
    fn dividers_split_the_lore_into_sections() {
        use LoreSectionKind::*;
        let item = parse_styled(&StyledText::from_plain("Hero"), &styled_spear_lore()).unwrap();
        let sections: Vec<_> = item
            .sections
            .into_iter()
            .map(|section| (section.kind, section.lines))
            .collect();
        assert_eq!(
            sections,
            [
                (Header, 0..3),
                (BaseStats, 3..5),
                (Requirements, 6..9),
                (Identifications, 10..11),
                (Identifications, 12..16),
                (MajorIds, 16..18),
                (Identifications, 18..19),
                (Footer, 20..21),
            ]
        );
    }

    #[test]
    fn sections_of_the_other_pages() {
        use LoreSectionKind::*;
        let mut lore = styled(&[
            format!("§b{}{}", banner("LEGENDARY"), banner("HELMET")),
            "§f\u{D0002}§#cff9f9ff+5,135§f Health".to_owned(),
            "§8\u{E023}\u{CFFF7}§#aed4d4ff\u{E01B}§7 Durability 163/194".to_owned(),
        ]);
        lore.extend([divider(), divider()]);
        lore.extend(styled(&[
            format!("§b{}{}\u{CFFC9}§72/8", banner("SET"), banner("MORPH")),
            "§fXP Bonus\u{CFFD5}\u{D0061}§#acfac6ff+10%".to_owned(),
            "§#f2c2c2ff\u{E000}\u{D0002}Magnet: §7Pulls items".to_owned(),
            "§7dropped by mobs".to_owned(),
        ]));
        lore.push(divider());
        lore.extend(styled(&[
            format!("§b{}§f\u{D007E}§71/3", banner("POWDER SOCKETS")),
            "§f\u{E002}\u{CFFFF} §eThunder IV\u{D000A}".to_owned(),
        ]));
        lore.push(divider());
        lore.extend(styled(&["§f\u{D0031}§8§oAn old hat"]));

        let item = parse_styled(&StyledText::from_legacy("§bMorph-Ruby"), &lore).unwrap();
        // The set's bonus and major ID aren't the item's.
        assert_eq!(item.stats, []);
        assert_eq!(item.major_ids, []);
        assert_eq!(item.powder_slots, Some((1, 3)));
        assert_eq!(item.durability, Some((163, 194)));
        assert_eq!(item.estimated_roll(), None);
        let sections: Vec<_> = item
            .sections
            .into_iter()
            .map(|section| (section.kind, section.lines))
            .collect();
        assert_eq!(
            sections,
            [
                (Header, 0..1),
                (BaseStats, 1..3),
                (SetBonus, 5..9),
                (Powders, 10..12),
                (Footer, 13..14),
            ]
        );
    }

    #[test]
    fn a_divider_ends_the_set_bonus() {
        let mut lore = styled(&[
            format!("§b{}§72/8", banner("SET")),
            "§fXP Bonus §#acfac6ff+10%".to_owned(),
        ]);
        lore.push(divider());
        lore.extend(styled(&["§fWalk Speed §#acfac6ff+9%", "Rare Ring"]));
        let item = parse_styled(&StyledText::from_plain("Ring"), &lore).unwrap();
        assert_eq!(item.stats, [stat("Walk Speed", 9, StatUnit::Percent, 0, 3)]);
    }

    #[test]
    fn the_emblem_is_not_the_unidentified_mark() {
        let mut name = in_font("minecraft:tooltip/emblem/sprite", "§#00eb1cff\u{E008}");
        name.push_legacy("\u{D0005}§cHero", &PartStyle::default());
        let lore = styled(&["§cFabled Spear"]);
        let item = parse_styled(&name, &lore).unwrap();
        assert!(item.identified);
        assert_eq!(item.name, "Hero");

        let name = StyledText::from_legacy("\u{CF000}§f\u{E008}\u{D0002}§cHero\u{CF000}");
        let item = parse_styled(&name, &lore).unwrap();
        assert_eq!(item.kind, ItemKind::Unidentified);
        assert_eq!(item.rarity, Rarity::Fabled);
    }

    #[test]
    fn styled_name_colors() {
        for rarity in Rarity::ALL {
            let code = "fedbc5a3"
                .chars()
                .find(|&code| Rarity::from_color_code(code) == Some(rarity))
                .unwrap();
            let name = StyledText::from_legacy(&format!("§{code}Oak Bow"));
            let item = parse_styled(&name, &[]).unwrap();
            assert_eq!(item.rarity, rarity);
        }
        let kind = |name: &str| parse_styled(&StyledText::from_legacy(name), &[]).map(|i| i.kind);
        assert_eq!(kind("§#20aa20ffWorm Sign"), Some(ItemKind::Ingredient));
        assert_eq!(kind("§#3cb0e6ffOak Plank"), Some(ItemKind::Unknown));
        assert_eq!(kind("§#123456ffOak Bow"), None);
        assert_eq!(kind("Oak Bow"), None);
    }

    #[test]
    fn styled_powders_and_pouches() {
        let kind = |name: &str| {
            let item = parse_styled(&StyledText::from_legacy(name), &[]).unwrap();
            item.kind
        };
        for (name, tier) in [
            ("§e✦ Thunder Powder IV", 4),
            ("§e\u{E002} Thunder Powder I", 1),
        ] {
            let element = "Thunder".to_owned();
            assert_eq!(kind(name), ItemKind::Powder { tier, element });
        }
        for (name, tier) in [
            ("§aEmerald Pouch §2[Tier 10]", 10),
            ("Emerald Pouch [Tier IV]", 4),
        ] {
            assert_eq!(kind(name), ItemKind::EmeraldPouch { tier });
        }
    }

    #[test]
    fn styled_and_plain_lore_agree() {
        let name = "§5Warp";
        let lore = glyph_wand_lore();
        let mut plain = parse(name, &lore).unwrap();
        let item = parse_styled(&StyledText::from_legacy(name), &styled(&lore)).unwrap();
        plain.raw_name = "Warp".to_owned();
        assert_eq!(item, plain);
        assert_eq!(item.shiny_stat.unwrap().rerolls, Some(1));

        let vanilla = styled(&["Sharpness V", " 7 Attack Damage"]);
        let sword = StyledText::from_plain("Netherite Sword");
        assert_eq!(parse_styled(&sword, &vanilla), None);
    }

    #[test]
    fn gauges() {
        let read = |text: &str| RollGauge::read(&StyledText::from_legacy(text));
        let stage = |text: &str| read(text).map(|gauge| gauge.stage);
        assert_eq!(stage("+1 \u{E023}\u{CFFF7}\u{D0009}"), Some(0));
        assert_eq!(stage("+1 \u{E023}\u{CFFF7}\u{E000}"), Some(1));
        assert_eq!(stage("+1 \u{E023}\u{CFFF7}\u{E005}"), Some(6));
        assert_eq!(stage("+1 \u{E023}\u{CFFF7}\u{F005}"), Some(6));
        assert_eq!(stage("+1 \u{E023}\u{CFFF7}\u{E023}"), Some(36));
        // The digit 3 of a banner, a stat that doesn't roll, and anything cut short.
        for text in [
            "\u{E023}\u{D0002}\u{E005}",
            "+1 \u{CFFFC}",
            "+1 \u{E023}\u{CFFF7}",
            "+1 \u{E023}\u{CFFF7}\u{E024}",
            "",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
        let full = read("§8\u{E023}\u{CFFF7}§#55fefeff\u{E023}").unwrap();
        assert!(!full.perfect);
        assert!((full.percent() - 100.0).abs() < f32::EPSILON);
        assert!(
            read("§8\u{E023}\u{CFFF7}§#00f000ff\u{E023}")
                .unwrap()
                .perfect
        );
    }

    #[test]
    fn durability() {
        let read = |line: &str| {
            parse("§3Pike", &["§3Crafted Spear", line])
                .unwrap()
                .durability
        };
        assert_eq!(
            read("§8\u{E023}\u{CFFF7}§#aed4d4ff\u{E01D}§7 Durability 297/328"),
            Some((297, 328))
        );
        assert_eq!(
            read("§3Crafted Spear§8 [174/190 Durability]"),
            Some((174, 190))
        );
        assert_eq!(read("§7Durability is low"), None);
        assert_eq!(read("§73/3 Charges"), None);
    }

    #[test]
    fn major_id_icon_in_its_font() {
        let mut line = in_font("minecraft:tooltip/identification/major", "\u{E001}");
        line.push_legacy("§#c2f2f2ff Magnet: §7Pulls items", &PartStyle::default());
        let lore = [StyledText::from_plain("Rare Ring"), line];
        let item = parse_styled(&StyledText::from_plain("Thing"), &lore).unwrap();
        assert_eq!(item.major_ids[0].name, "Magnet");
        assert_eq!(item.major_ids[0].description, "Pulls items");
    }

    #[test]
    fn major_ids() {
        let read = |lore: &[&str]| {
            let lore: Vec<&str> = ["§cFabled Ring"].iter().chain(lore).copied().collect();
            parse("Thing", &lore).unwrap()
        };
        let item = read(&[
            "§#f2c2c2ff\u{E000}\u{D0002}Uncertainty Principle: ",
            "§c\u{E002}-60%§7.",
            "§#00f000ffall elements§7.",
            "",
            "§7Not a part of it",
        ]);
        assert_eq!(item.major_ids.len(), 1);
        assert_eq!(item.major_ids[0].name, "Uncertainty Principle");
        assert_eq!(item.major_ids[0].description, "-60%. all elements.");

        // Without colours, the text goes on until a blank line or a stat.
        let item = read(&[
            "\u{E000}\u{D0002}Magnet: Pulls items",
            "dropped by mobs",
            "Walk Speed +9%",
        ]);
        assert_eq!(item.major_ids[0].description, "Pulls items dropped by mobs");
        assert_eq!(item.stats.len(), 1);

        for line in ["\u{E000}\u{D0002}Missing colon", "Entropy: §7Description"] {
            assert_eq!(read(&[line]).major_ids, [], "{line}");
        }
    }
}
