//! Adds roll ranges, percentages and weighted scores to the tooltips of identified items, and,
//! while Shift is held, how they compare with what is equipped.

use mod_api::text::TextStyle;
use mod_api::{ClientHost, EquipmentSlot, Hand, ItemStack, ItemTooltipEvent, Text};

use crate::core::item_cache::ItemCache;
use crate::core::item_compare::{EquipSlot, Trend, compare_items, format_diff_lines};
use crate::core::item_weights::{WeightDatabase, weighted_score};
use crate::core::items::{IdentifiedStat, StatUnit, WynnItem};
use crate::core::rolls::{
    ItemDatabase, ItemSpec, RollQuality, StatRange, StatRoll, overall_roll, stat_roll,
};
use crate::core::styled_text::StyledText;
use crate::core::text_strip::clean;
use crate::features::item_guess::ItemGuessIndex;
use crate::features::styled_text::from_mod_text;

/// The most stat changes a comparison lists.
const MAX_COMPARED_STATS: usize = 12;

/// What an item is read from.
struct ItemSource {
    id: String,
    name: Text,
    lore: Vec<Text>,
}

impl ItemSource {
    /// `None` for a stack without a name.
    fn new(host: &dyn ClientHost, stack: &ItemStack) -> Option<Self> {
        Some(Self {
            id: stack.item().id(host),
            name: stack.display_name(host)?,
            lore: stack.lore(host),
        })
    }

    fn parse<'a>(&self, items: &'a mut ItemCache) -> Option<&'a WynnItem> {
        let lore: Vec<StyledText> = self.lore.iter().map(from_mod_text).collect();
        items.get_or_parse_styled(&self.id, &from_mod_text(&self.name), &lore)
    }
}

/// The Wynncraft item in the main hand.
pub fn held_item(host: &dyn ClientHost, items: &mut ItemCache) -> Option<WynnItem> {
    let stack = host.local_held_stack(Hand::Main)?;
    ItemSource::new(host, &stack)?.parse(items).cloned()
}

/// The name of what the main hand holds, Wynncraft's or not, as the favorites know it.
pub fn held_name(host: &dyn ClientHost, items: &mut ItemCache) -> Option<String> {
    let stack = host.local_held_stack(Hand::Main)?;
    let source = ItemSource::new(host, &stack)?;
    let name = source.parse(items).map(|item| item.name.clone());
    Some(name.unwrap_or_else(|| clean(&source.name.plain())))
}

/// Whether [`add_guess_lines`] could say something of the item, without reading its lore.
pub fn is_unidentified(host: &dyn ClientHost, stack: &ItemStack) -> bool {
    stack
        .display_name_plain(host)
        .is_some_and(|name| name.contains("Unidentified"))
}

/// Appends what an unidentified box can hold.
pub fn add_guess_lines(
    host: &dyn ClientHost,
    event: &mut ItemTooltipEvent<'_>,
    index: &ItemGuessIndex,
) {
    let Some(source) = ItemSource::new(host, event.stack) else {
        return;
    };
    let lore: Vec<String> = source.lore.iter().map(Text::plain).collect();
    for line in index.tooltip_lines(&with_color_codes(&source.name), &lore) {
        let mut text = Text::literal("");
        append_colored(&mut text, line, Trend::Unchanged.argb());
        event.lines.push((text, u32::MAX));
    }
}

/// The text with its colours written as `§#rrggbbaa`, which can tell a box's rarity.
fn with_color_codes(text: &Text) -> String {
    let mut out = String::new();
    for part in from_mod_text(text).parts() {
        if let Some(color) = part.style.color {
            out.push_str(&format!("§#{:06x}ff", color & 0x00FF_FFFF));
        }
        out.push_str(&part.text);
    }
    out
}

