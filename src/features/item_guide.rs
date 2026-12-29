//! Item sharing in chat, and the fullscreen Item Guide, a browser of the API's item database.
//!
//! [`ItemDatabase`] can't be listed and only keeps rarities and identification ranges, so the
//! guide reads the database's JSON itself. Level, attack speed and base stats show when that JSON
//! has them.

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::HashSet;

use mod_api::{DrawContext, Flow};

use crate::core::item_encoding::{self, Element, EncodedItem, Identification};
use crate::core::items::{ItemKind, Rarity, StatUnit, WynnItem};
use crate::core::json::{self, JsonValue};
use crate::core::rolls::{
    ItemDatabase, ItemSpec, StatRange, canonical_stat_name, overall_roll, stat_roll,
};
use crate::core::search::SearchBox;
use crate::features::config_store::data_dir;
use crate::features::ui_theme;

/// The file [`crate::features::api_sync`] caches the item database in.
const CACHE_FILE: &str = "items_cache.json";

/// How many identifications a shared item's summary lists.
const SHARED_STATS: usize = 8;

/// Converts a piece of gear to Wynntils' chat share string, or `None` for any other item and for
/// unidentified or crafted ones, whose stats a name doesn't stand for.
///
/// The name is spelt as in `db`, if it knows the item. Tooltips don't say which powders are in the
/// slots, so none are shared.
pub fn encode_wynn_item(item: &WynnItem, db: Option<&ItemDatabase>) -> Option<String> {
    let gear = matches!(
        item.kind,
        ItemKind::Weapon | ItemKind::Armour | ItemKind::Accessory
    );
    if !gear || !item.identified || item.name.is_empty() {
        return None;
    }
    let name = db
        .and_then(|db| db.get(&item.name))
        .map_or(&item.name, |spec| &spec.name);
    let encoded = EncodedItem {
        name: name.clone(),
        rerolls: item.rerolls,
        shiny: item
            .shiny_stat
            .as_ref()
            .map(|shiny| item_encoding::ShinyStat {
                name: shiny.name.clone(),
                count: shiny.count,
            }),
        powders: Vec::new(),
        identifications: item
            .stats
            .iter()
            .map(|stat| Identification {
                name: stat.name.clone(),
                unit: stat.unit,
                value: stat.value,
            })
            .collect(),
    };
    Some(item_encoding::encode(&encoded))
}

/// The chat lines that describe a shared item: its name, roll, first stats, powders and rerolls.
///
/// The item comes from another player, so formatting codes and control characters are dropped
/// from its names.
pub fn format_shared_item(encoded: &EncodedItem, db: Option<&ItemDatabase>) -> Vec<String> {
    let spec = db.and_then(|db| db.get(&encoded.name));
    let rolls: Vec<_> = spec
        .map(|spec| {
            let rate = |id: &Identification| Some(stat_roll(id.value, range_of(spec, id)?));
            encoded.identifications.iter().filter_map(rate).collect()
        })
        .unwrap_or_default();

    let mut title = String::new();
    if encoded.shiny.is_some() {
        title.push_str("Shiny ");
    }
    title.push_str(&printable(&encoded.name));
    if let Some(rarity) = spec.and_then(|spec| spec.rarity.as_deref()) {
        title.push_str(&format!(" ({})", capitalized(rarity)));
    }
    if let Some((percent, _)) = overall_roll(&rolls) {
        title.push_str(&format!(" [{percent:.1}%]"));
    }

    let mut lines = vec![title];
    if let Some(shiny) = &encoded.shiny {
        lines.push(format!("{}: {}", printable(&shiny.name), shiny.count));
    }
    for id in encoded.identifications.iter().take(SHARED_STATS) {
        let suffix = unit_suffix(id.unit);
        lines.push(format!("{:+}{suffix} {}", id.value, printable(&id.name)));
    }
    let hidden = encoded.identifications.len().saturating_sub(SHARED_STATS);
    if hidden > 0 {
        lines.push(format!("+{hidden} more"));
    }
    if !encoded.powders.is_empty() {
        let powders: Vec<String> = encoded
            .powders
            .iter()
            .map(|powder| format!("{} {}", element_name(powder.element), powder.tier))
            .collect();
        lines.push(format!("Powders: {}", powders.join(", ")));
    }
    if let Some(rerolls) = encoded.rerolls {
        lines.push(format!("Rerolls: {rerolls}"));
    }
    lines
}

/// The database prefixes a raw amount with `Raw` where a percentage of the same name exists.
fn range_of(spec: &ItemSpec, id: &Identification) -> Option<StatRange> {
    let raw = (id.unit == StatUnit::Raw)
        .then(|| spec.range_for(&format!("Raw {}", id.name)))
        .flatten();
    raw.or_else(|| spec.range_for(&id.name))
}

fn unit_suffix(unit: StatUnit) -> &'static str {
    match unit {
        StatUnit::Percent => "%",
        StatUnit::Per3s => "/3s",
        StatUnit::Per4s => "/4s",
        StatUnit::Per5s => "/5s",
        StatUnit::Tier => " tier",
        StatUnit::Raw => "",
    }
}

