//! Item weightings, as in Wynntils: how much each identification of an item matters, and how good
//! a copy's rolls are once weighted.

use std::fmt::Write as _;
use std::sync::OnceLock;

use crate::core::items::{IdentifiedStat, StatUnit, WynnItem};
use crate::core::json::{self, JsonValue};
use crate::core::rolls::{ItemDatabase, ItemSpec, canonical_stat_name, stat_roll};

/// The name of a profile whose file doesn't give one.
const DEFAULT_NAME: &str = "Default";

/// One way of weighting one item's identifications.
#[derive(Clone, Debug, PartialEq)]
pub struct WeightProfile {
    pub name: String,
    pub item_name: String,
    pub description: Option<String>,
    /// The API key of each stat and its share, heaviest first.
    weights: Vec<(String, f32)>,
}

impl WeightProfile {
    /// Scales `weights`, by API identification key, so that their magnitudes add up to 100. A
    /// negative weight favours low rolls. Zero and non-finite weights are dropped, a repeated
    /// stat keeps its last weight, and `None` means that nothing is left.
    pub fn new<K: Into<String>>(
        item_name: impl Into<String>,
        name: impl Into<String>,
        weights: impl IntoIterator<Item = (K, f32)>,
    ) -> Option<Self> {
        let mut kept: Vec<(String, f32)> = Vec::new();
        for (key, weight) in weights {
            let key = key.into();
            kept.retain(|(other, _)| stat_key(other) != stat_key(&key));
            if weight.is_finite() && weight != 0.0 {
                kept.push((key, weight));
            }
        }
        let total: f64 = kept.iter().map(|(_, w)| f64::from(w.abs())).sum();
        if total == 0.0 {
            return None;
        }
        for (_, weight) in &mut kept {
            *weight = (f64::from(*weight) * 100.0 / total) as f32;
        }
        kept.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        Some(Self {
            name: name.into(),
            item_name: item_name.into(),
            description: None,
            weights: kept,
        })
    }

    /// Stats by API key with their share in percent, heaviest first.
    pub fn weights(&self) -> &[(String, f32)] {
        &self.weights
    }
}

/// The [`canonical_stat_name`] of a key, which may already be one.
fn stat_key(key: &str) -> String {
    if key.contains(' ') {
        key.to_owned()
    } else {
        canonical_stat_name(key)
    }
}

/// Every known weighting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeightDatabase {
    profiles: Vec<WeightProfile>,
}

