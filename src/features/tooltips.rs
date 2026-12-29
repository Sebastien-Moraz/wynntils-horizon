//! Adds roll ranges, percentages and weighted scores to the tooltips of identified items.

use mod_api::text::TextStyle;
use mod_api::{ClientHost, ItemTooltipEvent, Text};

use crate::core::item_cache::ItemCache;
use crate::core::item_weights::{WeightDatabase, weighted_score};
use crate::core::items::{IdentifiedStat, StatUnit, WynnItem};
use crate::core::rolls::{
    ItemDatabase, ItemSpec, RollQuality, StatRange, StatRoll, overall_roll, stat_roll,
};
use crate::core::styled_text::StyledText;
use crate::core::text_strip::clean;
use crate::features::styled_text::from_mod_text;

/// Appends each stat's range and roll to its line, the overall roll to the item's name, and the
/// weighted scores at the end. An item that `db` doesn't have only gets the roll that the server's
/// own gauges show.
pub fn enrich(
    host: &dyn ClientHost,
    event: &mut ItemTooltipEvent<'_>,
    db: &ItemDatabase,
    items: &mut ItemCache,
) {
    // Its plain form is made from this one, so there is none to fall back to.
    let Some(name) = event.stack.display_name(host) else {
        return;
    };
    let lore = event.stack.lore(host);
    let id = event.stack.item().id(host);
    enrich_item(event.lines, &id, &name, &lore, db, items);
}

fn enrich_item(
    lines: &mut Vec<(Text, u32)>,
    id: &str,
    name: &Text,
    lore: &[Text],
    db: &ItemDatabase,
    items: &mut ItemCache,
) {
    let styled_lore: Vec<StyledText> = lore.iter().map(from_mod_text).collect();
    if let Some(item) = items.get_or_parse_styled(id, &from_mod_text(name), &styled_lore) {
        enrich_lines(lines, item, lore, db);
    }
}

/// `lines` is the whole tooltip, name first, of `item`, which was read from this `lore`.
fn enrich_lines(lines: &mut Vec<(Text, u32)>, item: &WynnItem, lore: &[Text], db: &ItemDatabase) {
    if !item.identified {
        return;
    }
    let Some(spec) = db.get(&item.name) else {
        if let (Some(percent), Some((title, _))) = (item.estimated_roll(), lines.first_mut()) {
            let quality = RollQuality::from_percent(percent);
            append(title, format!(" [~{percent:.1}%]"), quality);
        }
        return;
    };

    let mut rolls = Vec::with_capacity(item.stats.len());
    for stat in &item.stats {
        let Some(range) = range_of(spec, stat) else {
            continue;
        };
        let roll = stat_roll(stat.value, range);
        rolls.push(roll);
        if let Some(line) = find_line(lines, lore, stat.line_index) {
            append(&mut lines[line].0, roll_suffix(&roll), roll.quality);
        }
    }
    if let (Some((percent, quality)), Some((title, _))) = (overall_roll(&rolls), lines.first_mut())
    {
        append(title, format!(" [{percent:.1}%]"), quality);
    }

    // Empty, so this only has the built-in presets.
    let weights = WeightDatabase::default();
    for profile in weights.profiles_for(&item.name) {
        if let Some(percent) = weighted_score(item, db, profile) {
            let mut line = Text::literal("");
            let text = format!("Weight ({}): {percent:.1}%", profile.name);
            append(&mut line, text, RollQuality::from_percent(percent));
            // The colour that keeps the text's own.
            lines.push((line, u32::MAX));
        }
    }
}

/// The range of a stat. The database prefixes a raw amount with `Raw` where a percentage of the
/// same name exists.
fn range_of(spec: &ItemSpec, stat: &IdentifiedStat) -> Option<StatRange> {
    let raw = (stat.unit == StatUnit::Raw)
        .then(|| spec.range_for(&format!("Raw {}", stat.name)))
        .flatten();
    raw.or_else(|| spec.range_for(&stat.name))
}

