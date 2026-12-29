//! Container screens: rarity colours, badges, locks, and the search bar with its results.

use std::collections::HashMap;

use mod_api::{
    ClientHost, DrawContext, Flow, ItemIconDrawEvent, ItemStack, KeyMappingPreEvent, ScreenView,
    Text,
};

use crate::core::config::Config;
use crate::core::containers::ContainerKind;
use crate::core::emeralds::parse_emerald_pouch;
use crate::core::item_cache::{ItemCache, fingerprint};
use crate::core::items::{ItemKind, WynnItem};
use crate::core::search::{ItemFilterQuery, SearchBox};
use crate::core::styled_text::StyledText;
use crate::core::trade_market::{TradeListing, TradeStatus};
use crate::features::combat_qol::{FavoritesStore, chest_has_valuables};
use crate::features::inventory_extras::{
    draw_slot_bar, durability_color, parse_durability_or_charges, pouch_fill_ratio, shown_page,
};
use crate::features::styled_text::from_mod_text;
use crate::features::tooltips;

/// A slot's icon is this many GUI pixels square.
const SLOT: f32 = 16.0;
const BADGE_SCALE: f32 = 0.75;
const LOCK_SIZE: f32 = 4.0;

const BADGE_TEXT: u32 = 0xFFFF_FFFF;
const SOLD_TEXT: u32 = 0xFF55_FF55;
const EXPIRED_TEXT: u32 = 0xFFFF_5555;
const FULFILLED_TEXT: u32 = 0xFF55_FFFF;
const LOCK: u32 = 0xEEFF_D700;
const MATCH_BORDER: u32 = 0xCCFF_FF00;
const MISMATCH_DIM: u32 = 0x9900_0000;
const POUCH_BAR: u32 = 0xFF3F_D060;

const BAR_WIDTH: f32 = 120.0;
const BAR_HEIGHT: f32 = 13.0;
/// Between the bar and its panel, and at least between the bar and the window's edges.
const BAR_MARGIN: f32 = 2.0;
const BAR_PADDING: f32 = 3.0;
/// The clear button's width, at the bar's right end.
const CLEAR_WIDTH: f32 = 11.0;
const LINE_HEIGHT: f32 = 9.0;

const BAR_BACKGROUND: u32 = 0xD010_1010;
const BAR_BORDER: u32 = 0xFF55_5555;
const BAR_BORDER_FOCUSED: u32 = 0xFFFF_D700;
/// While a part of the query makes no sense, focused or not.
const BAR_BORDER_ERROR: u32 = 0xFFFF_5555;
const BAR_TEXT: u32 = 0xFFFF_FFFF;
const BAR_PLACEHOLDER: u32 = 0xFF80_8080;
const BAR_SELECTION: u32 = 0xFF33_55AA;
const PLACEHOLDER: &str = "Search... (Ctrl+F)";
const CLEAR: &str = "×";

/// Listings remembered at once: far more than a page of the market has.
const MAX_LISTINGS: usize = 512;
/// Slot bars remembered at once: several banks' worth.
const MAX_BARS: usize = 512;

/// The slots of the player's own inventory, which come last in a container's menu.
const INVENTORY_SLOTS: usize = 36;

const LEFT_BUTTON: i32 = 0;
/// GLFW's modifier bits.
const CONTROL: u32 = 2;
const ALT: u32 = 4;

/// The search bar of container screens, and what it has to know of the open one.
#[derive(Default)]
pub struct ContainerSearch {
    pub input: SearchBox,
    /// The open screen, as of its last frame. Outside of one, as on the hotbar in play, search
    /// results aren't marked.
    kind: ContainerKind,
    /// Where the bar was last drawn. The input hooks aren't told the window's size.
    bar: Option<[f32; 4]>,
    /// The mouse buttons whose press the bar took, so that it takes their release too.
    pressed: Vec<i32>,
    /// What to draw over the icons of the frame's slots, once they are all drawn.
    marks: Vec<SlotMarks>,
    query: TypedQuery,
    listings: ListingStatuses,
    bars: SlotBars,
}

/// The search bar's text as a typed query, parsed again only once the text changes.
#[derive(Default)]
struct TypedQuery {
    text: String,
    query: ItemFilterQuery,
}

impl TypedQuery {
    fn of(&mut self, text: &str) -> &ItemFilterQuery {
        if self.text != text {
            text.clone_into(&mut self.text);
            self.query = ItemFilterQuery::parse(text);
        }
        &self.query
    }
}

/// The statuses of the open market page's listings by their texts, as reading one cleans all of
/// its lore and the same slots are drawn every frame.
#[derive(Default)]
struct ListingStatuses(HashMap<u64, Option<TradeStatus>>);

impl ListingStatuses {
    /// `None` for what isn't a listing.
    fn get_or_parse(&mut self, name: &str, lore: &[String]) -> Option<TradeStatus> {
        // The time a listing has left is in its lore, so its key can change while it's shown.
        if self.0.len() >= MAX_LISTINGS {
            self.0.clear();
        }
        *self
            .0
            .entry(fingerprint("", name, lore))
            .or_insert_with(|| TradeListing::parse(name, lore).map(|listing| listing.status))
    }
}

/// How far to fill a slot's bar, from 0 to 1, and its colour.
type SlotBar = (f32, u32);

/// The bars of the items drawn by their texts, as the same slots are drawn every frame.
#[derive(Default)]
struct SlotBars(HashMap<u64, Option<SlotBar>>);