/// Appends each stat's range and roll to its line, the overall roll to the item's name, and the
/// weighted scores at the end. An item that `db` doesn't have only gets the roll that the server's
/// own gauges show. While Shift is held, the changes from the equipped item follow.
pub fn enrich(
    host: &dyn ClientHost,
    event: &mut ItemTooltipEvent<'_>,
    db: &ItemDatabase,
    weights: &WeightDatabase,
    items: &mut ItemCache,
) {
    // Its plain form is made from this one, so there is none to fall back to.
    let Some(hovered) = ItemSource::new(host, event.stack) else {
        return;
    };
    enrich_item(event.lines, &hovered, db, weights, items);

    if !is_shift_down(host) {
        return;
    }
    let Some(item) = hovered.parse(items) else {
        return;
    };
    let Some(slot) = slot_of(&hovered.id, item) else {
        return;
    };
    let Some(worn) = equipment_slot(slot).and_then(|slot| host.local_equipment(slot)) else {
        return;
    };
    let Some(equipped) = ItemSource::new(host, &worn) else {
        return;
    };
    compare_with_equipped(event.lines, &hovered, &equipped, db, items);
}

fn is_shift_down(host: &dyn ClientHost) -> bool {
    ["key.keyboard.left.shift", "key.keyboard.right.shift"]
        .into_iter()
        .any(|key| host.is_key_down(key))
}

fn enrich_item(
    lines: &mut Vec<(Text, u32)>,
    source: &ItemSource,
    db: &ItemDatabase,
    weights: &WeightDatabase,
    items: &mut ItemCache,
) {
    if let Some(item) = source.parse(items) {
        enrich_lines(lines, item, &source.lore, db, weights);
    }
}

/// The slot of a weapon or armor piece. Armor whose name doesn't say is placed by the vanilla
/// item it is shown as.
fn slot_of(id: &str, item: &WynnItem) -> Option<EquipSlot> {
    EquipSlot::infer(item).or_else(|| {
        Some(match id.rsplit('_').next()? {
            "helmet" => EquipSlot::Helmet,
            "chestplate" => EquipSlot::Chestplate,
            "leggings" => EquipSlot::Leggings,
            "boots" => EquipSlot::Boots,
            _ => return None,
        })
    })
}

/// `None` for accessories, which aren't in any of the game's equipment slots.
fn equipment_slot(slot: EquipSlot) -> Option<EquipmentSlot> {
    match slot {
        EquipSlot::Weapon => Some(EquipmentSlot::MainHand),
        EquipSlot::Helmet => Some(EquipmentSlot::Head),
        EquipSlot::Chestplate => Some(EquipmentSlot::Chest),
        EquipSlot::Leggings => Some(EquipmentSlot::Legs),
        EquipSlot::Boots => Some(EquipmentSlot::Feet),
        EquipSlot::Ring | EquipSlot::Bracelet | EquipSlot::Necklace => None,
    }
}

/// Appends the comparison of `hovered` with `equipped`, which is in the slot `hovered` goes in,
/// unless they are the same item or either one isn't an identified Wynncraft item.
fn compare_with_equipped(
    lines: &mut Vec<(Text, u32)>,
    hovered: &ItemSource,
    equipped: &ItemSource,
    db: &ItemDatabase,
    items: &mut ItemCache,
) {
    if hovered.name == equipped.name && hovered.lore == equipped.lore {
        return;
    }
    // Cloned, as reading the other one needs the cache again.
    let Some(candidate) = hovered.parse(items).cloned() else {
        return;
    };
    let Some(worn) = equipped.parse(items) else {
        return;
    };
    // The main hand may hold something else than a weapon.
    if slot_of(&hovered.id, &candidate) == Some(EquipSlot::Weapon)
        && slot_of(&equipped.id, worn) != Some(EquipSlot::Weapon)
    {
        return;
    }
    append_comparison(lines, &candidate, worn, db);
}

/// Appends a header naming `equipped`, then what changes if `hovered` replaces it: the overall
/// roll, level, powder slots and the largest stat changes.
fn append_comparison(
    lines: &mut Vec<(Text, u32)>,
    hovered: &WynnItem,
    equipped: &WynnItem,
    db: &ItemDatabase,
) {
    if !hovered.identified || !equipped.identified {
        return;
    }
    let mut comparison = compare_items(hovered, equipped, Some(db));
    comparison
        .stats
        .retain(|stat| stat.trend != Trend::Unchanged);
    // Stable, so equal changes keep the tooltip's order.
    comparison
        .stats
        .sort_by_key(|stat| std::cmp::Reverse(stat.delta.unsigned_abs()));
    let hidden = comparison.stats.len().saturating_sub(MAX_COMPARED_STATS);
    comparison.stats.truncate(MAX_COMPARED_STATS);

    let mut push = |text: String, argb: u32| {
        let mut line = Text::literal("");
        append_colored(&mut line, text, argb);
        lines.push((line, u32::MAX));
    };
    let neutral = Trend::Unchanged.argb();
    push(format!("vs Equipped: {}", equipped.name), neutral);
    let changes = format_diff_lines(&comparison);
    if changes.is_empty() {
        push("No stat changes".to_owned(), neutral);
    }
    for change in changes {
        push(change.text, change.trend.argb());
    }
    if hidden > 0 {
        push(format!("+{hidden} more"), neutral);
    }
}

