//! Identification ranges from the Wynncraft API's item database, and how good a roll is within
//! its range.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::core::json::{self, JsonValue};

/// The values an identification can roll. `min` is the worst roll and `max` the best, as in the
/// API: `min` is the larger number where lower is better, as for spell costs (`-7` to `-32`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatRange {
    pub min: i32,
    pub max: i32,
}

impl StatRange {
    /// Accepts the API's `{"min": 45, "raw": 150, "max": 195}`, or a bare number for a stat that
    /// doesn't roll.
    fn from_json(value: &JsonValue) -> Option<Self> {
        let int = |value: &JsonValue| i32::try_from(value.as_i64()?).ok();
        if let Some(fixed) = int(value) {
            return Some(Self {
                min: fixed,
                max: fixed,
            });
        }
        Some(Self {
            min: int(value.get("min")?)?,
            max: int(value.get("max")?)?,
        })
    }
}

/// What the API says about one item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemSpec {
    pub name: String,
    /// Lowercase, such as `mythic`. Ingredients and materials have none.
    pub rarity: Option<String>,
    /// Ranges by [`canonical_stat_name`], in the API's order.
    pub identifications: Vec<(String, StatRange)>,
}

impl ItemSpec {
    /// The range of a stat, by its [`canonical_stat_name`].
    pub fn range_for(&self, canonical_stat: &str) -> Option<StatRange> {
        self.identifications
            .iter()
            .find_map(|(name, range)| (name == canonical_stat).then_some(*range))
    }

    fn from_json(name: &str, item: &JsonValue) -> Self {
        let rarity = item.get("rarity").or_else(|| item.get("tier"));
        let identifications = item.get("identifications").and_then(JsonValue::as_object);
        Self {
            name: name.to_owned(),
            rarity: rarity
                .and_then(JsonValue::as_str)
                .map(str::to_lowercase)
                // An ingredient's `tier` is its number of stars.
                .filter(|rarity| !rarity.starts_with("tier_")),
            identifications: identifications
                .unwrap_or_default()
                .iter()
                .filter_map(|(key, value)| {
                    Some((canonical_stat_name(key), StatRange::from_json(value)?))
                })
                .collect(),
        }
    }
}

/// Every item of the API's database, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemDatabase {
    /// Keyed by lowercased item name.
    items: HashMap<String, ItemSpec>,
}

impl ItemDatabase {
    /// Reads an answer of `/v3/item/database`: either the older object of items by name, or the
    /// current array of items with a `displayName`. A page's `results` are read the same way.
    ///
    /// Several items can share a display name, such as `Warp` and its masterwork version. The
    /// name goes to equipment first, then to the item whose `internalName` it is; the others are
    /// found by their `internalName` (`Masterwork Warp`).
    ///
    /// Malformed items and identifications are skipped, but an answer with no item at all, such
    /// as an API error, is refused.
    pub fn from_api_v3_json(json: &str) -> Result<Self, String> {
        let document = json::parse(json)?;
        let root = document.get("results").unwrap_or(&document);
        let (count, mut listings): (_, Vec<_>) = match root {
            JsonValue::Object(members) => (
                members.len(),
                members
                    .iter()
                    .filter_map(|(name, item)| Listing::new(name, item))
                    .collect(),
            ),
            JsonValue::Array(items) => (
                items.len(),
                items
                    .iter()
                    .filter_map(|item| {
                        let name = item.get("displayName").or_else(|| item.get("name"))?;
                        Listing::new(name.as_str()?, item)
                    })
                    .collect(),
            ),
            _ => return Err("the item database is neither an object nor an array".to_owned()),
        };
        if listings.is_empty() && count > 0 {
            return Err("no items in the item database".to_owned());
        }

        // Stable, so the API's order settles what is left.
        listings.sort_by_key(|listing| Reverse((listing.is_equipment(), listing.has_own_name())));
        let mut items = HashMap::with_capacity(listings.len());
        let mut displaced = Vec::new();
        for listing in listings {
            match items.entry(listing.name.to_lowercase()) {
                Entry::Occupied(_) => displaced.push(listing),
                Entry::Vacant(slot) => {
                    slot.insert(ItemSpec::from_json(listing.name, listing.item));
                }
            }
        }
        // Afterwards, so that they never take another item's display name.
        for listing in displaced {
            items
                .entry(listing.internal_name.to_lowercase())
                .or_insert_with(|| ItemSpec::from_json(listing.internal_name, listing.item));
        }
        Ok(Self { items })
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item called `item_name`, whatever its case.
    pub fn get(&self, item_name: &str) -> Option<&ItemSpec> {
        self.items.get(&item_name.to_lowercase())
    }
}

/// An item of the answer, before names are settled.
struct Listing<'a> {
    name: &'a str,
    internal_name: &'a str,
    item: &'a JsonValue,
}

