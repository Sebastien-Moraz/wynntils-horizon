//! What changes when a candidate item replaces the equipped one.
//!
//! Every delta is the candidate's value minus the equipped one's, and says whether that is good:
//! for spell costs and level requirements, less is better.

use crate::core::items::{IdentifiedStat, ItemKind, StatUnit, WynnItem};
use crate::core::rolls::{ItemDatabase, ItemSpec, StatRange, overall_roll, stat_roll};

/// Where an item is worn or held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EquipSlot {
    Weapon,
    Helmet,
    Chestplate,
    Leggings,
    Boots,
    Ring,
    Bracelet,
    Necklace,
}

impl EquipSlot {
    /// The slot `item` goes in, or `None` if it isn't equipment or nothing tells which one.
    ///
    /// [`WynnItem`] doesn't keep the item type written on the tooltip, so armour and accessories
    /// are only placed when their name ends with it, as in `Leather Boots`.
    pub fn infer(item: &WynnItem) -> Option<Self> {
        let named = item.name.rsplit(' ').next().and_then(Self::from_type_word);
        let has_weapon_facts = item.attack_speed.is_some() || item.class_req.is_some();
        match item.kind {
            ItemKind::Weapon => Some(Self::Weapon),
            ItemKind::Armour => named.filter(|slot| slot.is_armour()),
            ItemKind::Accessory => named.filter(|slot| slot.is_accessory()),
            // Their kind says nothing about the slot.
            ItemKind::Crafted | ItemKind::Unidentified => {
                if has_weapon_facts {
                    Some(Self::Weapon)
                } else {
                    named
                }
            }
            ItemKind::Ingredient
            | ItemKind::Powder { .. }
            | ItemKind::Tome
            | ItemKind::Charm
            | ItemKind::EmeraldPouch { .. }
            | ItemKind::Unknown => None,
        }
    }

    fn from_type_word(word: &str) -> Option<Self> {
        Some(match word.to_ascii_lowercase().as_str() {
            "wand" | "spear" | "bow" | "dagger" | "relik" => Self::Weapon,
            "helmet" => Self::Helmet,
            "chestplate" => Self::Chestplate,
            "leggings" => Self::Leggings,
            "boots" => Self::Boots,
            "ring" => Self::Ring,
            "bracelet" => Self::Bracelet,
            "necklace" => Self::Necklace,
            _ => return None,
        })
    }

    fn is_armour(self) -> bool {
        matches!(
            self,
            Self::Helmet | Self::Chestplate | Self::Leggings | Self::Boots
        )
    }

    fn is_accessory(self) -> bool {
        matches!(self, Self::Ring | Self::Bracelet | Self::Necklace)
    }
}

/// Whether a change favours the candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trend {
    Upgrade,
    Downgrade,
    Unchanged,
}

impl Trend {
    fn of(delta: i32, lower_is_better: bool) -> Self {
        match delta.signum() {
            0 => Self::Unchanged,
            sign if (sign < 0) == lower_is_better => Self::Upgrade,
            _ => Self::Downgrade,
        }
    }

    /// The legacy formatting code of this trend's colour.
    pub fn color_code(self) -> &'static str {
        match self {
            Self::Upgrade => "§a",
            Self::Downgrade => "§c",
            Self::Unchanged => "§7",
        }
    }

    /// The same colour as [`Self::color_code`], opaque.
    pub fn argb(self) -> u32 {
        match self {
            Self::Upgrade => 0xFF55_FF55,
            Self::Downgrade => 0xFFFF_5555,
            Self::Unchanged => 0xFFAA_AAAA,
        }
    }
}

/// Which of the two items have a stat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatPresence {
    Both { candidate: i32, equipped: i32 },
    CandidateOnly(i32),
    EquippedOnly(i32),
}

/// How one stat changes. A stat an item lacks counts as zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatDelta {
    pub name: String,
    /// A percentage and a raw amount of the same name are different stats.
    pub unit: StatUnit,
    pub presence: StatPresence,
    pub delta: i32,
    pub trend: Trend,
}