impl WeightDatabase {
    /// Reads Nori or Wynnpool weights. Accepted, and combined at will:
    ///
    /// - `{"<item>": {"<weight name>": {"<stat>": 0.4}}}`, as in Wynntils' download;
    /// - that under `"nori"` and/or `"wynnpool"` keys;
    /// - `[{"item_name": …, "weight_name": …, "identifications": {…}}]`;
    /// - `{"<item>": [{"weight_name": …, "identifications": {…}}]}`.
    ///
    /// Malformed entries are skipped, but a document with content and no usable profile is
    /// refused.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let document = json::parse(text)?;
        let mut database = Self::default();
        let empty = match &document {
            JsonValue::Array(entries) => {
                for entry in entries {
                    database.read_entry(None, entry);
                }
                entries.is_empty()
            }
            JsonValue::Object(members) => {
                for (key, value) in members {
                    match (key.as_str(), value.as_object()) {
                        ("nori" | "wynnpool", Some(items)) => {
                            for (item, value) in items {
                                database.read_item(item, value);
                            }
                        }
                        _ => database.read_item(key, value),
                    }
                }
                members.is_empty()
            }
            _ => return Err("the weights are neither an object nor an array".to_owned()),
        };
        if database.profiles.is_empty() && !empty {
            return Err("no weight profile found".to_owned());
        }
        Ok(database)
    }

    /// Adds the weights that Wynntils' cache server gathers from Nori and Wynnpool, and returns
    /// how many there are. Both call most of theirs "Main", so the source is added to the name.
    /// A profile that an earlier download gave is replaced; nothing changes on an error.
    pub fn merge_athena_json(&mut self, text: &str) -> Result<usize, String> {
        let document = json::parse(text)?;
        let mut gathered = Self::default();
        for (key, source) in [("nori", "Nori"), ("wynnpool", "Wynnpool")] {
            let Some(items) = document.get(key).and_then(JsonValue::as_object) else {
                continue;
            };
            let first = gathered.profiles.len();
            for (item, value) in items {
                gathered.read_item(item, value);
            }
            for profile in &mut gathered.profiles[first..] {
                profile.name = format!("{} ({source})", profile.name);
            }
        }
        if gathered.is_empty() {
            return Err("no weight profile found".to_owned());
        }
        let count = gathered.len();
        self.merge(gathered);
        Ok(count)
    }

    /// Adds another database's profiles, in place of those with the same item and name.
    pub fn merge(&mut self, other: Self) {
        self.profiles.retain(|old| {
            !other.profiles.iter().any(|new| {
                new.name == old.name && new.item_name.eq_ignore_ascii_case(&old.item_name)
            })
        });
        self.profiles.extend(other.profiles);
    }

    /// Reads all the profiles filed under an item's name.
    fn read_item(&mut self, item: &str, value: &JsonValue) {
        match value {
            JsonValue::Array(entries) => {
                for entry in entries {
                    self.read_entry(Some(item), entry);
                }
            }
            JsonValue::Object(members) => {
                for (name, stats) in members {
                    if let Some(profile) = read_weights(item, name, stats) {
                        self.profiles.push(profile);
                    }
                }
            }
            _ => {}
        }
    }

    /// Reads a self-describing profile.
    fn read_entry(&mut self, item: Option<&str>, entry: &JsonValue) {
        let text = |keys: &[&str]| {
            keys.iter()
                .find_map(|key| entry.get(key).and_then(JsonValue::as_str))
        };
        let Some(item) = text(&["item_name", "itemName", "item"]).or(item) else {
            return;
        };
        let name = text(&["weight_name", "weightName", "name"]).unwrap_or(DEFAULT_NAME);
        let Some(stats) = ["identifications", "weights", "stats"]
            .iter()
            .find_map(|key| entry.get(key))
        else {
            return;
        };
        if let Some(mut profile) = read_weights(item, name, stats) {
            profile.description = text(&["description"]).map(str::to_owned);
            self.profiles.push(profile);
        }
    }

    /// The array layout of [`Self::from_json`].
    pub fn to_json(&self) -> String {
        let mut out = String::from("[");
        for (index, profile) in self.profiles.iter().enumerate() {
            out.push_str(if index == 0 { "\n" } else { ",\n" });
            out.push_str("  {\"item_name\": ");
            write_string(&mut out, &profile.item_name);
            out.push_str(", \"weight_name\": ");
            write_string(&mut out, &profile.name);
            if let Some(description) = &profile.description {
                out.push_str(", \"description\": ");
                write_string(&mut out, description);
            }
            out.push_str(", \"identifications\": {");
            for (position, (key, weight)) in profile.weights.iter().enumerate() {
                if position > 0 {
                    out.push_str(", ");
                }
                write_string(&mut out, key);
                let _ = write!(out, ": {weight}");
            }
            out.push_str("}}");
        }
        out.push_str("\n]\n");
        out
    }

    pub fn push(&mut self, profile: WeightProfile) {
        self.profiles.push(profile);
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    /// The profiles for an item, whatever its case: this database's, or the built-in presets if it
    /// has none.
    pub fn profiles_for<'a>(&'a self, item_name: &str) -> Vec<&'a WeightProfile> {
        let matching = |profiles: &'a [WeightProfile]| -> Vec<&'a WeightProfile> {
            profiles
                .iter()
                .filter(|profile| profile.item_name.eq_ignore_ascii_case(item_name))
                .collect()
        };
        let own = matching(&self.profiles);
        if own.is_empty() {
            matching(&builtin_presets().profiles)
        } else {
            own
        }
    }
}