impl SlotBars {
    fn get_or_read(&mut self, name: &str, lore: &[String]) -> Option<SlotBar> {
        if self.0.len() >= MAX_BARS {
            self.0.clear();
        }
        *self
            .0
            .entry(fingerprint("", name, lore))
            .or_insert_with(|| slot_bar(name, lore))
    }
}

/// An Emerald Pouch's content, or else the durability or charges the lore gives.
fn slot_bar(name: &str, lore: &[String]) -> Option<SlotBar> {
    if let Some((tier, held)) = parse_emerald_pouch(name, lore) {
        return Some((pouch_fill_ratio(tier, held.0), POUCH_BAR));
    }
    let (current, max) = parse_durability_or_charges(lore)?;
    let ratio = current as f32 / max as f32;
    Some((ratio, durability_color(ratio)))
}

/// What goes over the icon of the slot at `at`.
struct SlotMarks {
    at: [f32; 2],
    badge: Option<Badge>,
    /// Of a listing of the trade market.
    status: Option<TradeStatus>,
    locked: bool,
    /// Whether the search finds the item; `None` without a search.
    found: Option<bool>,
    bar: Option<SlotBar>,
}

enum Badge {
    Unidentified,
    Tier(u8),
}

impl ContainerSearch {
    /// Before the open screen draws itself.
    pub fn begin_frame(&mut self, screen: &ScreenView<'_>) {
        self.kind = container_kind(screen);
    }

    /// Draws what goes over the slots' icons, under the tooltips and the carried stack.
    pub fn draw_marks(&mut self, draw: &mut dyn DrawContext) {
        for marks in self.marks.drain(..) {
            draw_marks(draw, &marks);
        }
    }

    /// Draws the bar over the open screen, if it can be searched, under the tooltips and the
    /// carried stack.
    pub fn draw_bar(&mut self, draw: &mut dyn DrawContext, screen: &ScreenView<'_>) {
        self.bar = self
            .kind
            .supports_search()
            .then(|| bar_rect(screen.rect, draw.size()));
        if let Some(bar) = self.bar {
            let invalid = !self.query.of(self.input.text()).errors().is_empty();
            draw_bar(draw, bar, &self.input, invalid);
        }
    }

    /// Whether the search finds an item, read as `item` if it is one of Wynncraft's; `None`
    /// without a search.
    fn finds(&mut self, name: &str, item: Option<&WynnItem>) -> Option<bool> {
        let query = self.query.of(self.input.text());
        if query.is_empty() {
            return None;
        }
        Some(match item {
            Some(item) => query.matches_item(item, item.estimated_roll()),
            // Keys, scrolls and the like have nothing to filter by, but can be found by name.
            None => self.input.query().matches::<&str>(name, &[]),
        })
    }

    /// The query stays, for the next page of a bank opens another screen.
    pub fn screen_closed(&mut self) {
        *self = Self {
            input: std::mem::take(&mut self.input),
            ..Self::default()
        };
        self.input.unfocus();
    }

    /// Forgets a frame's marks that nothing drew.
    pub fn end_frame(&mut self) {
        self.marks.clear();
    }

    /// A mouse button went down at `at`; cancelled when it was on the bar.
    pub fn mouse_pressed(&mut self, at: [f32; 2], button: i32) -> Flow {
        // A release that never came must not cost a later press its own.
        self.pressed.retain(|&held| held != button);
        let Some(bar) = self.bar.filter(|&bar| contains(bar, at)) else {
            self.input.unfocus();
            return Flow::Continue;
        };
        if button == LEFT_BUTTON {
            if !self.input.text().is_empty() && contains(clear_rect(bar), at) {
                self.input.clear();
            } else {
                self.input.focus();
            }
        }
        // Of any button: the bar is outside the panel, where a click drops the carried stack.
        self.pressed.push(button);
        Flow::Cancel
    }

    /// The open screen, as of its last frame.
    pub fn kind(&self) -> ContainerKind {
        self.kind
    }

    /// Takes the release of a press that another control beside the panel took.
    pub fn take_press(&mut self, button: i32) {
        self.pressed.retain(|&held| held != button);
        self.pressed.push(button);
    }

    pub fn mouse_released(&mut self, button: i32) -> Flow {
        let held = self.pressed.iter().position(|&held| held == button);
        if let Some(index) = held {
            self.pressed.swap_remove(index);
        }
        cancel_if(held.is_some())
    }

    /// While focused, the bar takes every key, or typing would close the screen or drop items.
    pub fn key_pressed(&mut self, screen: &ScreenView<'_>, key: &str, modifiers: u32) -> Flow {
        cancel_if(container_kind(screen).supports_search() && self.take_key(key, modifiers))
    }

    pub fn char_typed(&mut self, screen: &ScreenView<'_>, c: char) -> Flow {
        let taken = self.input.is_focused() && container_kind(screen).supports_search();
        if taken {
            self.input.insert_char(c);
        }
        cancel_if(taken)
    }

    fn take_key(&mut self, key: &str, modifiers: u32) -> bool {
        // AltGr is Control and Alt on some systems, and types characters.
        let control = modifiers & (CONTROL | ALT) == CONTROL;
        let key = key.strip_prefix("key.keyboard.").unwrap_or(key);
        let input = &mut self.input;
        if !input.is_focused() {
            let opens = control && key == "f";
            if opens {
                input.focus();
            }
            return opens;
        }
        match key {
            "escape" | "enter" | "keypad.enter" => input.unfocus(),
            "backspace" if control => input.backspace_word(),
            "backspace" => input.backspace(),
            "delete" => input.delete(),
            "left" => input.move_left(),
            "right" => input.move_right(),
            "home" => input.move_home(),
            "end" => input.move_end(),
            "a" if control => input.select_all(),
            "u" if control => input.clear(),
            _ => {}
        }
        true
    }
}