impl<'a> Listing<'a> {
    fn new(name: &'a str, item: &'a JsonValue) -> Option<Self> {
        item.as_object()?;
        let internal_name = item.get("internalName").and_then(JsonValue::as_str);
        Some(Self {
            name,
            internal_name: internal_name.unwrap_or(name),
            item,
        })
    }

    fn is_equipment(&self) -> bool {
        let kind = self.item.get("type").and_then(JsonValue::as_str);
        !matches!(kind, Some("ingredient" | "material"))
    }

    fn has_own_name(&self) -> bool {
        self.name == self.internal_name
    }
}

/// The display name of an API identification key: `walkSpeed` is `Walk Speed`.
///
/// This is the label item tooltips use, with two exceptions. Tooltips give a percentage and a raw
/// amount the same label, and an item can have both, so the raw one is prefixed here: `Raw Health
/// Regen`. And spell costs are numbered (`1st Spell Cost`) rather than named after a class's
/// spell. Keys this doesn't know are split into words.
pub fn canonical_stat_name(api_key: &str) -> String {
    let name = match api_key {
        "healthRegenRaw" => "Raw Health Regen",
        // These only exist as raw amounts, so there is nothing to tell them apart from.
        "rawHealth" => "Health",
        "rawMaxMana" => "Max Mana",
        "rawAttackSpeed" => "Attack Speed",
        "rawStrength" => "Strength",
        "rawDexterity" => "Dexterity",
        "rawIntelligence" => "Intelligence",
        "rawDefence" => "Defence",
        "rawAgility" => "Agility",
        // Tooltips word these differently. `xpBonus` is the older key of `combatExperience`.
        "combatExperience" | "xpBonus" => "Combat Experience",
        "lootBonus" => "Loot",
        "gatherXpBonus" => "Gathering Experience",
        "gatherSpeed" => "Gathering Speed",
        "criticalDamageBonus" => "Critical Damage",
        _ => return split_camel_case(api_key),
    };
    name.to_owned()
}

/// Turns `raw1stSpellCost` into `Raw 1st Spell Cost`.
fn split_camel_case(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    let mut previous: Option<char> = None;
    for c in key.chars() {
        match previous {
            None => out.extend(c.to_uppercase()),
            Some(previous) => {
                let starts_word = (c.is_uppercase() && !previous.is_uppercase())
                    || (c.is_ascii_digit() && !previous.is_ascii_digit());
                if starts_word {
                    out.push(' ');
                }
                out.push(c);
            }
        }
        previous = Some(c);
    }
    out
}

/// How good a roll is, for colouring it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RollQuality {
    /// 95% and over.
    Perfect,
    /// 80% and over.
    Good,
    /// 60% and over.
    Average,
    /// 40% and over.
    BelowAverage,
    Poor,
}

impl RollQuality {
    pub fn from_percent(percent: f32) -> Self {
        match percent {
            95.0.. => Self::Perfect,
            80.0.. => Self::Good,
            60.0.. => Self::Average,
            40.0.. => Self::BelowAverage,
            _ => Self::Poor,
        }
    }