fn element_name(element: Element) -> &'static str {
    match element {
        Element::Earth => "Earth",
        Element::Thunder => "Thunder",
        Element::Water => "Water",
        Element::Fire => "Fire",
        Element::Air => "Air",
    }
}

/// `text` without `§` formatting codes and control characters.
fn printable(text: &str) -> String {
    let mut chars = text.chars();
    let mut out = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The rarity chips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RarityFilter {
    #[default]
    All,
    Mythic,
    Fabled,
    Legendary,
    Rare,
    Unique,
    Set,
}

impl RarityFilter {
    const ALL: [Self; 7] = [
        Self::All,
        Self::Mythic,
        Self::Fabled,
        Self::Legendary,
        Self::Rare,
        Self::Unique,
        Self::Set,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Mythic => "Mythic",
            Self::Fabled => "Fabled",
            Self::Legendary => "Legendary",
            Self::Rare => "Rare",
            Self::Unique => "Unique",
            Self::Set => "Set",
        }
    }

    fn accepts(self, rarity: Option<&str>) -> bool {
        self == Self::All || rarity.is_some_and(|r| r.eq_ignore_ascii_case(self.label()))
    }
}

/// The category chips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CategoryFilter {
    #[default]
    All,
    Weapon,
    Armour,
    Accessory,
}

impl CategoryFilter {
    const ALL: [Self; 4] = [Self::All, Self::Weapon, Self::Armour, Self::Accessory];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Weapon => "Weapon",
            Self::Armour => "Armour",
            Self::Accessory => "Accessory",
        }
    }

    fn accepts(self, category: &str) -> bool {
        self == Self::All || category.eq_ignore_ascii_case(self.label())
    }
}

/// One item of the guide.
#[derive(Clone, Debug, PartialEq, Eq)]
struct GuideEntry {
    name: String,
    /// Lowercase.
    rarity: Option<String>,
    /// The API's `type`, capitalized.
    category: String,
    level: Option<i64>,
    attack_speed: Option<String>,
    base: Vec<(String, StatRange)>,
    identifications: Vec<(String, StatRange)>,
    /// The name and the stats' names, lowercase, one per line.
    search_text: String,
}

impl GuideEntry {
    fn new(name: &str, item: &JsonValue) -> Self {
        let text = |key| item.get(key).and_then(JsonValue::as_str);
        let ranges = |key| -> Vec<(String, StatRange)> {
            item.get(key)
                .and_then(JsonValue::as_object)
                .unwrap_or_default()
                .iter()
                .filter_map(|(key, value)| Some((canonical_stat_name(key), range_from(value)?)))
                .collect()
        };
        let identifications = ranges("identifications");
        let mut search_text = name.to_lowercase();
        for (stat, _) in &identifications {
            search_text.push('\n');
            search_text.push_str(&stat.to_lowercase());
        }
        Self {
            name: printable(name),
            rarity: text("rarity")
                .or_else(|| text("tier"))
                .map(str::to_lowercase)
                // An ingredient's `tier` is its number of stars.
                .filter(|rarity| !rarity.starts_with("tier_")),
            category: capitalized(text("type").unwrap_or("unknown")),
            level: item
                .get("requirements")
                .and_then(|requirements| requirements.get("level"))
                .and_then(JsonValue::as_i64),
            attack_speed: text("attackSpeed").map(speed_name),
            base: ranges("base"),
            identifications,
            search_text,
        }
    }

    fn color(&self) -> u32 {
        self.rarity
            .as_deref()
            .and_then(Rarity::from_str_insensitive)
            .filter(|&rarity| rarity != Rarity::Normal)
            .map_or(TEXT, |rarity| rarity.highlight_argb() | OPAQUE)
    }

    /// The lines of the detail panel, with their colours.
    fn details(&self) -> Vec<(String, u32)> {
        let rarity = self.rarity.as_deref().map(capitalized);
        let kind = match rarity {
            Some(rarity) => format!("{rarity} {}", self.category),
            None => self.category.clone(),
        };
        let mut lines = vec![(self.name.clone(), self.color()), (kind, DIMMED)];
        if let Some(level) = self.level {
            lines.push((format!("Combat Level: {level}"), TEXT));
        }
        if let Some(speed) = &self.attack_speed {
            lines.push((format!("Attack Speed: {speed}"), TEXT));
        }
        for (title, stats) in [
            ("Base Stats", &self.base),
            ("Identifications", &self.identifications),
        ] {
            if stats.is_empty() {
                continue;
            }
            lines.push((String::new(), TEXT));
            lines.push((title.to_owned(), HIGHLIGHT));
            for (name, range) in stats {
                let line = format!("{name}: [{} .. {}]", range.min, range.max);
                lines.push((line, TEXT));
            }
        }
        lines
    }
}

/// A `{"min": 1, "max": 2}` range, or a bare number for a fixed value.
fn range_from(value: &JsonValue) -> Option<StatRange> {
    let int = |value: &JsonValue| i32::try_from(value.as_i64()?).ok();
    let end = |key| value.get(key).and_then(int);
    match int(value) {
        Some(fixed) => Some(StatRange {
            min: fixed,
            max: fixed,
        }),
        None => Some(StatRange {
            min: end("min")?,
            max: end("max")?,
        }),
    }
}