fn cancel_if(taken: bool) -> Flow {
    if taken { Flow::Cancel } else { Flow::Continue }
}

fn container_kind(screen: &ScreenView<'_>) -> ContainerKind {
    kind_of(screen.id, screen.menu, screen.title, screen.slots)
}

fn kind_of(id: &str, menu: Option<&str>, title: Option<&Text>, slots: usize) -> ContainerKind {
    // A menu the server gave no title is still not the player's own inventory.
    let title = title
        .map(from_mod_text)
        .or_else(|| menu.map(|_| StyledText::default()));
    ContainerKind::classify(id, title.as_ref(), Some(slots))
}

/// Draws an item's rarity, before the game draws its icon. What goes over the icon waits for
/// `ContainerSearch::draw_marks` in a container; elsewhere, as on the hotbar, it's drawn at once.
pub fn draw_slot(
    host: &dyn ClientHost,
    event: &mut ItemIconDrawEvent<'_>,
    config: &Config,
    search: &mut ContainerSearch,
    items: &mut ItemCache,
) {
    if event.carried {
        return;
    }
    let in_container = search.kind.has_slots() && event.slot >= 0;
    let searching = in_container
        && search.kind.supports_search()
        && !search.query.of(search.input.text()).is_empty();
    let in_market = in_container && search.kind == ContainerKind::TradeMarket;
    let mut marks = SlotMarks {
        at: event.at,
        badge: None,
        status: None,
        locked: is_locked(config, event.slot),
        found: None,
        bar: None,
    };
    let name = event.stack.display_name_plain(host).unwrap_or_default();
    let lore = event.stack.lore(host);
    let lore: Vec<String> = lore.iter().map(|line| line.plain()).collect();
    marks.bar = search.bars.get_or_read(&name, &lore);
    if config.rarity_highlights || searching {
        let item = items.get_or_parse(&event.stack.item().id(host), &name, &lore);
        if config.rarity_highlights
            && let Some(item) = item
        {
            draw_rarity(event.draw, event.at, item);
            marks.badge = badge(&item.kind);
        }
        if searching {
            marks.found = search.finds(&name, item);
        }
    }
    if in_market {
        marks.status = search.listings.get_or_parse(&name, &lore);
    }
    if in_container {
        search.marks.push(marks);
    } else {
        draw_marks(event.draw, &marks);
    }
}

/// The items of the open container's own slots, without the player's inventory. `None` if no
/// container is open.
fn container_stacks(host: &dyn ClientHost) -> Option<Vec<(usize, ItemStack)>> {
    let menu = host.screen_menu()?;
    let own = menu.slot_count(host)?.checked_sub(INVENTORY_SLOTS)?;
    let stacks = (0..own).filter_map(|slot| Some((slot, menu.slot(host, slot)??)));
    Some(stacks.collect())
}

/// The names of the valuables in the open chest. `None` if no container is open.
pub fn valuables_left(
    host: &dyn ClientHost,
    items: &mut ItemCache,
    favorites: &FavoritesStore,
) -> Option<Vec<String>> {
    let found: Vec<WynnItem> = container_stacks(host)?
        .into_iter()
        .filter_map(|(_, stack)| {
            let name = stack.display_name_plain(host)?;
            let lore: Vec<String> = stack.lore(host).iter().map(Text::plain).collect();
            items
                .get_or_parse(&stack.item().id(host), &name, &lore)
                .cloned()
        })
        .collect();
    let found: Vec<&WynnItem> = found.iter().collect();
    Some(chest_has_valuables(&found, favorites))
}

/// The page the open personal storage shows; `None` until its items have arrived. One without page
/// buttons has a single page.
pub fn storage_page(host: &dyn ClientHost) -> Option<u16> {
    let names: Vec<(usize, String)> = container_stacks(host)?
        .into_iter()
        .filter_map(|(slot, stack)| Some((slot, stack.display_name_plain(host)?)))
        .collect();
    let names: Vec<(usize, &str)> = names.iter().map(|(at, name)| (*at, &**name)).collect();
    (!names.is_empty()).then(|| shown_page(&names).unwrap_or(1))
}

/// Cancels the drop key when the selected hotbar slot is locked or holds a favorite, and says so in
/// the chat.
pub fn check_drop_lock(
    host: &mut dyn ClientHost,
    event: &KeyMappingPreEvent<'_>,
    config: &Config,
    favorites: &FavoritesStore,
    items: &mut ItemCache,
) -> Flow {
    if event.mapping != "key.drop" || !event.pressed {
        return Flow::Continue;
    }
    let locked = host
        .local_selected_slot()
        .filter(|&slot| config.is_slot_locked(slot));
    let reason = if let Some(slot) = locked {
        format!("Slot {slot} is locked (/wynn lock to unlock)")
    } else if let Some(name) =
        tooltips::held_name(host, items).filter(|name| favorites.contains(name))
    {
        format!("{name} is a favorite (/wynn fav remove to drop it)")
    } else {
        return Flow::Continue;
    };
    // Refused only for text over the size or nesting limits, which this never reaches.
    let _ = host.chat_line(Text::literal(format!("[Wynntils] {reason}")));
    Flow::Cancel
}

