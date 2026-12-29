//! Adds roll ranges and percentages to the tooltips of identified items.

use mod_api::text::TextStyle;
use mod_api::{ClientHost, ItemTooltipEvent, Text};

use crate::core::item_cache::ItemCache;
use crate::core::items::{IdentifiedStat, StatUnit, WynnItem};
use crate::core::rolls::{
    ItemDatabase, ItemSpec, RollQuality, StatRange, StatRoll, overall_roll, stat_roll,
};
use crate::core::text_strip::clean;

/// Appends each stat's range and roll to its line, and the overall roll to the item's name.
pub fn enrich(
    host: &dyn ClientHost,
    event: &mut ItemTooltipEvent<'_>,
    db: &ItemDatabase,
    items: &mut ItemCache,
) {
    let Some(name) = event.stack.display_name_plain(host) else {
        return;
    };
    let lore: Vec<String> = event
        .stack
        .lore(host)
        .iter()
        .map(|line| line.plain())
        .collect();
    let id = event.stack.item().id(host);
    if let Some(item) = items.get_or_parse(&id, &name, &lore) {
        enrich_lines(event.lines, item, &lore, db);
    }
}

/// `lines` is the whole tooltip, name first, of `item`, which was read from this `lore`.
fn enrich_lines(lines: &mut [(Text, u32)], item: &WynnItem, lore: &[String], db: &ItemDatabase) {
    if !item.identified {
        return;
    }
    let Some(spec) = db.get(&item.name) else {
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
fn find_line(lines: &[(Text, u32)], lore: &[String], lore_index: usize) -> Option<usize> {
    let wanted = clean(lore.get(lore_index)?);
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
    use crate::core::items;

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

    /// The tooltip the game builds, with `extra` between the name and the lore.
    fn tooltip(name: &str, extra: &[&str], lore: &[String]) -> Vec<(Text, u32)> {
        std::iter::once(name)
            .chain(extra.iter().copied())
            .chain(lore.iter().map(String::as_str))
            .map(|line| (Text::literal(line), u32::MAX))
            .collect()
    }

    fn enriched(name: &str, extra: &[&str], lore: &[String]) -> Vec<(Text, u32)> {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let mut lines = tooltip(name, extra, lore);
        if let Some(item) = items::parse(name, lore) {
            enrich_lines(&mut lines, &item, lore, &db);
        }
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
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let mut lines = tooltip(NAME, &[], &[]);
        let item = items::parse(NAME, &lore()).unwrap();
        enrich_lines(&mut lines, &item, &lore(), &db);
        assert_eq!(plain(&lines), ["§5Warp §7[3] [50.0%]"]);
        enrich_lines(&mut [], &item, &lore(), &db);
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