/// `veryFast` or `very_fast` to `Very Fast`.
fn speed_name(key: &str) -> String {
    canonical_stat_name(key)
        .split(['_', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| capitalized(&word.to_lowercase()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every item of an answer of `/v3/item/database`, sorted by name. Items sharing a display name
/// are told apart as [`ItemDatabase`] does: equipment keeps it, the others take their
/// `internalName`.
fn read_entries(json: &str) -> Result<Vec<GuideEntry>, String> {
    let document = json::parse(json)?;
    let root = document.get("results").unwrap_or(&document);
    let mut listings: Vec<(&str, &JsonValue)> = match root {
        JsonValue::Object(members) => members
            .iter()
            .map(|(name, item)| (name.as_str(), item))
            .collect(),
        JsonValue::Array(items) => items
            .iter()
            .filter_map(|item| {
                let name = item.get("displayName").or_else(|| item.get("name"))?;
                Some((name.as_str()?, item))
            })
            .collect(),
        _ => Vec::new(),
    };
    listings.retain(|(_, item)| item.as_object().is_some());
    if listings.is_empty() {
        return Err("no items in the item database".to_owned());
    }

    let internal = |item: &JsonValue| {
        let name = item.get("internalName").and_then(JsonValue::as_str);
        name.map(str::to_owned)
    };
    // Stable, so the API's order settles what is left.
    listings.sort_by_key(|&(name, item)| {
        let kind = item.get("type").and_then(JsonValue::as_str);
        let equipment = !matches!(kind, Some("ingredient" | "material"));
        let own_name = internal(item).is_none_or(|internal| internal == name);
        Reverse((equipment, own_name))
    });

    let mut taken = HashSet::with_capacity(listings.len());
    let mut entries = Vec::with_capacity(listings.len());
    for (name, item) in listings {
        if taken.insert(name.to_lowercase()) {
            entries.push(GuideEntry::new(name, item));
        } else if let Some(internal) = internal(item)
            && taken.insert(internal.to_lowercase())
        {
            entries.push(GuideEntry::new(&internal, item));
        }
    }
    entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
    Ok(entries)
}

const LEFT_BUTTON: i32 = 0;
/// GLFW's modifier bits.
const CONTROL: u32 = 2;
const ALT: u32 = 4;

const BAR_HEIGHT: f32 = 14.0;
const SEARCH_RECT: [f32; 4] = [4.0, BAR_HEIGHT + 3.0, 200.0, 14.0];
const RARITY_TOP: f32 = 35.0;
const CATEGORY_TOP: f32 = 51.0;
const CHIP_HEIGHT: f32 = 13.0;
const PANELS_TOP: f32 = 68.0;
const ROW_HEIGHT: f32 = 11.0;
const LINE_HEIGHT: f32 = 10.0;
/// Rows a wheel notch scrolls.
const WHEEL_ROWS: f64 = 3.0;

const SELECTED: u32 = 0x60D9_A441;
const HOVERED: u32 = ui_theme::HIGHLIGHT;
const TEXT: u32 = ui_theme::TEXT_PRIMARY;
const DIMMED: u32 = ui_theme::TEXT_MUTED;
const HIGHLIGHT: u32 = ui_theme::TEXT_GOLD;
const OPAQUE: u32 = 0xFF00_0000;

const LEGEND: &str =
    "[Type] Search  [Up/Down/PgUp/PgDn] Select  [Scroll] Browse  [Esc] Clear/Close";

/// The state of the Item Guide screen, kept while it is closed.
///
/// `viewport` in the input methods is the GUI's size in GUI pixels, as `DrawContext::size`.
#[derive(Debug)]
pub struct ItemGuideScreen {
    entries: Vec<GuideEntry>,
    /// Indexes of the entries the search and the chips keep.
    visible: Vec<usize>,
    search: SearchBox,
    rarity: RarityFilter,
    category: CategoryFilter,
    /// Position in `visible`.
    selected: usize,
    /// First row of the list shown.
    scroll: usize,
    /// First line of the detail panel shown.
    detail_scroll: usize,
    /// Of the last frame or pointer input, for what keys scroll.
    viewport: Cell<[f32; 2]>,
}

impl Default for ItemGuideScreen {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            visible: Vec::new(),
            search: SearchBox::default(),
            rarity: RarityFilter::All,
            category: CategoryFilter::All,
            selected: 0,
            scroll: 0,
            detail_scroll: 0,
            viewport: Cell::new([640.0, 360.0]),
        }
    }
}

impl ItemGuideScreen {
    /// Replaces the items with those of an answer of `/v3/item/database`, and returns how many
    /// there are. The current ones are kept if it can't be read.
    pub fn load_json(&mut self, json: &str) -> Result<usize, String> {
        self.entries = read_entries(json)?;
        self.refilter();
        Ok(self.entries.len())
    }

    /// [`load_json`](Self::load_json) from the database cached on disk.
    pub fn load_cached(&mut self) -> Result<usize, String> {
        let json = std::fs::read_to_string(data_dir().join(CACHE_FILE))
            .map_err(|err| format!("Item database not downloaded yet: {err}"))?;
        self.load_json(&json)
    }

    pub fn is_loaded(&self) -> bool {
        !self.entries.is_empty()
    }

    /// [`draw_at`](Self::draw_at) without a pointer: nothing is shown as hovered.
    #[cfg(test)]
    pub fn draw(&self, draw: &mut dyn DrawContext) {
        self.draw_at(draw, [-1.0, -1.0]);
    }

    /// `mouse` is in GUI pixels, as `ScreenView::mouse`.
    pub fn draw_at(&self, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let size = draw.size();
        self.viewport.set(size);
        draw.fill([0.0, 0.0, size[0], size[1]], ui_theme::BG_DARK);
        ui_theme::draw_ornate_panel(draw, [0.0, 0.0, size[0], size[1]]);
        let title = format!(
            "Item Guide - {} of {} items",
            self.visible.len(),
            self.entries.len()
        );
        let bar = [2.0, 2.0, size[0] - 4.0, BAR_HEIGHT - 2.0];
        ui_theme::draw_header_bar(draw, bar, &title);
        draw_footer(draw, size, LEGEND);

        self.draw_search(draw);
        for (filter, rect) in rarity_chips() {
            let hovered = contains(rect, mouse);
            ui_theme::draw_toggle_pill(draw, rect, filter.label(), filter == self.rarity, hovered);
        }
        for (filter, rect) in category_chips() {
            let hovered = contains(rect, mouse);
            let on = filter == self.category;
            ui_theme::draw_toggle_pill(draw, rect, filter.label(), on, hovered);
        }
        self.draw_list(draw, size, mouse);
        self.draw_details(draw, size);
    }

    fn draw_search(&self, draw: &mut dyn DrawContext) {
        let [x, y, width, height] = SEARCH_RECT;
        let frame = [x - 1.0, y - 1.0, width + 2.0, height + 2.0];
        draw.fill(SEARCH_RECT, ui_theme::BG_TROUGH);
        ui_theme::draw_outline(draw, frame, ui_theme::BORDER_GOLD);
        let text = self.search.text();
        // The end of a long text is what shows, where it is typed.
        let mut shown = text;
        while draw.text_width(shown) > width - 8.0 {
            let mut chars = shown.chars();
            chars.next();
            shown = chars.as_str();
        }
        if text.is_empty() {
            draw.text("Search name or stat", [x + 3.0, y + 3.0], DIMMED, false);
        } else {
            draw.text(shown, [x + 3.0, y + 3.0], TEXT, false);
        }
        let before: String = text.chars().take(self.search.cursor()).collect();
        let hidden = draw.text_width(text) - draw.text_width(shown);
        let caret = (draw.text_width(&before) - hidden).max(0.0);
        draw.fill([x + 3.0 + caret, y + 2.0, 1.0, height - 4.0], TEXT);
    }

    fn draw_list(&self, draw: &mut dyn DrawContext, size: [f32; 2], mouse: [f32; 2]) {
        let [x, y, width, height] = list_rect(size);
        draw_panel(draw, [x, y, width, height]);
        if self.visible.is_empty() {
            let message = if self.entries.is_empty() {
                "Item database not loaded"
            } else {
                "No matching items"
            };
            draw_clipped(draw, message, [x + 3.0, y + 2.0], width - 6.0, DIMMED);
            return;
        }
        // The window may have shrunk since the last input.
        let start = self.scroll.min(self.max_scroll(size));
        let shown = self.visible.iter().enumerate().skip(start).take(rows(size));
        for (row, (position, &index)) in shown.enumerate() {
            let top = y + row as f32 * ROW_HEIGHT;
            let rect = [x, top, width, ROW_HEIGHT];
            draw_row(draw, rect, position == self.selected, contains(rect, mouse));
            let entry = &self.entries[index];
            let at = [x + 4.0, top + 2.0];
            draw_clipped(draw, &entry.name, at, width - 7.0, entry.color());
        }
    }

    fn draw_details(&self, draw: &mut dyn DrawContext, size: [f32; 2]) {
        let [x, y, width, height] = detail_rect(size);
        draw_panel(draw, [x, y, width, height]);
        let Some(entry) = self.selected_entry() else {
            return;
        };
        let lines = entry.details();
        let start = self.detail_scroll.min(max_detail_scroll(lines.len(), size));
        let shown = lines.iter().skip(start).take(detail_rows(size));
        for (row, (line, color)) in shown.enumerate() {
            let at = [x + 4.0, y + 3.0 + row as f32 * LINE_HEIGHT];
            // An empty line sets a section apart.
            if line.is_empty() {
                ui_theme::draw_divider(draw, [at[0], at[1] + 4.0], (width - 8.0).max(0.0));
                continue;
            }
            draw_clipped(draw, line, at, width - 8.0, *color);
        }
    }

    /// The left button picks a chip or a row.
    pub fn mouse_pressed(&mut self, mouse: [f32; 2], button: i32, viewport: [f32; 2]) -> Flow {
        if button != LEFT_BUTTON {
            return Flow::Continue;
        }
        self.viewport.set(viewport);
        if let Some((filter, _)) = rarity_chips().find(|(_, rect)| contains(*rect, mouse)) {
            self.rarity = filter;
            self.refilter();
        } else if let Some((filter, _)) = category_chips().find(|(_, r)| contains(*r, mouse)) {
            self.category = filter;
            self.refilter();
        } else if contains(list_rect(viewport), mouse) {
            let row = ((mouse[1] - PANELS_TOP) / ROW_HEIGHT) as usize;
            let position = self.scroll.min(self.max_scroll(viewport)) + row;
            if row < rows(viewport) && position < self.visible.len() {
                self.select(position);
            }
        }
        Flow::Cancel
    }

    /// Scrolls the detail panel if the mouse is over it, else the list. Positive is up.
    pub fn mouse_scrolled(&mut self, mouse: [f32; 2], delta_y: f64, viewport: [f32; 2]) -> Flow {
        self.viewport.set(viewport);
        let delta = (-delta_y * WHEEL_ROWS).round() as isize;
        if contains(detail_rect(viewport), mouse) {
            let lines = self.selected_entry().map_or(0, |e| e.details().len());
            let max = max_detail_scroll(lines, viewport);
            self.detail_scroll = self.detail_scroll.saturating_add_signed(delta).min(max);
        } else {
            let max = self.max_scroll(viewport);
            self.scroll = self.scroll.min(max).saturating_add_signed(delta).min(max);
        }
        Flow::Cancel
    }

    /// `key` is the game's name of the key. Escape clears the search; without one it is left to
    /// the game, which closes the screen. No other key reaches the game, as they may be typing.
    pub fn key_pressed(&mut self, key: &str, modifiers: u32) -> Flow {
        let key = key.strip_prefix("key.keyboard.").unwrap_or(key);
        // AltGr is Control and Alt on some systems, and types characters.
        let control = modifiers & (CONTROL | ALT) == CONTROL;
        let page = rows(self.viewport.get()).max(1) as isize;
        match key {
            "escape" if self.search.text().is_empty() => return Flow::Continue,
            "escape" => self.edit(SearchBox::clear),
            "backspace" if control => self.edit(SearchBox::backspace_word),
            "backspace" => self.edit(SearchBox::backspace),
            "delete" => self.edit(SearchBox::delete),
            "u" if control => self.edit(SearchBox::clear),
            "a" if control => self.search.select_all(),
            "left" => self.search.move_left(),
            "right" => self.search.move_right(),
            "home" => self.search.move_home(),
            "end" => self.search.move_end(),
            "up" => self.move_selection(-1),
            "down" => self.move_selection(1),
            "page.up" => self.move_selection(-page),
            "page.down" => self.move_selection(page),
            _ => {}
        }
        Flow::Cancel
    }

    /// Shows the next category, or the previous one.
    pub fn cycle_category(&mut self, forward: bool) -> Flow {
        let all = CategoryFilter::ALL;
        let current = all.iter().position(|&filter| filter == self.category);
        let step = if forward { 1 } else { all.len() - 1 };
        self.category = all[(current.unwrap_or(0) + step) % all.len()];
        self.refilter();
        Flow::Cancel
    }

    /// Scrolls the details by wheel notches, wherever the pointer is.
    pub fn scroll_details(&mut self, delta_y: f64, viewport: [f32; 2]) -> Flow {
        let [x, y, ..] = detail_rect(viewport);
        self.mouse_scrolled([x, y], delta_y, viewport)
    }

    pub fn char_typed(&mut self, c: char) -> Flow {
        self.edit(|search| {
            // The box only types once focused.
            search.focus();
            search.insert_char(c);
        });
        Flow::Cancel
    }

    /// Changes the search text, and filters again if it did change.
    fn edit(&mut self, change: impl FnOnce(&mut SearchBox)) {
        let before = self.search.text().to_owned();
        change(&mut self.search);
        if self.search.text() != before {
            self.refilter();
        }
    }

    fn refilter(&mut self) {
        let needle = self.search.text().trim().to_lowercase();
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                self.rarity.accepts(entry.rarity.as_deref())
                    && self.category.accepts(&entry.category)
                    && entry.search_text.contains(&needle)
            })
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
        self.scroll = 0;
        self.detail_scroll = 0;
    }

    fn selected_entry(&self) -> Option<&GuideEntry> {
        let index = *self.visible.get(self.selected)?;
        self.entries.get(index)
    }

    fn select(&mut self, position: usize) {
        if position != self.selected {
            self.selected = position;
            self.detail_scroll = 0;
        }
    }

    /// Moves the selection, and the list so that it shows.
    fn move_selection(&mut self, by: isize) {
        let Some(last) = self.visible.len().checked_sub(1) else {
            return;
        };
        self.select(self.selected.saturating_add_signed(by).min(last));
        let rows = rows(self.viewport.get()).max(1);
        let lowest = (self.selected + 1).saturating_sub(rows);
        self.scroll = self.scroll.clamp(lowest, self.selected);
    }

    fn max_scroll(&self, viewport: [f32; 2]) -> usize {
        self.visible.len().saturating_sub(rows(viewport))
    }
}