/// How a number other than a stat changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntDelta {
    pub candidate: i32,
    pub equipped: i32,
    pub delta: i32,
    pub trend: Trend,
}

impl IntDelta {
    fn new(candidate: i32, equipped: i32, lower_is_better: bool) -> Self {
        let delta = candidate.saturating_sub(equipped);
        Self {
            candidate,
            equipped,
            delta,
            trend: Trend::of(delta, lower_is_better),
        }
    }
}

/// How the overall roll changes, in percentage points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RollDelta {
    pub candidate: f32,
    pub equipped: f32,
    pub delta: f32,
    pub trend: Trend,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemComparison {
    pub candidate_slot: Option<EquipSlot>,
    pub equipped_slot: Option<EquipSlot>,
    /// The candidate's stats in its tooltip's order, then those only the equipped item has.
    pub stats: Vec<StatDelta>,
    /// `None` unless the database can rate both items.
    pub overall_roll: Option<RollDelta>,
    /// `None` unless both items state a combat level.
    pub level: Option<IntDelta>,
    /// Total powder slots. `None` if neither item has any, or one is unidentified.
    pub powder_slots: Option<IntDelta>,
}

/// Compares `candidate` with `equipped`, whether or not they go in the same slot.
///
/// The stats of an unidentified item are unknown, so none are compared if either one is.
pub fn compare_items(
    candidate: &WynnItem,
    equipped: &WynnItem,
    db: Option<&ItemDatabase>,
) -> ItemComparison {
    let identified = candidate.identified && equipped.identified;
    let spec_of = |item: &WynnItem| db.and_then(|db| db.get(&item.name));
    let candidate_spec = spec_of(candidate);
    let equipped_spec = spec_of(equipped);

    let stats = if identified {
        stat_deltas(candidate, equipped, [candidate_spec, equipped_spec])
    } else {
        Vec::new()
    };

    let rated = |item: &WynnItem, spec: Option<&ItemSpec>| {
        let spec = spec?;
        let rolls: Vec<_> = item
            .stats
            .iter()
            .filter_map(|stat| Some(stat_roll(stat.value, range_of(spec, stat)?)))
            .collect();
        overall_roll(&rolls).map(|(percent, _)| percent)
    };
    let overall_roll = identified
        .then(|| {
            let candidate = rated(candidate, candidate_spec)?;
            let equipped = rated(equipped, equipped_spec)?;
            let delta = candidate - equipped;
            // Smaller differences would show as "+0.0%".
            let trend = if delta.abs() < 0.05 {
                Trend::Unchanged
            } else if delta > 0.0 {
                Trend::Upgrade
            } else {
                Trend::Downgrade
            };
            Some(RollDelta {
                candidate,
                equipped,
                delta,
                trend,
            })
        })
        .flatten();

    let level_of = |item: &WynnItem| item.combat_level.and_then(|l| i32::try_from(l).ok());
    let level = level_of(candidate)
        .zip(level_of(equipped))
        .map(|(candidate, equipped)| IntDelta::new(candidate, equipped, true));

    let has_slots = candidate.powder_slots.is_some() || equipped.powder_slots.is_some();
    let total = |item: &WynnItem| item.powder_slots.map_or(0, |(_, total)| i32::from(total));
    let powder_slots =
        (identified && has_slots).then(|| IntDelta::new(total(candidate), total(equipped), false));

    ItemComparison {
        candidate_slot: EquipSlot::infer(candidate),
        equipped_slot: EquipSlot::infer(equipped),
        stats,
        overall_roll,
        level,
        powder_slots,
    }
}