/// `lines` is the whole tooltip, name first, of `item`, which was read from this `lore`.
fn enrich_lines(
    lines: &mut Vec<(Text, u32)>,
    item: &WynnItem,
    lore: &[Text],
    db: &ItemDatabase,
    weights: &WeightDatabase,
) {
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

    // The built-in presets stand in for an item that `weights` doesn't have.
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
    append_colored(line, suffix, quality.argb());
}

/// Like [`append`], in the colour `argb` without its alpha.
fn append_colored(line: &mut Text, suffix: String, argb: u32) {
    let mut style = TextStyle::default();
    style.color = Some(format!("#{:06X}", argb & 0x00FF_FFFF));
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

    fn source(id: &str, name: &str, lore: Vec<Text>) -> ItemSource {
        ItemSource {
            id: id.to_owned(),
            name: Text::literal(name),
            lore,
        }
    }

    /// A weapon or armor piece with these lore lines.
    fn gear(id: &str, name: &str, lore: &[&str]) -> ItemSource {
        source(id, name, lore.iter().copied().map(Text::literal).collect())
    }

    fn compared(hovered: &ItemSource, equipped: &ItemSource) -> Vec<(Text, u32)> {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let mut lines = Vec::new();
        compare_with_equipped(
            &mut lines,
            hovered,
            equipped,
            &db,
            &mut ItemCache::default(),
        );
        lines
    }

    /// The text and colour of each line of a comparison.
    fn colored(lines: &[(Text, u32)]) -> Vec<(String, String)> {
        lines
            .iter()
            .map(|(text, _)| {
                let color = text.children[0].style.color.clone().unwrap();
                (text.plain(), color)
            })
            .collect()
    }

    fn expected(lines: &[(&str, &str)]) -> Vec<(String, String)> {
        lines
            .iter()
            .map(|&(text, color)| (text.to_owned(), color.to_owned()))
            .collect()
    }

    const GREEN: &str = "#55FF55";
    const RED: &str = "#FF5555";
    const GRAY: &str = "#AAAAAA";

    #[test]
    fn a_box_name_keeps_its_rarity_color() {
        let mut style = TextStyle::default();
        style.color = Some("#AA00AA".to_owned());
        let name = Text::literal("").append(Text::literal("Unidentified Bow").with_style(style));
        let coded = with_color_codes(&name);
        assert_eq!(coded, "§#aa00aaffUnidentified Bow");
        let lore = ["Lv. Range: 88-92".to_owned()];
        let found = crate::features::item_guess::parse_unidentified_box(&coded, &lore);
        assert_eq!(found.unwrap().rarity, crate::core::items::Rarity::Mythic);
    }

    #[test]
    fn compares_weapons_with_colored_changes() {
        let hovered = gear(
            "id",
            NAME,
            &[
                "§a+195% §7Walk Speed",
                "§c-150% §7Health Regen",
                "§5Mythic Wand",
            ],
        );
        let equipped = gear(
            "id",
            "§5Lament",
            &[
                "§a+100% §7Walk Speed",
                "§c-105% §7Health Regen",
                "§a+25 §7Agility",
                "§5Mythic Wand",
            ],
        );
        assert_eq!(
            colored(&compared(&hovered, &equipped)),
            expected(&[
                ("vs Equipped: Lament", GRAY),
                ("Walk Speed +95%", GREEN),
                ("Health Regen -45%", RED),
                ("Agility -25 (lost)", RED),
            ])
        );
    }

    #[test]
    fn shows_the_overall_roll_when_both_have_one() {
        let lore = |speed| [speed, "§5Mythic Wand"];
        let hovered = gear("id", NAME, &lore("§a+195% §7Walk Speed"));
        let equipped = gear("id", NAME, &lore("§a+45% §7Walk Speed"));
        let lines = colored(&compared(&hovered, &equipped));
        assert_eq!(
            lines[1],
            (
                "Overall Roll +100.0% (0.0% → 100.0%)".to_owned(),
                GREEN.to_owned()
            )
        );
    }

    #[test]
    fn lists_only_the_largest_changes() {
        let stats: Vec<String> = (1..=15).map(|i| format!("§a+{i} §7Stat{i}")).collect();
        let mut lore: Vec<&str> = stats.iter().map(String::as_str).collect();
        lore.push("§5Mythic Wand");
        let lines = plain(&compared(
            &gear("id", "§5New", &lore),
            &gear("id", "§5Old", &["§5Mythic Wand"]),
        ));
        assert_eq!(lines.len(), MAX_COMPARED_STATS + 2);
        assert_eq!(lines[1], "Stat15 +15 (new)");
        assert_eq!(lines[MAX_COMPARED_STATS], "Stat4 +4 (new)");
        assert_eq!(lines.last().unwrap(), "+3 more");
    }

    #[test]
    fn maps_slots_to_equipment() {
        let mut items = ItemCache::default();
        for (name, id, slot) in [
            ("Leather Helmet", "minecraft:stone", EquipmentSlot::Head),
            (
                "Leather Chestplate",
                "minecraft:stone",
                EquipmentSlot::Chest,
            ),
            ("Leather Leggings", "minecraft:stone", EquipmentSlot::Legs),
            ("Leather Boots", "minecraft:stone", EquipmentSlot::Feet),
            // Named for nothing, so the vanilla item tells.
            (
                "Crucible",
                "minecraft:golden_chestplate",
                EquipmentSlot::Chest,
            ),
        ] {
            let armor = gear(id, name, &["§a+25 §7Agility", "§5Mythic Item"]);
            let item = armor.parse(&mut items).unwrap();
            assert_eq!(slot_of(id, item).and_then(equipment_slot), Some(slot));
        }
        let wand = gear("id", NAME, &["§5Mythic Wand"]);
        let item = wand.parse(&mut items).unwrap();
        assert_eq!(
            slot_of("id", item).and_then(equipment_slot),
            Some(EquipmentSlot::MainHand)
        );
        assert_eq!(equipment_slot(EquipSlot::Ring), None);
    }

    #[test]
    fn skips_the_equipped_item_itself_and_what_cannot_be_compared() {
        let wand = || gear("id", NAME, &["§a+195% §7Walk Speed", "§5Mythic Wand"]);
        assert_eq!(compared(&wand(), &wand()), []);
        for equipped in [
            gear("id", "Diamond Sword", &[]),
            gear("id", "§5Unidentified Warp", &["§5Mythic Wand"]),
            gear("id", "Leather Boots", &["§a+25 §7Agility", "§5Mythic Item"]),
        ] {
            assert_eq!(compared(&wand(), &equipped), []);
        }
    }

    /// Enriches `lines`, whatever they are, as the tooltip of the item with this name and lore.
    fn enrich_as(lines: &mut Vec<(Text, u32)>, name: &str, lore: &[Text], database: &str) {
        let db = ItemDatabase::from_api_v3_json(database).unwrap();
        let source = source("id", name, lore.to_vec());
        let weights = WeightDatabase::default();
        enrich_item(lines, &source, &db, &weights, &mut ItemCache::default());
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
    fn scores_with_the_shared_weights() {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let mut weights = WeightDatabase::default();
        weights
            .merge_athena_json(r#"{"nori": {"Warp": {"Main": {"walkSpeed": 1.0}}}}"#)
            .unwrap();
        let mut items = ItemCache::default();
        let mut lines = tooltip(NAME, &[], &lore());
        let hovered = source("id", NAME, texts(&lore()));
        enrich_item(&mut lines, &hovered, &db, &weights, &mut items);
        let lines = plain(&lines);
        assert_eq!(lines.last().unwrap(), "Weight (Main (Nori)): 100.0%");
        assert!(
            !lines
                .iter()
                .any(|line| line.starts_with("Weight (Default)"))
        );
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