fn list_rect([width, height]: [f32; 2]) -> [f32; 4] {
    let left = (width * 0.4).min(220.0).floor();
    let tall = (height - PANELS_TOP - BAR_HEIGHT - 2.0).max(0.0);
    [4.0, PANELS_TOP, left, tall]
}

fn detail_rect(size: [f32; 2]) -> [f32; 4] {
    let [x, y, width, height] = list_rect(size);
    let left = x + width + 4.0;
    [left, y, (size[0] - left - 4.0).max(0.0), height]
}

/// How many rows of the list fit.
fn rows(size: [f32; 2]) -> usize {
    (list_rect(size)[3] / ROW_HEIGHT) as usize
}

fn detail_rows(size: [f32; 2]) -> usize {
    ((detail_rect(size)[3] - 3.0) / LINE_HEIGHT) as usize
}

fn max_detail_scroll(lines: usize, size: [f32; 2]) -> usize {
    lines.saturating_sub(detail_rows(size))
}

/// Chips in a row. Their width follows from the label's length, so that clicks can be placed
/// without measuring text.
fn chip_row<T: Copy>(
    items: &'static [T],
    top: f32,
    label: fn(T) -> &'static str,
) -> impl Iterator<Item = (T, [f32; 4])> {
    items.iter().scan(4.0, move |x, &item| {
        let width = label(item).len() as f32 * 6.0 + 8.0;
        let rect = [*x, top, width, CHIP_HEIGHT];
        *x += width + 2.0;
        Some((item, rect))
    })
}