fn stat_deltas(
    candidate: &WynnItem,
    equipped: &WynnItem,
    specs: [Option<&ItemSpec>; 2],
) -> Vec<StatDelta> {
    let delta_of = |stat: &IdentifiedStat, presence| {
        let (new, old): (i32, i32) = match presence {
            StatPresence::Both {
                candidate,
                equipped,
            } => (candidate, equipped),
            StatPresence::CandidateOnly(value) => (value, 0),
            StatPresence::EquippedOnly(value) => (0, value),
        };
        let delta = new.saturating_sub(old);
        StatDelta {
            name: stat.name.clone(),
            unit: stat.unit,
            presence,
            delta,
            trend: Trend::of(delta, lower_is_better(stat, specs)),
        }
    };

    let mut unmatched: Vec<&IdentifiedStat> = equipped.stats.iter().collect();
    let mut deltas: Vec<StatDelta> = candidate
        .stats
        .iter()
        .map(|stat| {
            let found = unmatched
                .iter()
                .position(|other| other.name == stat.name && other.unit == stat.unit);
            let presence = match found {
                Some(index) => StatPresence::Both {
                    candidate: stat.value,
                    equipped: unmatched.remove(index).value,
                },
                None => StatPresence::CandidateOnly(stat.value),
            };
            delta_of(stat, presence)
        })
        .collect();
    deltas.extend(
        unmatched
            .into_iter()
            .map(|stat| delta_of(stat, StatPresence::EquippedOnly(stat.value))),
    );
    deltas
}

/// The database's range of a stat, which prefixes a raw amount with `Raw` where a percentage of
/// the same name exists.
fn range_of(spec: &ItemSpec, stat: &IdentifiedStat) -> Option<StatRange> {
    let raw = (stat.unit == StatUnit::Raw)
        .then(|| spec.range_for(&format!("Raw {}", stat.name)))
        .flatten();
    raw.or_else(|| spec.range_for(&stat.name))
}

/// A range running downwards, from its worst to its best value, settles it. Without one, only
/// costs are inverted: `1st Spell Cost`, or a spell's name followed by `Cost`.
fn lower_is_better(stat: &IdentifiedStat, specs: [Option<&ItemSpec>; 2]) -> bool {
    specs
        .into_iter()
        .flatten()
        .filter_map(|spec| range_of(spec, stat))
        .find(|range| range.min != range.max)
        .map_or_else(
            || stat.name.ends_with(" Cost"),
            |range| range.min > range.max,
        )
}

/// One line of a comparison, without formatting codes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub text: String,
    /// Gives the line its colour.
    pub trend: Trend,
}