    /// The legacy formatting code of this quality's colour.
    pub fn color_code(self) -> &'static str {
        match self {
            Self::Perfect => "§b",
            Self::Good => "§a",
            Self::Average => "§e",
            Self::BelowAverage => "§6",
            Self::Poor => "§c",
        }
    }

    /// The same colour as [`Self::color_code`], opaque.
    pub fn argb(self) -> u32 {
        match self {
            Self::Perfect => 0xFF55_FFFF,
            Self::Good => 0xFF55_FF55,
            Self::Average => 0xFFFF_FF55,
            Self::BelowAverage => 0xFFFF_AA00,
            Self::Poor => 0xFFFF_5555,
        }
    }
}

/// Where a stat's value lies in its range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatRoll {
    /// From 0 (worst) to 100 (best).
    pub percent: f32,
    pub min: i32,
    pub max: i32,
    pub quality: RollQuality,
    /// From 0 to 3.
    pub stars: u8,
}

/// Rates `value` within `range`. A value outside of it counts as its nearest end, and a stat that
/// doesn't roll as a perfect one.
pub fn stat_roll(value: i32, range: StatRange) -> StatRoll {
    let StatRange { min, max } = range;
    let percent = if min == max {
        100.0
    } else {
        // Both differences are negative where lower is better, so this works either way.
        let above_worst = f64::from(value) - f64::from(min);
        let width = f64::from(max) - f64::from(min);
        (100.0 * above_worst / width).clamp(0.0, 100.0) as f32
    };
    StatRoll {
        percent,
        min,
        max,
        quality: RollQuality::from_percent(percent),
        stars: match percent {
            100.0.. => 3,
            95.0.. => 2,
            80.0.. => 1,
            _ => 0,
        },
    }
}