fn rarity_chips() -> impl Iterator<Item = (RarityFilter, [f32; 4])> {
    chip_row(&RarityFilter::ALL, RARITY_TOP, RarityFilter::label)
}

fn category_chips() -> impl Iterator<Item = (CategoryFilter, [f32; 4])> {
    chip_row(&CategoryFilter::ALL, CATEGORY_TOP, CategoryFilter::label)
}

/// The keys, along the bottom of the screen, shrunk where they don't fit.
fn draw_footer(draw: &mut dyn DrawContext, [width, height]: [f32; 2], text: &str) {
    let top = height - BAR_HEIGHT;
    let bar = [2.0, top, width - 4.0, BAR_HEIGHT - 2.0];
    draw.fill(bar, ui_theme::BG_HEADER);
    ui_theme::draw_divider(draw, [2.0, top], width - 4.0);
    let scale = ((width - 12.0) / draw.text_width(text).max(1.0)).clamp(0.0, 1.0);
    let at = [
        6.0,
        top + 2.0 + (ui_theme::TEXT_HEIGHT * (1.0 - scale) / 2.0).floor(),
    ];
    draw.text_scaled(text, at, DIMMED, true, scale);
}

/// The card of a panel. Its frame is around `rect`, so that the content has all of it.
fn draw_panel(draw: &mut dyn DrawContext, [x, y, width, height]: [f32; 4]) {
    ui_theme::draw_card(draw, [x - 2.0, y - 2.0, width + 4.0, height + 4.0]);
}