/// `slot` is negative for an icon that isn't in a slot of the open screen.
fn is_locked(config: &Config, slot: i32) -> bool {
    u8::try_from(slot).is_ok_and(|slot| config.is_slot_locked(slot))
}

fn draw_rarity(draw: &mut dyn DrawContext, at: [f32; 2], item: &WynnItem) {
    // Fully transparent for `Normal`.
    if item.rarity.highlight_argb() != 0 {
        draw.fill([at[0], at[1], SLOT, SLOT], item.rarity.highlight_argb());
        draw_border(draw, [at[0], at[1], SLOT, SLOT], item.rarity.border_argb());
    }
}

fn badge(kind: &ItemKind) -> Option<Badge> {
    match kind {
        ItemKind::Unidentified => Some(Badge::Unidentified),
        ItemKind::Powder { tier, .. } | ItemKind::EmeraldPouch { tier } => Some(Badge::Tier(*tier)),
        _ => None,
    }
}

/// The letter and colour of a listing that is over; active ones have none.
fn status_badge(status: TradeStatus) -> Option<(&'static str, u32)> {
    match status {
        TradeStatus::Active => None,
        TradeStatus::Sold => Some(("S", SOLD_TEXT)),
        TradeStatus::Expired => Some(("E", EXPIRED_TEXT)),
        TradeStatus::Fulfilled => Some(("F", FULFILLED_TEXT)),
    }
}

fn draw_marks(draw: &mut dyn DrawContext, marks: &SlotMarks) {
    let [x, y] = marks.at;
    // First, for the dim not to cover the rest.
    if let Some(found) = marks.found {
        draw_search(draw, marks.at, found);
    }
    let left = [x + 1.0, y + 1.0];
    let right = |draw: &dyn DrawContext, text: &str| {
        let width = draw.text_width(text) * BADGE_SCALE;
        [x + SLOT - 1.0 - width, y + 1.0]
    };
    match marks.badge {
        Some(Badge::Unidentified) => {
            let at = right(draw, "?");
            draw_badge(draw, "?", at, BADGE_TEXT);
        }
        Some(Badge::Tier(tier)) => draw_badge(draw, &tier.to_string(), left, BADGE_TEXT),
        None => {}
    }
    if let Some((letter, color)) = marks.status.and_then(status_badge) {
        // In the top corner that the item's own badge leaves free.
        let at = match marks.badge {
            Some(Badge::Tier(_)) => right(draw, letter),
            _ => left,
        };
        draw_badge(draw, letter, at, color);
    }
    if let Some((ratio, color)) = marks.bar {
        draw_slot_bar(draw, x as i32, y as i32, ratio, color);
    }
    if marks.locked {
        draw_lock(draw, marks.at);
    }
}

fn draw_badge(draw: &mut dyn DrawContext, text: &str, at: [f32; 2], color: u32) {
    draw.text_scaled(text, at, color, true, BADGE_SCALE);
}

fn draw_lock(draw: &mut dyn DrawContext, [x, y]: [f32; 2]) {
    draw.fill([x, y + SLOT - LOCK_SIZE, LOCK_SIZE, LOCK_SIZE], LOCK);
}

fn draw_search(draw: &mut dyn DrawContext, at: [f32; 2], matches: bool) {
    if matches {
        draw_border(draw, [at[0], at[1], SLOT, SLOT], MATCH_BORDER);
    } else {
        draw.fill([at[0], at[1], SLOT, SLOT], MISMATCH_DIM);
    }
}

/// A border inside `rect`, 1 pixel wide. Its sides don't overlap: they are translucent.
fn draw_border(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], argb: u32) {
    draw.fill([x, y, w, 1.0], argb);
    draw.fill([x, y + h - 1.0, w, 1.0], argb);
    draw.fill([x, y + 1.0, 1.0, h - 2.0], argb);
    draw.fill([x + w - 1.0, y + 1.0, 1.0, h - 2.0], argb);
}

/// Above the panel's right end (its title is on the left), kept inside the window.
fn bar_rect(panel: [f32; 4], window: [f32; 2]) -> [f32; 4] {
    let width = BAR_WIDTH.min(window[0] - 2.0 * BAR_MARGIN);
    let keep = |at: f32, size: f32, window: f32| {
        // The near edge wins in a window too small for both.
        at.min(window - BAR_MARGIN - size).max(BAR_MARGIN)
    };
    let x = keep(panel[0] + panel[2] - width, width, window[0]);
    let y = keep(panel[1] - BAR_MARGIN - BAR_HEIGHT, BAR_HEIGHT, window[1]);
    [x, y, width, BAR_HEIGHT]
}

fn clear_rect([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x + w - CLEAR_WIDTH, y, CLEAR_WIDTH, h]
}

fn contains([x, y, w, h]: [f32; 4], at: [f32; 2]) -> bool {
    (x..x + w).contains(&at[0]) && (y..y + h).contains(&at[1])
}