/// The changes to show under a tooltip: the overall roll, level and powder slots, then the stats.
/// What doesn't change is left out.
pub fn format_diff_lines(comparison: &ItemComparison) -> Vec<DiffLine> {
    let line = |text, trend| DiffLine { text, trend };
    let mut lines = Vec::new();

    if let Some(roll) = comparison.overall_roll {
        let text = format!(
            "Overall Roll {:+.1}% ({:.1}% → {:.1}%)",
            roll.delta, roll.equipped, roll.candidate
        );
        lines.push(line(text, roll.trend));
    }
    for (label, change) in [
        ("Combat Level", comparison.level),
        ("Powder Slots", comparison.powder_slots),
    ] {
        if let Some(change) = change {
            let text = format!(
                "{label} {:+} ({} → {})",
                change.delta, change.equipped, change.candidate
            );
            lines.push(line(text, change.trend));
        }
    }
    lines.retain(|line| line.trend != Trend::Unchanged);

    for stat in &comparison.stats {
        if stat.trend == Trend::Unchanged {
            continue;
        }
        let unit = match stat.unit {
            StatUnit::Percent => "%",
            StatUnit::Per3s => "/3s",
            StatUnit::Per4s => "/4s",
            StatUnit::Per5s => "/5s",
            StatUnit::Tier if stat.delta.unsigned_abs() == 1 => " tier",
            StatUnit::Tier => " tiers",
            StatUnit::Raw => "",
        };
        let note = match stat.presence {
            StatPresence::Both { .. } => "",
            StatPresence::CandidateOnly(_) => " (new)",
            StatPresence::EquippedOnly(_) => " (lost)",
        };
        let text = format!("{} {:+}{unit}{note}", stat.name, stat.delta);
        lines.push(line(text, stat.trend));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::items;

    const DATABASE: &str = r#"{
        "Warp": {
            "type": "weapon",
            "identifications": {
                "walkSpeed": { "min": 40, "max": 200 },
                "healthRegen": { "min": -200, "max": -100 },
                "healthRegenRaw": { "min": -800, "max": -400 },
                "raw1stSpellCost": { "min": -10, "max": -30 }
            }
        },
        "Spring": {
            "type": "weapon",
            "identifications": { "walkSpeed": { "min": 10, "max": 30 } }
        }
    }"#;

    fn item(name: &str, lore: &[&str]) -> WynnItem {
        items::parse(name, lore).unwrap()
    }

    fn warp() -> WynnItem {
        item(
            "§5Warp",
            &[
                "§7Combat Lv. Min: 99",
                "§a+160% §7Walk Speed",
                "§c-150% §7Health Regen",
                "§c-500 §7Health Regen",
                "§a-20 §71st Spell Cost",
                "§7[0/3] Powder Slots",
                "§5Mythic Wand",
            ],
        )
    }

    fn spring() -> WynnItem {
        item(
            "§5Spring",
            &[
                "§7Combat Lv. Min: 95",
                "§a+20% §7Walk Speed",
                "§a-25 §71st Spell Cost",
                "§a+10% §7Thorns",
                "§7[2/2] Powder Slots",
                "§5Mythic Wand",
            ],
        )
    }

    fn texts(comparison: &ItemComparison) -> Vec<(String, Trend)> {
        format_diff_lines(comparison)
            .into_iter()
            .map(|line| (line.text, line.trend))
            .collect()
    }

    fn line(text: &str, trend: Trend) -> (String, Trend) {
        (text.to_owned(), trend)
    }

    #[test]
    fn compares_every_kind_of_delta() {
        use Trend::{Downgrade, Upgrade};
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let comparison = compare_items(&warp(), &spring(), Some(&db));

        let roll = comparison.overall_roll.unwrap();
        // Warp: 75, 50, 75 and 50%. Spring: 50%.
        assert!((roll.candidate - 62.5).abs() < 0.001);
        assert!((roll.equipped - 50.0).abs() < 0.001);
        assert_eq!(comparison.level.unwrap().delta, 4);
        assert_eq!(comparison.powder_slots.unwrap().delta, 1);
        assert_eq!(comparison.candidate_slot, Some(EquipSlot::Weapon));
        assert_eq!(
            texts(&comparison),
            [
                line("Overall Roll +12.5% (50.0% → 62.5%)", Upgrade),
                line("Combat Level +4 (95 → 99)", Downgrade),
                line("Powder Slots +1 (2 → 3)", Upgrade),
                line("Walk Speed +140%", Upgrade),
                line("Health Regen -150% (new)", Downgrade),
                line("Health Regen -500 (new)", Downgrade),
                // Costs 5 more than the equipped item's.
                line("1st Spell Cost +5", Downgrade),
                line("Thorns -10% (lost)", Downgrade),
            ]
        );
    }

    #[test]
    fn swapping_the_items_reverses_every_delta() {
        let forward = compare_items(&warp(), &spring(), None);
        let backward = compare_items(&spring(), &warp(), None);
        assert_eq!(forward.stats.len(), backward.stats.len());
        for stat in &forward.stats {
            let mirrored = backward
                .stats
                .iter()
                .find(|other| other.name == stat.name && other.unit == stat.unit)
                .unwrap();
            assert_eq!(mirrored.delta, -stat.delta);
            assert_ne!(mirrored.trend, stat.trend);
        }
    }

    #[test]
    fn costs_are_inverted_without_a_database() {
        let cheap = item("§5A", &["§a-30% §7Meteor Cost", "§5Mythic Wand"]);
        let dear = item("§5B", &["§c+10% §7Meteor Cost", "§5Mythic Wand"]);
        let comparison = compare_items(&cheap, &dear, None);
        assert_eq!(comparison.overall_roll, None);
        assert_eq!(comparison.stats[0].delta, -40);
        assert_eq!(comparison.stats[0].trend, Trend::Upgrade);
        assert_eq!(
            comparison.stats[0].presence,
            StatPresence::Both {
                candidate: -30,
                equipped: 10
            }
        );
    }

    #[test]
    fn identical_items_have_nothing_to_show() {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let comparison = compare_items(&warp(), &warp(), Some(&db));
        assert!(comparison.stats.iter().all(|s| s.trend == Trend::Unchanged));
        assert!(format_diff_lines(&comparison).is_empty());
    }

    #[test]
    fn an_unrated_item_has_no_roll_delta() {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let unknown = item("§5Lament", &["§a+5% §7Walk Speed", "§5Mythic Wand"]);
        let comparison = compare_items(&unknown, &warp(), Some(&db));
        assert_eq!(comparison.overall_roll, None);
        assert_eq!(comparison.level, None);
    }

    #[test]
    fn unidentified_stats_are_not_reported_as_lost() {
        let sealed = item(
            "§5Unidentified Warp",
            &["§7Combat Lv. Min: 99", "§5Mythic Wand"],
        );
        let comparison = compare_items(&sealed, &spring(), None);
        assert!(comparison.stats.is_empty());
        assert_eq!(comparison.powder_slots, None);
        assert_eq!(comparison.level.unwrap().delta, 4);
    }

    #[test]
    fn tiers_are_singular_or_plural() {
        let fast = item("§5A", &["§a+2 tier §7Attack Speed", "§5Mythic Wand"]);
        let slow = item("§5B", &["§a+1 tier §7Attack Speed", "§5Mythic Wand"]);
        let none = item("§5C", &["§5Mythic Wand"]);
        assert_eq!(
            texts(&compare_items(&fast, &slow, None)),
            [line("Attack Speed +1 tier", Trend::Upgrade)]
        );
        assert_eq!(
            texts(&compare_items(&none, &fast, None)),
            [line("Attack Speed -2 tiers (lost)", Trend::Downgrade)]
        );
    }

    #[test]
    fn infers_slots() {
        let slot = |name: &str, kind: ItemKind| {
            let mut item = item("§5Warp", &["§5Mythic Wand"]);
            item.name = name.to_owned();
            item.kind = kind;
            EquipSlot::infer(&item)
        };
        for (name, expected) in [
            ("Leather Helmet", EquipSlot::Helmet),
            ("Leather Chestplate", EquipSlot::Chestplate),
            ("Leather Leggings", EquipSlot::Leggings),
            ("Leather Boots", EquipSlot::Boots),
        ] {
            assert_eq!(slot(name, ItemKind::Armour), Some(expected));
            assert_eq!(slot(name, ItemKind::Accessory), None);
        }
        for (name, expected) in [
            ("Old Ring", EquipSlot::Ring),
            ("Old Bracelet", EquipSlot::Bracelet),
            ("Old Necklace", EquipSlot::Necklace),
        ] {
            assert_eq!(slot(name, ItemKind::Accessory), Some(expected));
            assert_eq!(slot(name, ItemKind::Crafted), Some(expected));
        }
        assert_eq!(slot("Warp", ItemKind::Weapon), Some(EquipSlot::Weapon));
        assert_eq!(slot("Morph-Stardust", ItemKind::Armour), None);
        assert_eq!(slot("Old Ring", ItemKind::Ingredient), None);
    }

    #[test]
    fn weapon_facts_place_a_crafted_item() {
        let crafted = item("§3Stick", &["§7Slow Attack Speed", "§7Crafted by someone"]);
        assert_eq!(crafted.kind, ItemKind::Crafted);
        assert_eq!(EquipSlot::infer(&crafted), Some(EquipSlot::Weapon));
    }
}