fn read_weights(item: &str, name: &str, stats: &JsonValue) -> Option<WeightProfile> {
    let weights = stats
        .as_object()?
        .iter()
        .filter_map(|(key, value)| Some((key.as_str(), value.as_f64()? as f32)));
    WeightProfile::new(item, name, weights)
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\0'..='\x1F' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}

/// Fallback weights for popular mythics. They are this mod's own rough defaults, not Nori's or
/// Wynnpool's.
pub fn builtin_presets() -> &'static WeightDatabase {
    static PRESETS: OnceLock<WeightDatabase> = OnceLock::new();
    PRESETS.get_or_init(|| {
        let presets: [(&str, &[(&str, f32)]); 5] = [
            (
                "Warp",
                &[
                    ("walkSpeed", 30.0),
                    ("raw2ndSpellCost", 25.0),
                    ("healthRegenRaw", 15.0),
                    ("reflection", 10.0),
                    ("exploding", 5.0),
                    ("airDamage", 5.0),
                    ("manaRegen", 5.0),
                    ("healthRegen", 5.0),
                ],
            ),
            (
                "Spring",
                &[
                    ("manaRegen", 45.0),
                    ("waterDamage", 25.0),
                    ("thunderDamage", 10.0),
                    ("weakenEnemy", 10.0),
                    ("slowEnemy", 10.0),
                ],
            ),
            (
                "Discoverer",
                &[("lootBonus", 85.0), ("combatExperience", 15.0)],
            ),
            (
                "Divzer",
                &[
                    ("rawMainAttackDamage", 35.0),
                    ("rawSpellDamage", 20.0),
                    ("lifeSteal", 20.0),
                    ("manaSteal", 20.0),
                    ("fireDamage", 2.5),
                    ("waterDamage", 2.5),
                ],
            ),
            (
                "Monster",
                &[
                    ("lifeSteal", 25.0),
                    ("mainAttackDamage", 25.0),
                    ("manaSteal", 15.0),
                    ("rawHealth", 15.0),
                    ("fireDamage", 15.0),
                    ("raw1stSpellCost", 5.0),
                ],
            ),
        ];
        WeightDatabase {
            profiles: presets
                .into_iter()
                .filter_map(|(item, weights)| {
                    let mut profile =
                        WeightProfile::new(item, DEFAULT_NAME, weights.iter().copied())?;
                    profile.description = Some("Built-in approximate weights".to_owned());
                    Some(profile)
                })
                .collect(),
        }
    })
}

/// The weighted roll quality of an item, from 0 to 100.
///
/// As in Wynntils, a weighted stat the item lacks counts on neither side, and a negative weight
/// inverts the roll. Stats that don't roll are left out, like in
/// [`overall_roll`](crate::core::rolls::overall_roll).
///
/// `None` if the profile is for another item, the item is unidentified or unknown to `db`, or it
/// has no weighted stat that rolls.
pub fn weighted_score(item: &WynnItem, db: &ItemDatabase, profile: &WeightProfile) -> Option<f32> {
    if !item.identified || !profile.item_name.eq_ignore_ascii_case(&item.name) {
        return None;
    }
    let spec = db.get(&item.name)?;
    let mut sum = 0.0;
    let mut total = 0.0;
    for (key, weight) in &profile.weights {
        let wanted = stat_key(key);
        let Some(stat) = item
            .stats
            .iter()
            .find(|stat| database_name(spec, stat) == wanted)
        else {
            continue;
        };
        let Some(range) = spec.range_for(&wanted).filter(|r| r.min != r.max) else {
            continue;
        };
        let mut percent = f64::from(stat_roll(stat.value, range).percent);
        if *weight < 0.0 {
            percent = 100.0 - percent;
        }
        let magnitude = f64::from(weight.abs());
        sum += percent * magnitude;
        total += magnitude;
    }
    (total > 0.0).then_some((sum / total) as f32)
}