fn draw_bar(draw: &mut dyn DrawContext, bar: [f32; 4], input: &SearchBox, invalid: bool) {
    let focused = input.is_focused();
    draw.fill(bar, BAR_BACKGROUND);
    let border = if invalid {
        BAR_BORDER_ERROR
    } else if focused {
        BAR_BORDER_FOCUSED
    } else {
        BAR_BORDER
    };
    draw_border(draw, bar, border);

    let [x, y, w, _] = bar;
    let at = [x + BAR_PADDING, y + BAR_PADDING];
    let room = w - BAR_PADDING - CLEAR_WIDTH;
    if input.text().is_empty() {
        if !focused {
            draw.text(PLACEHOLDER, at, BAR_PLACEHOLDER, false);
        }
    } else {
        let [clear_x, _, clear_w, _] = clear_rect(bar);
        let clear_x = clear_x + (clear_w - draw.text_width(CLEAR)) / 2.0;
        draw.text(CLEAR, [clear_x, at[1]], BAR_PLACEHOLDER, false);
    }

    // The part of the text that fits: up to the caret while typing, else from the start.
    let caret = if focused { input.cursor() } else { 0 };
    let mut glyph = [0; 4];
    let widths: Vec<f32> = input
        .text()
        .chars()
        .map(|c| draw.text_width(c.encode_utf8(&mut glyph)))
        .collect();
    let (start, end) = visible_range(&widths, caret, room);
    if start < end {
        let shown: String = input.text().chars().skip(start).take(end - start).collect();
        if input.is_all_selected() {
            let width = widths[start..end].iter().sum();
            draw.fill([at[0], at[1] - 1.0, width, LINE_HEIGHT], BAR_SELECTION);
        }
        draw.text(&shown, at, BAR_TEXT, false);
    }
    if focused {
        let caret_x = at[0] + widths[start..caret].iter().sum::<f32>();
        draw.fill([caret_x, at[1] - 1.0, 1.0, LINE_HEIGHT], BAR_TEXT);
    }
}