/// What tells a list's selected row, and the one under the pointer, from the others.
fn draw_row(draw: &mut dyn DrawContext, rect: [f32; 4], selected: bool, hovered: bool) {
    if selected {
        draw.fill(rect, SELECTED);
        draw.fill([rect[0], rect[1], 2.0, rect[3]], ui_theme::BORDER_GOLD);
    } else if hovered {
        draw.fill(rect, HOVERED);
    }
}

/// Text cut at its end to fit in `width`.
fn draw_clipped(draw: &mut dyn DrawContext, text: &str, at: [f32; 2], width: f32, color: u32) {
    let mut shown = text;
    while !shown.is_empty() && draw.text_width(shown) > width {
        let mut chars = shown.chars();
        chars.next_back();
        shown = chars.as_str();
    }
    draw.text(shown, at, color, true);
}

fn contains([x, y, width, height]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + width && my >= y && my < y + height
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::item_encoding::Powder;
    use crate::core::items;

    const VIEW: [f32; 2] = [640.0, 360.0];

    const DATABASE: &str = r#"[
        {"displayName": "Warp", "internalName": "Warp", "type": "weapon", "rarity": "mythic",
         "attackSpeed": "very_slow", "requirements": {"level": 99},
         "base": {"baseDamage": {"min": 30, "max": 60}},
         "identifications": {"walkSpeed": {"min": 45, "raw": 150, "max": 195},
                             "healthRegenRaw": {"min": -780, "max": -420},
                             "rawAgility": 25}},
        {"displayName": "Crucible", "type": "armour", "tier": "legendary",
         "identifications": {"thorns": {"min": 3, "max": 13}}},
        {"displayName": "Band", "type": "accessory", "rarity": "set"},
        {"displayName": "Charred Bone", "internalName": "Charred Bone", "type": "ingredient",
         "tier": "TIER_1"}
    ]"#;

    /// Keeps what was drawn; every character is 6 pixels wide.
    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<String>,
    }

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            VIEW
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text(&mut self, text: &str, _: [f32; 2], _: u32, _: bool) {
            self.texts.push(text.to_owned());
        }
        fn text_scaled(&mut self, text: &str, _: [f32; 2], _: u32, _: bool, _: f32) {
            self.texts.push(text.to_owned());
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    fn guide() -> ItemGuideScreen {
        let mut guide = ItemGuideScreen::default();
        assert_eq!(guide.load_json(DATABASE), Ok(4));
        guide
    }

    fn many(count: usize) -> ItemGuideScreen {
        let items: Vec<String> = (0..count)
            .map(|i| format!(r#"{{"displayName": "Item {i:03}", "type": "weapon"}}"#))
            .collect();
        let mut guide = ItemGuideScreen::default();
        guide.load_json(&format!("[{}]", items.join(","))).unwrap();
        guide
    }

    fn names(guide: &ItemGuideScreen) -> Vec<&str> {
        let name = |&i: &usize| guide.entries[i].name.as_str();
        guide.visible.iter().map(name).collect()
    }

    fn type_text(guide: &mut ItemGuideScreen, text: &str) {
        for c in text.chars() {
            assert_eq!(guide.char_typed(c), Flow::Cancel);
        }
    }

    fn click(guide: &mut ItemGuideScreen, [x, y, width, height]: [f32; 4]) {
        let middle = [x + width / 2.0, y + height / 2.0];
        assert_eq!(guide.mouse_pressed(middle, LEFT_BUTTON, VIEW), Flow::Cancel);
    }

    fn warp() -> WynnItem {
        let lore = [
            "§a+120% §7Walk Speed",
            "§c-600 §7Health Regen",
            "§5Mythic Wand",
        ];
        items::parse("§5Shiny Warp §7[3]", &lore).unwrap()
    }

    #[test]
    fn an_encoded_item_decodes_to_the_same() {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let item = warp();
        let shared = encode_wynn_item(&item, Some(&db)).unwrap();
        let decoded = item_encoding::decode(&shared).unwrap();
        assert_eq!(decoded.name, "Warp");
        assert_eq!(decoded.rerolls, Some(3));
        let stats: Vec<_> = decoded
            .identifications
            .iter()
            .map(|id| (id.name.as_str(), id.value, id.unit))
            .collect();
        assert_eq!(
            stats,
            [
                ("Walk Speed", 120, StatUnit::Percent),
                ("Health Regen", -600, StatUnit::Raw)
            ]
        );

        let mut shiny = item.clone();
        shiny.shiny_stat = Some(items::ShinyStat {
            name: "Mobs Killed".to_owned(),
            count: 12,
            rerolls: None,
        });
        let shared = encode_wynn_item(&shiny, None).unwrap();
        let decoded = item_encoding::decode(&shared).unwrap();
        assert_eq!(decoded.shiny.map(|s| s.count), Some(12));
    }

    #[test]
    fn only_identified_gear_is_encoded() {
        let mut unidentified = warp();
        unidentified.identified = false;
        assert_eq!(encode_wynn_item(&unidentified, None), None);
        let mut ingredient = warp();
        ingredient.kind = ItemKind::Ingredient;
        assert_eq!(encode_wynn_item(&ingredient, None), None);
    }

    #[test]
    fn a_shared_item_is_summarized() {
        let db = ItemDatabase::from_api_v3_json(DATABASE).unwrap();
        let shared = encode_wynn_item(&warp(), None).unwrap();
        let mut item = item_encoding::decode(&shared).unwrap();
        item.powders = vec![Powder {
            element: Element::Water,
            tier: 6,
        }];
        assert_eq!(
            format_shared_item(&item, Some(&db)),
            [
                "Warp (Mythic) [50.0%]",
                "+120% Walk Speed",
                "-600 Health Regen",
                "Powders: Water 6",
                "Rerolls: 3",
            ]
        );
        assert_eq!(format_shared_item(&item, None)[0], "Warp");
    }

    #[test]
    fn a_long_or_hostile_item_is_cut_and_cleaned() {
        let item = EncodedItem {
            name: "§4Bad\nName".to_owned(),
            identifications: vec![
                Identification {
                    name: "Thorns".to_owned(),
                    unit: StatUnit::Percent,
                    value: 1,
                };
                SHARED_STATS + 2
            ],
            ..EncodedItem::default()
        };
        let lines = format_shared_item(&item, None);
        assert_eq!(lines[0], "BadName");
        assert_eq!(lines.len(), SHARED_STATS + 2);
        assert_eq!(lines.last().unwrap(), "+2 more");
    }

    #[test]
    fn typing_filters_by_name_or_stat() {
        let mut guide = guide();
        assert_eq!(names(&guide), ["Band", "Charred Bone", "Crucible", "Warp"]);
        type_text(&mut guide, "THORN");
        assert_eq!(names(&guide), ["Crucible"]);
        assert_eq!(guide.key_pressed("key.keyboard.backspace", 0), Flow::Cancel);
        assert_eq!(guide.search.text(), "THOR");
        assert_eq!(guide.key_pressed("key.keyboard.escape", 0), Flow::Cancel);
        assert_eq!(names(&guide).len(), 4);
        assert_eq!(guide.key_pressed("key.keyboard.escape", 0), Flow::Continue);
        type_text(&mut guide, "war");
        assert_eq!(names(&guide), ["Warp"]);
    }

    #[test]
    fn chips_filter_by_rarity_and_category() {
        let mut guide = guide();
        for (filter, rect) in rarity_chips() {
            click(&mut guide, rect);
            assert_eq!(guide.rarity, filter);
        }
        assert_eq!(names(&guide), ["Band"]);
        click(&mut guide, rarity_chips().next().unwrap().1);
        let expected: [&[&str]; 4] = [
            &["Band", "Charred Bone", "Crucible", "Warp"],
            &["Warp"],
            &["Crucible"],
            &["Band"],
        ];
        for ((_, rect), expected) in category_chips().zip(expected) {
            click(&mut guide, rect);
            assert_eq!(names(&guide), expected);
        }
        click(&mut guide, rarity_chips().nth(1).unwrap().1);
        assert!(names(&guide).is_empty());
        assert_eq!(guide.key_pressed("key.keyboard.down", 0), Flow::Cancel);
    }

    #[test]
    fn categories_cycle_both_ways() {
        let mut guide = guide();
        guide.cycle_category(true);
        assert_eq!(names(&guide), ["Warp"]);
        guide.cycle_category(false);
        assert_eq!(names(&guide).len(), 4);
        guide.cycle_category(false);
        assert_eq!(names(&guide), ["Band"]);
    }

    #[test]
    fn rows_are_selected_by_click_and_keys() {
        let mut guide = many(100);
        let page = rows(VIEW);
        let [x, y, ..] = list_rect(VIEW);
        click(&mut guide, [x, y + 2.0 * ROW_HEIGHT, 10.0, ROW_HEIGHT]);
        assert_eq!(guide.selected, 2);
        guide.key_pressed("key.keyboard.up", 0);
        assert_eq!(guide.selected, 1);
        guide.key_pressed("key.keyboard.page.down", 0);
        assert_eq!(guide.selected, 1 + page);
        assert_eq!(guide.scroll, 2);
        for _ in 0..100 {
            guide.key_pressed("key.keyboard.page.down", 0);
        }
        assert_eq!((guide.selected, guide.scroll), (99, 100 - page));
        guide.key_pressed("key.keyboard.page.up", 0);
        assert_eq!(guide.selected, 99 - page);
        assert_eq!(guide.scroll, 99 - page);
    }

    #[test]
    fn the_wheel_scrolls_the_list_within_bounds() {
        let mut guide = many(100);
        let at = [10.0, 100.0];
        guide.mouse_scrolled(at, -1.0, VIEW);
        assert_eq!(guide.scroll, 3);
        guide.mouse_scrolled(at, -1000.0, VIEW);
        assert_eq!(guide.scroll, 100 - rows(VIEW));
        guide.mouse_scrolled(at, 1000.0, VIEW);
        assert_eq!(guide.scroll, 0);
        assert_eq!(guide.selected, 0);
    }

    #[test]
    fn details_show_every_range_and_scroll() {
        let mut guide = guide();
        type_text(&mut guide, "warp");
        let mut draw = Recorder::default();
        guide.draw(&mut draw);
        for text in [
            "Mythic Weapon",
            "Combat Level: 99",
            "Attack Speed: Very Slow",
            "Base Damage: [30 .. 60]",
            "Walk Speed: [45 .. 195]",
            "Raw Health Regen: [-780 .. -420]",
            "Agility: [25 .. 25]",
        ] {
            assert!(draw.texts.iter().any(|t| t == text), "{text}");
        }

        let small = [640.0, 140.0];
        guide.mouse_scrolled([400.0, 90.0], -1000.0, small);
        let lines = guide.selected_entry().unwrap().details().len();
        assert_eq!(guide.detail_scroll, lines - detail_rows(small));
    }

    #[test]
    fn rows_and_chips_show_the_pointer_and_stay_on_screen() {
        let guide = many(100);
        let paint = |mouse| {
            let mut drawn = Recorder::default();
            guide.draw_at(&mut drawn, mouse);
            drawn.fills
        };
        let mut idle = Recorder::default();
        guide.draw(&mut idle);
        let [x, y, width, height] = list_rect(VIEW);
        let row = [x, y + ROW_HEIGHT, width, ROW_HEIGHT];
        assert!(!idle.fills.contains(&(row, HOVERED)));
        assert!(paint([x + 5.0, row[1] + 5.0]).contains(&(row, HOVERED)));
        let (_, chip) = rarity_chips().nth(1).unwrap();
        assert_ne!(paint([chip[0] + 5.0, chip[1] + 5.0]), idle.fills);

        let selection = ([x, y, width, ROW_HEIGHT], SELECTED);
        assert!(idle.fills.contains(&selection));
        assert!(rows(VIEW) as f32 * ROW_HEIGHT <= height);
        for (rect, _) in idle.fills {
            let [x, y, w, h] = rect;
            assert!(x >= 0.0 && y >= 0.0, "{rect:?}");
            assert!(x + w <= VIEW[0] && y + h <= VIEW[1], "{rect:?}");
        }
    }

    #[test]
    fn shared_names_are_told_apart_and_bad_data_is_refused() {
        let mut guide = guide();
        let json = r#"[
            {"displayName": "Warp", "internalName": "Masterwork Warp", "type": "weapon"},
            {"displayName": "Warp", "internalName": "Warp", "type": "weapon"}
        ]"#;
        assert_eq!(guide.load_json(json), Ok(2));
        assert_eq!(names(&guide), ["Masterwork Warp", "Warp"]);
        assert!(guide.load_json(r#"{"error": "nope"}"#).is_err());
        assert_eq!(names(&guide).len(), 2);
    }
}