/// The database's name for a tooltip stat: it prefixes a raw amount with `Raw` where a percentage
/// of the same label exists.
fn database_name(spec: &ItemSpec, stat: &IdentifiedStat) -> String {
    if stat.unit == StatUnit::Raw {
        let raw = format!("Raw {}", stat.name);
        if spec.range_for(&raw).is_some() {
            return raw;
        }
    }
    stat.name.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::items;

    const DATABASE: &str = r#"[
        {"displayName": "Warp", "tier": "mythic", "identifications": {
            "walkSpeed": {"min": 50, "max": 150},
            "healthRegen": {"min": -200, "max": -100},
            "healthRegenRaw": {"min": -1000, "max": -600},
            "rawAgility": 25
        }}
    ]"#;

    fn warp(lore: &[&str]) -> WynnItem {
        let mut full = vec!["Mythic Item"];
        full.extend_from_slice(lore);
        items::parse("§5Warp", &full).unwrap()
    }

    fn score(lore: &[&str], weights: &[(&str, f32)]) -> Option<f32> {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let profile = WeightProfile::new("Warp", "Test", weights.iter().copied()).unwrap();
        weighted_score(&warp(lore), &db, &profile)
    }

    const LORE: [&str; 4] = [
        "+150% Walk Speed",
        "-200% Health Regen",
        "-700 Health Regen",
        "+25 Agility",
    ];

    fn assert_close(actual: Option<f32>, expected: f32) {
        let actual = actual.expect("a score");
        assert!((actual - expected).abs() < 0.01, "{actual} != {expected}");
    }

    #[test]
    fn weights_rolls() {
        // Walk speed 100%, health regen 0%, raw health regen 75%.
        assert_close(
            score(&LORE, &[("walkSpeed", 0.6), ("healthRegen", 0.4)]),
            60.0,
        );
        assert_close(score(&LORE, &[("healthRegenRaw", 1.0)]), 75.0);
        assert_close(score(&LORE, &[("Walk Speed", 1.0)]), 100.0);
    }

    #[test]
    fn a_negative_weight_inverts_the_roll() {
        assert_close(score(&LORE, &[("walkSpeed", -1.0)]), 0.0);
        assert_close(
            score(&LORE, &[("walkSpeed", 1.0), ("healthRegen", -1.0)]),
            100.0,
        );
    }

    #[test]
    fn missing_and_fixed_stats_are_left_out() {
        assert_close(
            score(
                &LORE,
                &[("walkSpeed", 1.0), ("thorns", 5.0), ("rawAgility", 5.0)],
            ),
            100.0,
        );
        assert_eq!(score(&LORE, &[("rawAgility", 1.0)]), None);
        assert_eq!(score(&[], &[("walkSpeed", 1.0)]), None);
    }

    #[test]
    fn other_items_have_no_score() {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let item = warp(&LORE);
        let other = WeightProfile::new("Spring", "Test", [("walkSpeed", 1.0)]).unwrap();
        assert_eq!(weighted_score(&item, &db, &other), None);
        let profile = WeightProfile::new("warp", "Test", [("walkSpeed", 1.0)]).unwrap();
        assert_eq!(
            weighted_score(&item, &ItemDatabase::default(), &profile),
            None
        );
        let unidentified = WynnItem {
            identified: false,
            ..item
        };
        assert_eq!(weighted_score(&unidentified, &db, &profile), None);
    }

    #[test]
    fn weights_are_normalized() {
        let profile = WeightProfile::new(
            "Warp",
            "Test",
            [
                ("thorns", 1.0),
                ("walkSpeed", -3.0),
                ("poison", 0.0),
                ("sprint", f32::NAN),
            ],
        )
        .unwrap();
        assert_eq!(
            profile.weights(),
            [("walkSpeed".to_owned(), -75.0), ("thorns".to_owned(), 25.0)]
        );
        assert_eq!(WeightProfile::new("Warp", "Test", [("thorns", 0.0)]), None);
    }

    #[test]
    fn every_layout_reads_the_same() {
        let nested = r#"{"Warp": {"Main": {"walkSpeed": 0.6, "thorns": 0.4}}}"#;
        let expected = WeightDatabase::from_json(nested).unwrap();
        assert_eq!(expected.len(), 1);
        for json in [
            format!(r#"{{"nori": {nested}}}"#),
            format!(r#"{{"wynnpool": {nested}}}"#),
            r#"[{"item_name": "Warp", "weight_name": "Main",
                "identifications": {"walkSpeed": 60, "thorns": 40}}]"#
                .to_owned(),
            r#"{"Warp": [{"weightName": "Main", "weights": {"thorns": 2, "walkSpeed": 3}}]}"#
                .to_owned(),
        ] {
            assert_eq!(
                WeightDatabase::from_json(&json).unwrap(),
                expected,
                "{json}"
            );
        }
    }

    #[test]
    fn downloaded_weights_join_the_others() {
        use crate::core::wynntils_cdn::samples::WEIGHTS;
        let mut database =
            WeightDatabase::from_json(r#"{"Warp": {"Mine": {"thorns": 1}}}"#).unwrap();
        assert_eq!(database.merge_athena_json(WEIGHTS), Ok(4));
        let names = |database: &WeightDatabase, item: &str| -> Vec<String> {
            let profiles = database.profiles_for(item);
            profiles
                .iter()
                .map(|profile| profile.name.clone())
                .collect()
        };
        let warp = ["Mine", "Main (Nori)", "Spell (Nori)", "Main (Wynnpool)"];
        assert_eq!(names(&database, "warp"), warp);
        assert_eq!(names(&database, "Crusade Sabatons"), ["Main (Wynnpool)"]);
        // The presets still stand in for the rest.
        assert_eq!(names(&database, "Spring"), [DEFAULT_NAME]);

        // A newer download replaces the older, and a bad one changes nothing.
        let newer = r#"{"nori": {"Warp": {"Main": {"thorns": 1}}}, "wynnpool": null}"#;
        assert_eq!(database.merge_athena_json(newer), Ok(1));
        assert_eq!(database.len(), 5);
        let main = database.profiles_for("Warp")[3];
        assert_eq!(main.weights(), [("thorns".to_owned(), 100.0)]);
        let before = database.clone();
        for bad in ["", "[]", "{}", r#"{"nori": {}}"#] {
            assert!(database.merge_athena_json(bad).is_err(), "{bad}");
        }
        assert_eq!(database, before);
    }

    #[test]
    fn saved_weights_load_back() {
        let mut database = WeightDatabase::default();
        let mut profile = WeightProfile::new(
            "Warp",
            "A \"quoted\"\\\n name",
            [("walkSpeed", 3.0), ("thorns", 1.0)],
        )
        .unwrap();
        profile.description = Some("Speed first".to_owned());
        database.push(profile);
        let saved = database.to_json();
        assert_eq!(WeightDatabase::from_json(&saved).unwrap(), database);

        let empty = WeightDatabase::default().to_json();
        assert!(WeightDatabase::from_json(&empty).unwrap().is_empty());
    }

    #[test]
    fn bad_documents_are_refused_and_bad_entries_skipped() {
        for json in [
            "",
            "3",
            r#"{"error": "nope"}"#,
            r#"[{"item_name": "Warp"}]"#,
        ] {
            assert!(WeightDatabase::from_json(json).is_err(), "{json}");
        }
        let database = WeightDatabase::from_json(
            r#"{"Warp": {"Bad": 1, "Good": {"thorns": "x", "poison": 1}}, "Spring": null}"#,
        )
        .unwrap();
        assert_eq!(database.len(), 1);
    }

    #[test]
    fn presets_are_a_fallback() {
        for item in ["Warp", "Spring", "Discoverer", "Divzer", "monster"] {
            let empty = WeightDatabase::default();
            let profiles = empty.profiles_for(item);
            assert_eq!(profiles.len(), 1, "{item}");
            let total: f32 = profiles[0].weights().iter().map(|(_, w)| w).sum();
            assert!((total - 100.0).abs() < 0.01, "{item}: {total}");
        }
        let own = WeightDatabase::from_json(r#"{"Warp": {"Mine": {"thorns": 1}}}"#).unwrap();
        assert_eq!(own.profiles_for("warp")[0].name, "Mine");
        assert_eq!(own.profiles_for("Spring")[0].name, DEFAULT_NAME);
        assert!(own.profiles_for("Unknown").is_empty());
    }
}