/// The characters to show in `room` pixels, as `start..end`, with the caret among them.
fn visible_range(widths: &[f32], caret: usize, room: f32) -> (usize, usize) {
    let mut used = 0.0;
    let mut fits = |width: &f32| {
        used += width;
        used <= room
    };
    let before = widths[..caret].iter().rev().take_while(|w| fits(w)).count();
    if before < caret {
        return (caret - before, caret);
    }
    let after = widths[caret..].iter().take_while(|w| fits(w)).count();
    (0, caret + after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::items;

    const AT: [f32; 2] = [10.0, 20.0];

    /// Keeps what was drawn; every character is 6 pixels wide.
    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<(String, [f32; 2])>,
    }

    impl DrawContext for Recorder {
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text(&mut self, text: &str, at: [f32; 2], _: u32, _: bool) {
            self.texts.push((text.to_owned(), at));
        }
        fn text_scaled(&mut self, text: &str, at: [f32; 2], _: u32, _: bool, _: f32) {
            self.texts.push((text.to_owned(), at));
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    /// What is drawn under the item's icon, and over it.
    fn drawn(name: &str, lore: &[&str]) -> [Recorder; 2] {
        let item = items::parse(name, lore).unwrap();
        let [mut under, mut over] = [Recorder::default(), Recorder::default()];
        draw_rarity(&mut under, AT, &item);
        let marks = SlotMarks {
            at: AT,
            badge: badge(&item.kind),
            status: None,
            locked: false,
            found: None,
            bar: None,
        };
        draw_marks(&mut over, &marks);
        [under, over]
    }

    /// The colours covering each of the slot's pixels; panics on a fill that leaves the slot.
    fn pixels(fills: &[([f32; 4], u32)]) -> Vec<Vec<u32>> {
        let mut pixels = vec![Vec::new(); 256];
        for &([x, y, w, h], argb) in fills {
            let (left, top) = ((x - AT[0]) as usize, (y - AT[1]) as usize);
            for row in top..top + h as usize {
                for column in left..left + w as usize {
                    assert!(row < 16 && column < 16);
                    pixels[row * 16 + column].push(argb);
                }
            }
        }
        pixels
    }

    #[test]
    fn rarity_fills_the_slot_and_borders_it_once() {
        let [under, over] = drawn("§5Warp", &["§5Mythic Wand"]);
        assert!(under.texts.is_empty() && over.texts.is_empty() && over.fills.is_empty());
        for (index, colors) in pixels(&under.fills).iter().enumerate() {
            let (row, column) = (index / 16, index % 16);
            if [row, column].iter().any(|&n| n == 0 || n == 15) {
                assert_eq!(colors[..], [0x55AA_00AA, 0xDDAA_00AA]);
            } else {
                assert_eq!(colors[..], [0x55AA_00AA]);
            }
        }
    }

    #[test]
    fn badges() {
        let [under, powder] = drawn("Earth Powder VI", &[]);
        assert!(under.fills.is_empty());
        assert_eq!(powder.texts, [("6".to_owned(), [11.0, 21.0])]);
        let [_, pouch] = drawn("Emerald Pouch [Tier VII]", &[]);
        assert_eq!(pouch.texts, [("7".to_owned(), [11.0, 21.0])]);
        let [under, sealed] = drawn("Unidentified Bow", &["- Tier: Mythic"]);
        assert_eq!(sealed.texts, [("?".to_owned(), [20.5, 21.0])]);
        assert!(!under.fills.is_empty() && under.texts.is_empty());
    }

    #[test]
    fn locks_and_search_stay_in_the_slot() {
        let mut lock = Recorder::default();
        let mut found = Recorder::default();
        let mut dimmed = Recorder::default();
        draw_lock(&mut lock, AT);
        draw_search(&mut found, AT, true);
        draw_search(&mut dimmed, AT, false);
        let covered = |recorder: &Recorder, argb: u32| {
            let pixels = pixels(&recorder.fills);
            assert!(pixels.iter().all(|colors| colors.len() <= 1));
            pixels.iter().filter(|colors| colors[..] == [argb]).count()
        };
        assert_eq!(covered(&lock, LOCK), 16);
        assert_eq!(covered(&found, MATCH_BORDER), 60);
        assert_eq!(covered(&dimmed, MISMATCH_DIM), 256);
    }

    #[test]
    fn queued_marks_are_drawn_once_with_the_dim_first() {
        let mut search = ContainerSearch::default();
        search.marks.push(SlotMarks {
            at: AT,
            badge: Some(Badge::Tier(3)),
            status: None,
            locked: true,
            found: Some(false),
            bar: Some((0.5, POUCH_BAR)),
        });
        let mut recorder = Recorder::default();
        search.draw_marks(&mut recorder);
        let colors: Vec<u32> = recorder.fills.iter().map(|&(_, argb)| argb).collect();
        assert_eq!(colors, [MISMATCH_DIM, 0xC000_0000, POUCH_BAR, LOCK]);
        assert_eq!(recorder.texts, [("3".to_owned(), [11.0, 21.0])]);
        let mut again = Recorder::default();
        search.draw_marks(&mut again);
        assert!(again.fills.is_empty() && again.texts.is_empty());
    }

    #[test]
    fn pouches_and_worn_items_have_a_bar() {
        let lore = |line: &str| [line.to_owned()];
        let (ratio, color) = slot_bar("Emerald Pouch [Tier I]", &lore("0² (0e)")).unwrap();
        assert_eq!((ratio, color), (0.0, POUCH_BAR));
        let (ratio, _) = slot_bar("Corkus Scroll", &lore("2/4 Charges")).unwrap();
        assert_eq!(ratio, 0.5);
        assert_eq!(slot_bar("Warp", &lore("+195% Walk Speed")), None);
    }

    #[test]
    fn only_real_slots_are_locked() {
        let mut config = Config::default();
        config.toggle_locked_slot(5);
        config.toggle_locked_slot(255);
        assert!(is_locked(&config, 5));
        assert!(is_locked(&config, 255));
        for slot in [-1, 4, 261, i32::MIN] {
            assert!(!is_locked(&config, slot));
        }
    }

    const BAR: [f32; 4] = [100.0, 50.0, BAR_WIDTH, BAR_HEIGHT];
    const ON_TEXT: [f32; 2] = [105.0, 55.0];
    const ON_CLEAR: [f32; 2] = [215.0, 55.0];
    const OUTSIDE: [f32; 2] = [105.0, 80.0];

    fn open_bar(text: &str) -> ContainerSearch {
        let mut search = ContainerSearch {
            bar: Some(BAR),
            kind: ContainerKind::AccountBank,
            ..ContainerSearch::default()
        };
        search.input.set_text(text);
        search
    }

    #[test]
    fn screens_are_told_apart_by_menu_and_title() {
        let kind = |menu, title| kind_of("inventory", menu, title, 45);
        let menu = Some("minecraft:generic_9x1");
        let bank = Text::literal("\u{CFFF0}\u{E00F}").append(Text::literal("\u{CFF68}\u{F001}"));
        assert_eq!(kind(menu, Some(&bank)), ContainerKind::CharacterBank);
        assert_eq!(kind(menu, None), ContainerKind::GenericContainer);
        assert_eq!(kind(None, None), ContainerKind::PlayerInventory);
    }

    #[test]
    fn bar_is_above_the_panel_and_inside_the_window() {
        let chest = bar_rect([132.0, 60.0, 176.0, 166.0], [440.0, 300.0]);
        assert_eq!(chest, [188.0, 45.0, BAR_WIDTH, BAR_HEIGHT]);
        let double = bar_rect([125.0, 9.0, 176.0, 222.0], [426.0, 240.0]);
        assert_eq!(double[1], BAR_MARGIN);
        for (panel, window) in [
            ([-50.0, -20.0, 60.0, 400.0], [200.0, 100.0]),
            ([300.0, 200.0, 176.0, 166.0], [200.0, 100.0]),
            ([0.0, 0.0, 80.0, 40.0], [80.0, 40.0]),
        ] {
            let [x, y, w, h] = bar_rect(panel, window);
            assert!(x >= 0.0 && y >= 0.0 && x + w <= window[0] && y + h <= window[1]);
        }
    }

    #[test]
    fn clicks_on_the_bar_are_taken_with_their_release() {
        let mut search = open_bar("warp");
        assert_eq!(search.mouse_pressed(ON_TEXT, 0), Flow::Cancel);
        assert!(search.input.is_focused());
        assert_eq!(search.mouse_released(1), Flow::Continue);
        assert_eq!(search.mouse_released(0), Flow::Cancel);
        assert_eq!(search.mouse_released(0), Flow::Continue);

        assert_eq!(search.mouse_pressed(ON_CLEAR, 0), Flow::Cancel);
        assert_eq!(search.input.text(), "");
        assert!(search.input.query().is_empty());

        assert_eq!(search.mouse_pressed(OUTSIDE, 0), Flow::Continue);
        assert!(!search.input.is_focused());
        assert_eq!(search.mouse_released(0), Flow::Continue);

        // With nothing to clear, the button's place is part of the text field.
        assert_eq!(search.mouse_pressed(ON_CLEAR, 0), Flow::Cancel);
        assert!(search.input.is_focused());
    }

    #[test]
    fn each_taken_button_keeps_its_own_release() {
        // A press outside the bar leaves the button held on it captured.
        let mut search = open_bar("warp");
        assert_eq!(search.mouse_pressed(ON_TEXT, 0), Flow::Cancel);
        assert_eq!(search.mouse_pressed(OUTSIDE, 1), Flow::Continue);
        assert_eq!(search.mouse_released(0), Flow::Cancel);
        assert_eq!(search.mouse_released(1), Flow::Continue);

        // Two buttons held on the bar, released in the order they were pressed.
        assert_eq!(search.mouse_pressed(ON_TEXT, 0), Flow::Cancel);
        assert_eq!(search.mouse_pressed(ON_TEXT, 1), Flow::Cancel);
        assert_eq!(search.mouse_released(0), Flow::Cancel);
        assert_eq!(search.mouse_released(1), Flow::Cancel);

        // A release that never came must not cost the button's next press its own.
        assert_eq!(search.mouse_pressed(ON_TEXT, 0), Flow::Cancel);
        assert_eq!(search.mouse_pressed(OUTSIDE, 0), Flow::Continue);
        assert_eq!(search.mouse_released(0), Flow::Continue);

        // Closing the screen forgets what was held.
        assert_eq!(search.mouse_pressed(ON_TEXT, 0), Flow::Cancel);
        search.screen_closed();
        assert_eq!(search.mouse_released(0), Flow::Continue);
    }

    #[test]
    fn no_bar_takes_no_click() {
        let mut search = ContainerSearch::default();
        assert_eq!(search.mouse_pressed(ON_TEXT, 0), Flow::Continue);
        assert!(!search.input.is_focused());
    }

    #[test]
    fn unfocused_bar_takes_only_its_shortcut() {
        let mut search = open_bar("warp");
        for (key, modifiers) in [("e", 0), ("escape", 0), ("f", 0), ("f", 6), ("a", CONTROL)] {
            assert!(!search.take_key(&format!("key.keyboard.{key}"), modifiers));
            assert!(!search.input.is_focused());
        }
        assert!(search.take_key("key.keyboard.f", CONTROL));
        assert!(search.input.is_focused());
    }

    #[test]
    fn focused_bar_takes_every_key() {
        let mut search = open_bar("walk speed");
        search.input.focus();
        for key in ["e", "q", "1", "9", "tab", "f5", "left.shift"] {
            assert!(search.take_key(&format!("key.keyboard.{key}"), 0));
            assert!(search.input.is_focused());
            assert_eq!(search.input.text(), "walk speed");
        }
        for (key, modifiers, text, cursor) in [
            ("backspace", 0, "walk spee", 9),
            ("left", 0, "walk spee", 8),
            ("delete", 0, "walk spe", 8),
            ("backspace", CONTROL, "walk ", 5),
            ("home", 0, "walk ", 0),
            ("right", 0, "walk ", 1),
            ("end", 0, "walk ", 5),
            ("a", CONTROL, "walk ", 5),
            ("backspace", 0, "", 0),
        ] {
            assert!(search.take_key(&format!("key.keyboard.{key}"), modifiers));
            assert_eq!((search.input.text(), search.input.cursor()), (text, cursor));
        }
        search.input.set_text("warp");
        assert!(search.take_key("key.keyboard.u", CONTROL));
        assert_eq!(search.input.text(), "");
        for key in ["escape", "enter", "keypad.enter"] {
            search.input.focus();
            assert!(search.take_key(&format!("key.keyboard.{key}"), 0));
            assert!(!search.input.is_focused());
            assert!(!search.take_key(&format!("key.keyboard.{key}"), 0));
        }
    }

    #[test]
    fn closing_the_screen_keeps_the_query() {
        let mut search = open_bar("warp");
        search.input.focus();
        search.screen_closed();
        assert!(!search.input.is_focused());
        assert_eq!(search.kind, ContainerKind::NonContainer);
        assert_eq!(search.bar, None);
        assert_eq!(search.input.query().raw(), "warp");
    }

    #[test]
    fn visible_text_follows_the_caret() {
        let widths = [6.0; 10];
        assert_eq!(visible_range(&widths, 0, 30.0), (0, 5));
        assert_eq!(visible_range(&widths, 3, 30.0), (0, 5));
        assert_eq!(visible_range(&widths, 7, 30.0), (2, 7));
        assert_eq!(visible_range(&widths, 10, 30.0), (5, 10));
        assert_eq!(visible_range(&widths, 10, 99.0), (0, 10));
        assert_eq!(visible_range(&[], 0, 30.0), (0, 0));
    }

    #[test]
    fn bar_shows_the_placeholder_or_the_text_inside_itself() {
        let show = |text: &str, focused: bool| {
            let mut input = SearchBox::default();
            input.set_text(text);
            if focused {
                input.focus();
            }
            let mut recorder = Recorder::default();
            draw_bar(&mut recorder, BAR, &input, false);
            for ([x, y, w, h], _) in &recorder.fills {
                assert!(*x >= BAR[0] && x + w <= BAR[0] + BAR[2]);
                assert!(*y >= BAR[1] && y + h <= BAR[1] + BAR[3]);
            }
            let caret = recorder.fills.iter().any(|&(_, argb)| argb == BAR_TEXT);
            assert_eq!(caret, focused);
            let texts = recorder.texts.into_iter();
            texts.map(|(text, _)| text).collect::<Vec<_>>()
        };
        assert_eq!(show("", false), [PLACEHOLDER]);
        assert!(show("", true).is_empty());
        assert_eq!(show("warp", false), [CLEAR, "warp"]);
        let long = "abcdefghijklmnopqrstuvwxyz";
        assert_eq!(show(long, false), [CLEAR, "abcdefghijklmnopq"]);
        assert_eq!(show(long, true), [CLEAR, "jklmnopqrstuvwxyz"]);
    }

    #[test]
    fn typed_filters_find_parsed_items() {
        let lore = ["§a+195% §7Walk Speed", "§5Mythic Wand"];
        let warp = items::parse("§5Warp", &lore).unwrap();
        let mut search = open_bar("");
        let mut finds = |text: &str, name: &str, item: Option<&WynnItem>| {
            search.input.set_text(text);
            search.finds(name, item)
        };
        for (text, found) in [
            ("", None),
            ("sort:level", None),
            ("walkSpeed:oops", None),
            ("warp", Some(true)),
            ("rarity:mythic ws:>=195", Some(true)),
            ("ws:>195", Some(false)),
            ("@legendary", Some(false)),
            ("!@legendary", Some(true)),
            ("type:weapon warp", Some(true)),
            // The valid part still filters.
            ("@legendary ws:oops", Some(false)),
            // Nothing tells this item's roll.
            ("overall:>0", Some(false)),
        ] {
            assert_eq!(finds(text, "§5Warp", Some(&warp)), found, "{text}");
        }
        // What isn't parsed is still found by its name, but passes no filter.
        assert_eq!(finds("scroll", "§bDetlas Scroll", None), Some(true));
        assert_eq!(finds("warp", "§bDetlas Scroll", None), Some(false));
        assert_eq!(finds("ws:>1", "§bDetlas Scroll", None), Some(false));
    }

    #[test]
    fn overall_filters_use_the_estimated_roll() {
        let lore = ["§a+195% §7Walk Speed", "§5Mythic Wand"];
        let mut warp = items::parse("§5Warp", &lore).unwrap();
        warp.stats[0].gauge = Some(items::RollGauge {
            stage: items::RollGauge::STAGES / 2,
            perfect: false,
        });
        let mut search = open_bar("overall:50%");
        assert_eq!(search.finds("§5Warp", Some(&warp)), Some(true));
        search.input.set_text("overall:>50");
        assert_eq!(search.finds("§5Warp", Some(&warp)), Some(false));
    }

    #[test]
    fn border_shows_errors_until_they_are_fixed() {
        let mut search = open_bar("");
        let mut border = |text: &str, focused: bool| {
            search.input.set_text(text);
            if focused {
                search.input.focus();
            } else {
                search.input.unfocus();
            }
            let invalid = !search.query.of(search.input.text()).errors().is_empty();
            let mut recorder = Recorder::default();
            draw_bar(&mut recorder, BAR, &search.input, invalid);
            // After the background.
            let sides: Vec<u32> = recorder.fills[1..5].iter().map(|&(_, c)| c).collect();
            assert!(sides.iter().all(|&color| color == sides[0]));
            sides[0]
        };
        assert_eq!(border("level:abc", true), BAR_BORDER_ERROR);
        assert_eq!(border("level:abc", false), BAR_BORDER_ERROR);
        assert_eq!(border("level:100", true), BAR_BORDER_FOCUSED);
        assert_eq!(border("level:100", false), BAR_BORDER);
        assert_eq!(border("warp sort:", false), BAR_BORDER);
        assert_eq!(border("", false), BAR_BORDER);
    }

    #[test]
    fn finished_listings_have_a_status_badge() {
        let mut listings = ListingStatuses::default();
        let mut shown = |lore: &[&str], badge: Option<Badge>| {
            let lore: Vec<String> = lore.iter().map(|&line| line.to_owned()).collect();
            let status = listings.get_or_parse("Selling 1x Warp", &lore);
            // Remembered.
            assert_eq!(listings.get_or_parse("Selling 1x Warp", &lore), status);
            let marks = SlotMarks {
                at: AT,
                badge,
                status,
                locked: false,
                found: None,
                bar: None,
            };
            let mut recorder = Recorder::default();
            draw_marks(&mut recorder, &marks);
            recorder.texts
        };
        let left = [11.0, 21.0];
        let right = [20.5, 21.0];
        for (line, letter) in [("Sold", "S"), ("Status: Expired", "E"), ("Fulfilled", "F")] {
            assert_eq!(
                shown(&["Price: 5le", line], None),
                [(letter.to_owned(), left)]
            );
        }
        assert!(shown(&["Price: 5le"], None).is_empty());
        // Without a price, it isn't a listing.
        assert!(shown(&["Sold"], None).is_empty());
        // The item's own badge keeps its corner.
        assert_eq!(
            shown(&["Price: 5le", "Sold"], Some(Badge::Tier(6))),
            [("6".to_owned(), left), ("S".to_owned(), right)]
        );
        assert_eq!(
            shown(&["Price: 5le", "Sold"], Some(Badge::Unidentified)),
            [("?".to_owned(), right), ("S".to_owned(), left)]
        );
        assert_eq!(listings.0.len(), 5);
    }

    #[test]
    fn remembered_listings_are_bounded() {
        let mut listings = ListingStatuses::default();
        for price in 1..=MAX_LISTINGS + 1 {
            let lore = [format!("Price: {price}e"), "Sold".to_owned()];
            let status = listings.get_or_parse("Warp", &lore);
            assert_eq!(status, Some(TradeStatus::Sold));
            assert!(listings.0.len() <= MAX_LISTINGS);
        }
    }
}