/// Finds the tooltip line showing `lore[lore_index]`. It is right after the name and the lines
/// before it in the lore, unless the game or another mod put lines of their own in between.
fn find_line(lines: &[(Text, u32)], lore: &[Text], lore_index: usize) -> Option<usize> {
    let wanted = clean(&lore.get(lore_index)?.plain());
    let shows_it = |(text, _): &(Text, u32)| clean(&text.plain()) == wanted;
    let expected = lore_index + 1;
    if lines.get(expected).is_some_and(shows_it) {
        return Some(expected);
    }
    // The name is never a stat.
    let found = lines.iter().skip(1).position(shows_it)?;
    Some(found + 1)
}

/// ` [45..195] (63.3%)`, with the roll's stars unless the stat is the same on every copy.
fn roll_suffix(roll: &StatRoll) -> String {
    let stars = if roll.min == roll.max { 0 } else { roll.stars };
    format!(
        " [{}..{}] ({:.1}%){}",
        roll.min,
        roll.max,
        roll.percent,
        "*".repeat(usize::from(stars))
    )
}

/// Adds `suffix` as a child, so the line keeps its own styles.
fn append(line: &mut Text, suffix: String, quality: RollQuality) {
    let mut style = TextStyle::default();
    style.color = Some(format!("#{:06X}", quality.argb() & 0x00FF_FFFF));
    // Not inherited from the line, whose font may only have icons.
    style.italic = Some(false);
    style.font = Some("minecraft:default".to_owned());
    line.children.push(Text::literal(suffix).with_style(style));
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "§5Warp §7[3]";
    const DATABASE: &str = r#"{
        "Warp": {
            "type": "weapon",
            "rarity": "mythic",
            "identifications": {
                "walkSpeed": { "min": 45, "raw": 150, "max": 195 },
                "healthRegen": { "min": -195, "raw": -150, "max": -105 },
                "healthRegenRaw": { "min": -780, "max": -420 },
                "rawAgility": 25
            }
        }
    }"#;

    fn lore() -> Vec<String> {
        [
            "§a+195% §7Walk Speed",
            "§c-150% §7Health Regen",
            "§c-780 §7Health Regen",
            "§a+25 §7Agility",
            "§a+9% §7Thorns",
            "§5Mythic Wand",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn texts(lines: &[String]) -> Vec<Text> {
        lines.iter().map(Text::literal).collect()
    }

    /// The tooltip the game builds, with `extra` between the name and the lore.
    fn tooltip(name: &str, extra: &[&str], lore: &[String]) -> Vec<(Text, u32)> {
        std::iter::once(name)
            .chain(extra.iter().copied())
            .chain(lore.iter().map(String::as_str))
            .map(|line| (Text::literal(line), u32::MAX))
            .collect()
    }

    /// Enriches `lines`, whatever they are, as the tooltip of the item with this name and lore.
    fn enrich_as(lines: &mut Vec<(Text, u32)>, name: &str, lore: &[Text], database: &str) {
        let db = ItemDatabase::from_api_v3_json(database).unwrap();
        let name = Text::literal(name);
        enrich_item(lines, "id", &name, lore, &db, &mut ItemCache::default());
    }

    fn enriched(name: &str, extra: &[&str], lore: &[String]) -> Vec<(Text, u32)> {
        let mut lines = tooltip(name, extra, lore);
        enrich_as(&mut lines, name, &texts(lore), DATABASE);
        lines
    }

    fn plain(lines: &[(Text, u32)]) -> Vec<String> {
        lines.iter().map(|(text, _)| text.plain()).collect()
    }

    #[test]
    fn appends_ranges_and_the_overall_roll() {
        let lines = enriched(NAME, &[], &lore());
        assert_eq!(
            plain(&lines),
            [
                "§5Warp §7[3] [50.0%]",
                "§a+195% §7Walk Speed [45..195] (100.0%)***",
                "§c-150% §7Health Regen [-195..-105] (50.0%)",
                "§c-780 §7Health Regen [-780..-420] (0.0%)",
                "§a+25 §7Agility [25..25] (100.0%)",
                "§a+9% §7Thorns",
                "§5Mythic Wand",
                // (30 * 100% + 15 * 0% + 5 * 50%) / 50
                "Weight (Default): 65.0%",
            ]
        );
        let title = &lines[0].0;
        assert_eq!(title.style, TextStyle::default());
        assert_eq!(title.children[0].style.color.as_deref(), Some("#FFAA00"));
    }

    #[test]
    fn finds_lines_moved_by_others() {
        let lines = enriched(NAME, &["Sharpness V", "Another mod's line"], &lore());
        let lines = plain(&lines);
        assert_eq!(lines[1], "Sharpness V");
        assert_eq!(lines[3], "§a+195% §7Walk Speed [45..195] (100.0%)***");
        assert_eq!(lines[5], "§c-780 §7Health Regen [-780..-420] (0.0%)");
    }

    #[test]
    fn missing_lines_are_skipped() {
        let mut lines = tooltip(NAME, &[], &[]);
        enrich_as(&mut lines, NAME, &texts(&lore()), DATABASE);
        assert_eq!(
            plain(&lines),
            ["§5Warp §7[3] [50.0%]", "Weight (Default): 65.0%"]
        );
    }

    #[test]
    fn weights_need_a_profile_and_a_weighted_stat() {
        let other = DATABASE.replace("Warp", "Lament");
        let mut lines = tooltip("§5Lament", &[], &lore());
        enrich_as(&mut lines, "§5Lament", &texts(&lore()), &other);
        assert_eq!(lines[0].0.plain(), "§5Lament [50.0%]");
        assert_eq!(lines.len(), lore().len() + 1);

        let unweighted = ["§a+25 §7Agility", "§5Mythic Wand"].map(str::to_owned);
        let lines = enriched(NAME, &[], &unweighted);
        assert_eq!(lines.len(), unweighted.len() + 1);
    }

    #[test]
    fn unknown_items_fall_back_to_their_gauges() {
        // Drawn as components, whose colours the plain text wouldn't have.
        let colored = |text: &str, color: &str| {
            let mut style = TextStyle::default();
            style.color = Some(color.to_owned());
            Text::literal(text).with_style(style)
        };
        let gauge = |stat: &str, filled: &str, color: &str| {
            colored(stat, "white")
                .append(colored("\u{E023}\u{CFFF7}", "dark_gray"))
                .append(colored(filled, color))
        };
        let lore = [
            gauge("+40 Defence ", "\u{E011}", "yellow"),
            gauge("+9% Thorns ", "\u{E023}", "#00F000"),
            Text::literal("Mythic Wand"),
        ];
        let name = "§5Lament";
        let original: Vec<_> = std::iter::once(Text::literal(name))
            .chain(lore.iter().cloned())
            .map(|text| (text, u32::MAX))
            .collect();
        let mut lines = original.clone();
        enrich_as(&mut lines, name, &lore, DATABASE);
        // 18 of 36 stages, and a full one.
        assert_eq!(lines[0].0.plain(), "§5Lament [~75.0%]");
        let color = RollQuality::Average.argb() & 0x00FF_FFFF;
        assert_eq!(
            lines[0].0.children[0].style.color,
            Some(format!("#{color:06X}"))
        );
        assert_eq!(lines[1..], original[1..]);

        // Nothing to add the roll to.
        enrich_as(&mut Vec::new(), name, &lore, DATABASE);
    }

    #[test]
    fn other_items_are_left_alone() {
        let mut sealed = lore();
        sealed.push("§7been sealed. Take it to an §fItem Identifier".to_owned());
        for (name, lore) in [
            ("§5Unidentified Warp", lore()),
            (NAME, sealed),
            ("§5Lament", lore()),
            ("Diamond Sword", Vec::new()),
        ] {
            assert_eq!(enriched(name, &[], &lore), tooltip(name, &[], &lore));
        }
    }
}