/// The average of the stats that do roll; `None` if there are none.
pub fn overall_roll(rolls: &[StatRoll]) -> Option<(f32, RollQuality)> {
    let (sum, count) = rolls
        .iter()
        .filter(|roll| roll.min != roll.max)
        .fold((0.0, 0_u32), |(sum, count), roll| {
            (sum + f64::from(roll.percent), count + 1)
        });
    if count == 0 {
        return None;
    }
    let percent = (sum / f64::from(count)) as f32;
    Some((percent, RollQuality::from_percent(percent)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::items;
    use crate::core::text_strip::live_dump;

    /// Items by name, as the API used to answer.
    const BY_NAME: &str = r#"{
        "Warp": {
            "internalName": "Warp",
            "type": "weapon",
            "rarity": "mythic",
            "requirements": { "level": 99, "classRequirement": "mage", "agility": 125 },
            "identifications": {
                "walkSpeed": { "min": 45, "raw": 150, "max": 195 },
                "healthRegen": { "min": -195, "raw": -150, "max": -105 },
                "healthRegenRaw": { "min": -780, "max": -420 },
                "raw2ndSpellCost": { "min": -90, "raw": -299, "max": -389 },
                "rawAgility": 25,
                "manaRegen": 5
            },
            "base": { "baseDamage": { "min": 30, "raw": 30, "max": 60 } }
        },
        "Plain Stick": { "type": "weapon", "rarity": "Normal" }
    }"#;

    /// Items cut down from the API's answer of December 2026.
    const LISTED: &str = r#"[
        {"displayName": "Warp", "internalName": "Masterwork Warp", "type": "weapon", "tier": "mythic",
         "identifications": {"airDamage": {"min": 7, "raw": 23, "max": 30}}},
        {"displayName": "Warp", "internalName": "Warp", "type": "weapon", "tier": "mythic",
         "identifications": {"airDamage": {"min": 5, "raw": 15, "max": 20}, "rawAgility": 25}},
        {"displayName": "Crucible", "internalName": "Crucible", "type": "armour", "tier": "legendary",
         "identifications": {"1stSpellCost": {"min": 30, "raw": 23, "max": 16}}},
        {"displayName": "Charred Bone", "internalName": "Charred Bone", "type": "ingredient", "tier": "TIER_1",
         "identifications": {"rawStrength": {"min": 1, "raw": 1, "max": 2}}},
        {"displayName": "Charred Bone", "internalName": "Charred Bone", "type": "weapon", "tier": "legendary",
         "identifications": {"fireDamage": {"min": 5, "raw": 16, "max": 21}}},
        {"displayName": "Futilism", "internalName": "Futulism", "type": "armour", "tier": "unique"},
        {"displayName": "Oak Wood", "internalName": "Oak Wood", "type": "material"}
    ]"#;

    fn range(min: i32, max: i32) -> StatRange {
        StatRange { min, max }
    }

    fn percent(value: i32, min: i32, max: i32) -> f32 {
        stat_roll(value, range(min, max)).percent
    }

    #[test]
    fn reads_items_by_name() {
        let database = ItemDatabase::from_api_v3_json(BY_NAME).unwrap();
        assert_eq!(database.len(), 2);
        assert!(!database.is_empty());

        let warp = database.get("wARP").unwrap();
        assert_eq!(warp.name, "Warp");
        assert_eq!(warp.rarity.as_deref(), Some("mythic"));
        assert_eq!(warp.range_for("Walk Speed"), Some(range(45, 195)));
        assert_eq!(warp.range_for("Mana Regen"), Some(range(5, 5)));
        assert_eq!(warp.range_for("Agility"), Some(range(25, 25)));
        assert_eq!(warp.range_for("Raw 2nd Spell Cost"), Some(range(-90, -389)));
        assert_eq!(warp.range_for("Thorns"), None);
        // The API's order, for listing them.
        assert_eq!(warp.identifications[0].0, "Walk Speed");

        let stick = database.get("plain stick").unwrap();
        assert_eq!(stick.rarity.as_deref(), Some("normal"));
        assert!(stick.identifications.is_empty());
        assert_eq!(database.get("Unknown"), None);
    }

    #[test]
    fn percent_and_raw_stats_of_an_item_are_told_apart() {
        let database = ItemDatabase::from_api_v3_json(BY_NAME).unwrap();
        let warp = database.get("Warp").unwrap();
        assert_eq!(warp.range_for("Health Regen"), Some(range(-195, -105)));
        assert_eq!(warp.range_for("Raw Health Regen"), Some(range(-780, -420)));
    }

    #[test]
    fn reads_listed_items() {
        let database = ItemDatabase::from_api_v3_json(LISTED).unwrap();
        let crucible = database.get("Crucible").unwrap();
        assert_eq!(crucible.rarity.as_deref(), Some("legendary"));
        assert_eq!(crucible.range_for("1st Spell Cost"), Some(range(30, 16)));
        assert_eq!(database.get("Futilism").unwrap().name, "Futilism");
        assert_eq!(database.get("Oak Wood").unwrap().rarity, None);
    }

    #[test]
    fn shared_display_names_are_settled() {
        let database = ItemDatabase::from_api_v3_json(LISTED).unwrap();
        let air = |name| database.get(name).unwrap().range_for("Air Damage");
        assert_eq!(air("Warp"), Some(range(5, 20)));
        assert_eq!(air("Masterwork Warp"), Some(range(7, 30)));
        assert_eq!(
            database.get("Masterwork Warp").unwrap().name,
            "Masterwork Warp"
        );

        let bone = database.get("Charred Bone").unwrap();
        assert_eq!(bone.rarity.as_deref(), Some("legendary"));
        assert_eq!(bone.range_for("Fire Damage"), Some(range(5, 21)));
    }

    #[test]
    fn reads_a_page() {
        let page = format!(r#"{{"controller": {{"count": 7, "pages": 1}}, "results": {LISTED}}}"#);
        assert_eq!(
            ItemDatabase::from_api_v3_json(&page),
            ItemDatabase::from_api_v3_json(LISTED)
        );
    }

    #[test]
    fn malformed_parts_are_skipped() {
        let database = ItemDatabase::from_api_v3_json(
            r#"{
                "Broken": 3,
                "Bow": {
                    "rarity": null,
                    "identifications": {
                        "thorns": "10",
                        "poison": { "min": 1 },
                        "sprint": { "min": 1, "max": 99999999999 },
                        "reflection": 1.5,
                        "exploding": { "min": 3, "raw": 10, "max": 13 }
                    }
                },
                "Helmet": { "identifications": [] }
            }"#,
        )
        .unwrap();
        assert_eq!(database.len(), 2);
        let bow = database.get("Bow").unwrap();
        assert_eq!(bow.rarity, None);
        assert_eq!(
            bow.identifications,
            [("Exploding".to_owned(), range(3, 13))]
        );
        assert!(database.get("Helmet").unwrap().identifications.is_empty());
    }

    #[test]
    fn other_answers_are_refused() {
        for json in [
            "",
            "{\"Warp\": {",
            "3",
            "null",
            r#"{"error": "Too many requests"}"#,
            r#"[{"internalName": "Warp"}]"#,
        ] {
            assert!(ItemDatabase::from_api_v3_json(json).is_err(), "{json}");
        }
        assert!(ItemDatabase::from_api_v3_json("{}").unwrap().is_empty());
        assert!(ItemDatabase::from_api_v3_json("[]").unwrap().is_empty());
    }

    #[test]
    fn stat_names() {
        for (key, name) in [
            ("walkSpeed", "Walk Speed"),
            ("manaRegen", "Mana Regen"),
            ("manaSteal", "Mana Steal"),
            ("spellDamage", "Spell Damage"),
            ("rawSpellDamage", "Raw Spell Damage"),
            ("mainAttackDamage", "Main Attack Damage"),
            ("rawMainAttackDamage", "Raw Main Attack Damage"),
            ("healthRegen", "Health Regen"),
            ("healthRegenRaw", "Raw Health Regen"),
            ("rawHealth", "Health"),
            ("lifeSteal", "Life Steal"),
            ("reflection", "Reflection"),
            ("thorns", "Thorns"),
            ("exploding", "Exploding"),
            ("poison", "Poison"),
            ("lootBonus", "Loot"),
            ("xpBonus", "Combat Experience"),
            ("combatExperience", "Combat Experience"),
            ("stealing", "Stealing"),
            ("soulPointRegen", "Soul Point Regen"),
            ("sprint", "Sprint"),
            ("sprintRegen", "Sprint Regen"),
            ("jumpHeight", "Jump Height"),
            ("rawAttackSpeed", "Attack Speed"),
            ("earthDamage", "Earth Damage"),
            ("thunderDamage", "Thunder Damage"),
            ("waterDamage", "Water Damage"),
            ("fireDamage", "Fire Damage"),
            ("airDamage", "Air Damage"),
            ("earthDefence", "Earth Defence"),
            ("thunderDefence", "Thunder Defence"),
            ("waterDefence", "Water Defence"),
            ("fireDefence", "Fire Defence"),
            ("airDefence", "Air Defence"),
            ("1stSpellCost", "1st Spell Cost"),
            ("2ndSpellCost", "2nd Spell Cost"),
            ("3rdSpellCost", "3rd Spell Cost"),
            ("4thSpellCost", "4th Spell Cost"),
            ("raw1stSpellCost", "Raw 1st Spell Cost"),
            ("raw2ndSpellCost", "Raw 2nd Spell Cost"),
            ("raw3rdSpellCost", "Raw 3rd Spell Cost"),
            ("raw4thSpellCost", "Raw 4th Spell Cost"),
            ("healingEfficiency", "Healing Efficiency"),
            ("knockback", "Knockback"),
            ("weakenEnemy", "Weaken Enemy"),
            ("slowEnemy", "Slow Enemy"),
            ("rawIntelligence", "Intelligence"),
            ("rawMaxMana", "Max Mana"),
            ("criticalDamageBonus", "Critical Damage"),
            // Not listed anywhere, only split.
            ("rawFireMainAttackDamage", "Raw Fire Main Attack Damage"),
            ("elementalDefence", "Elemental Defence"),
            ("dungeonXP", "Dungeon XP"),
            ("", ""),
        ] {
            assert_eq!(canonical_stat_name(key), name, "{key}");
        }
    }

    #[test]
    fn rolls_of_positive_ranges() {
        assert_eq!(percent(45, 45, 195), 0.0);
        assert_eq!(percent(120, 45, 195), 50.0);
        assert_eq!(percent(195, 45, 195), 100.0);
    }

    #[test]
    fn a_less_negative_roll_is_better() {
        assert_eq!(percent(-780, -780, -420), 0.0);
        assert_eq!(percent(-510, -780, -420), 75.0);
        assert_eq!(percent(-420, -780, -420), 100.0);
    }

    #[test]
    fn a_lower_spell_cost_is_better() {
        assert_eq!(percent(-90, -90, -390), 0.0);
        assert_eq!(percent(-315, -90, -390), 75.0);
        assert_eq!(percent(-390, -90, -390), 100.0);
        assert_eq!(percent(30, 30, 16), 0.0);
        assert_eq!(percent(16, 30, 16), 100.0);
    }

    #[test]
    fn values_outside_the_range_are_clamped() {
        assert_eq!(percent(300, 45, 195), 100.0);
        assert_eq!(percent(-5, 45, 195), 0.0);
        assert_eq!(percent(-400, -90, -390), 100.0);
        assert_eq!(percent(0, i32::MIN, i32::MAX), 50.0);
        assert_eq!(percent(i32::MAX, i32::MIN, 0), 100.0);
    }

    #[test]
    fn a_fixed_stat_is_perfect() {
        let roll = stat_roll(5, range(5, 5));
        assert_eq!(roll.percent, 100.0);
        assert_eq!(roll.quality, RollQuality::Perfect);
        assert_eq!(roll.stars, 3);
    }

    #[test]
    fn quality_and_stars_change_at_their_thresholds() {
        use RollQuality::{Average, BelowAverage, Good, Perfect, Poor};
        for (value, quality, stars) in [
            (1000, Perfect, 3),
            (999, Perfect, 2),
            (950, Perfect, 2),
            (949, Good, 1),
            (800, Good, 1),
            (799, Average, 0),
            (600, Average, 0),
            (599, BelowAverage, 0),
            (400, BelowAverage, 0),
            (399, Poor, 0),
            (0, Poor, 0),
        ] {
            let roll = stat_roll(value, range(0, 1000));
            assert_eq!((roll.quality, roll.stars), (quality, stars), "{value}");
        }
    }

    #[test]
    fn colors() {
        use RollQuality::{Average, BelowAverage, Good, Perfect, Poor};
        let all = [Perfect, Good, Average, BelowAverage, Poor];
        assert_eq!(
            all.map(RollQuality::color_code),
            ["§b", "§a", "§e", "§6", "§c"]
        );
        assert_eq!(Perfect.argb(), 0xFF55_FFFF);
        assert!(all.iter().all(|quality| quality.argb() >> 24 == 0xFF));
    }

    #[test]
    fn overall_roll_averages_only_what_rolls() {
        let rolls = [
            stat_roll(195, range(45, 195)),
            stat_roll(-600, range(-780, -420)),
            stat_roll(5, range(5, 5)),
        ];
        assert_eq!(overall_roll(&rolls), Some((75.0, RollQuality::Average)));
        assert_eq!(overall_roll(&rolls[2..]), None);
        assert_eq!(overall_roll(&[]), None);
    }

    #[test]
    fn live_stat_names_are_the_canonical_ones() {
        let name = live_dump::value("held_item.name").unwrap();
        let item = items::parse(&name, &live_dump::lore()).unwrap();
        let keys = [
            "rawDefence",
            "thorns",
            "manaRegen",
            "rawHealth",
            "healthRegenRaw",
            "earthDefence",
            "waterDefence",
            "fireDefence",
        ];
        assert_eq!(item.stats.len(), keys.len());
        for (stat, key) in item.stats.iter().zip(keys) {
            // Tooltips give raw health regeneration the percentage's label.
            let shown = canonical_stat_name(key);
            assert_eq!(stat.name, shown.trim_start_matches("Raw "));
        }
    }
}
