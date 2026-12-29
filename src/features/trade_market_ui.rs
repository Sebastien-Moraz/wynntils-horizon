//! Trade market helpers: a local price history of the listings seen, deal highlights, quick
//! filter chips, and the lines of tooltips and of `/wynn tm`.
//!
//! Prices given to this module are those of a whole listing, in emeralds, with its item count
//! (`TradeListing::total_price` and `TradeListing::quantity`); the history keeps unit prices.

#![deny(unsafe_code)]

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::Path;

use mod_api::{DrawContext, ScreenView};

use crate::core::containers::ContainerKind;
use crate::core::text_strip::clean;
use crate::core::trade_market::{TradeListing, TradeStatus, format_price};
use crate::features::config_store;
use crate::features::styled_text::from_mod_text;

const FILE_NAME: &str = "tm_prices.toml";

/// Item names kept. Once full, the least seen one makes room for a new one.
const MAX_ITEMS: usize = 2000;
/// Listings remembered so that one drawn again isn't counted again.
const MAX_SEEN: usize = 4096;
/// The most items `/wynn tm` lists.
const MAX_SUMMARY: usize = 10;

/// Listings needed before a price is called good or high.
const MIN_SAMPLES: u64 = 2;
/// At or under this percentage of the average, a price is a good deal.
const DEAL_PERCENT: u128 = 85;
/// At or over this one, it is overpriced.
const OVERPRICED_PERCENT: u128 = 125;

const HISTORY_TEXT: u32 = 0xFFAA_AAAA;
const UNIT_TEXT: u32 = 0xFFFF_FFFF;
const DEAL_TEXT: u32 = 0xFF55_FF55;
const OVERPRICED_TEXT: u32 = 0xFFFF_5555;

/// The quick filters' labels and the search queries they set; `Clear` sets an empty one.
const CHIPS: [(&str, &str); 5] = [
    ("Mythic", "rarity:mythic"),
    ("Fabled", "rarity:fabled"),
    ("Legendary", "rarity:legendary"),
    ("High Roll", "overall:>=80 sort:overall"),
    ("Clear", ""),
];
const CHIP_WIDTH: f32 = 54.0;
const CHIP_HEIGHT: f32 = 13.0;
/// Between chips, and between them and the panel.
const CHIP_GAP: f32 = 2.0;
const CHIP_BACKGROUND: u32 = 0xD010_1010;
const CHIP_HOVERED: u32 = 0xE040_4040;
const CHIP_TEXT: u32 = 0xFFFF_FFFF;

/// The unit prices seen of one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PriceStats {
    min: u64,
    max: u64,
    total: u64,
    count: u64,
}

/// What the history says of one item, in unit prices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceSummary {
    pub min: u64,
    pub max: u64,
    /// Rounded down.
    pub avg: u64,
    pub samples: u64,
}

/// How a price compares with those seen before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    Good,
    Fair,
    Overpriced,
}

impl PriceStats {
    fn summary(&self) -> PriceSummary {
        PriceSummary {
            min: self.min,
            max: self.max,
            avg: self.total / self.count,
            samples: self.count,
        }
    }

    /// `None` without enough samples to tell.
    fn classify(&self, unit_price: u64) -> Option<Deal> {
        if self.count < MIN_SAMPLES {
            return None;
        }
        // Against the exact average, not the rounded one.
        let price = u128::from(unit_price) * u128::from(self.count) * 100;
        let total = u128::from(self.total);
        Some(if price <= total * DEAL_PERCENT {
            Deal::Good
        } else if price >= total * OVERPRICED_PERCENT {
            Deal::Overpriced
        } else {
            Deal::Fair
        })
    }
}

/// The price history, kept in `tm_prices.toml`.
#[derive(Debug, Default)]
pub struct TradeMarketState {
    items: BTreeMap<String, PriceStats>,
    /// The name, price and amount of the listings counted since the game started.
    seen: HashSet<(String, u64, u32)>,
    /// Whether the history changed since [`TradeMarketState::take_dirty`].
    dirty: bool,
}

impl TradeMarketState {
    /// The saved history; empty if there is none or it can't be read.
    pub fn load() -> Self {
        Self::load_from(&config_store::data_dir().join(FILE_NAME))
    }

    /// Whether the history changed since the last call, and so is worth saving.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&config_store::data_dir().join(FILE_NAME))
    }

    fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map_or_else(|_| Self::default(), |toml| Self::from_toml(&toml))
    }

    /// Through a temporary file, for an interrupted save not to lose the history.
    fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temporary = path.with_extension("toml.tmp");
        std::fs::write(&temporary, self.to_toml())?;
        std::fs::rename(temporary, path)
    }

    fn to_toml(&self) -> String {
        // TOML's integers are signed.
        let int = |value: u64| value.min(i64::MAX as u64);
        self.items
            .iter()
            .map(|(name, stats)| {
                format!(
                    "[[item]]\nname = {}\nmin = {}\nmax = {}\ntotal = {}\ncount = {}\n\n",
                    quote(name),
                    int(stats.min),
                    int(stats.max),
                    int(stats.total),
                    int(stats.count),
                )
            })
            .collect()
    }

    /// Reads what `to_toml` writes. Entries that are incomplete or make no sense are dropped.
    fn from_toml(toml: &str) -> Self {
        let mut state = Self::default();
        let mut blocks: Vec<Vec<&str>> = Vec::new();
        // A name can hold the header's text, so only a line of its own starts an entry.
        for line in toml.lines() {
            if line.trim() == "[[item]]" {
                blocks.push(Vec::new());
            } else if let Some(block) = blocks.last_mut() {
                block.push(line);
            }
        }
        for block in blocks {
            let field = |key: &str| {
                block.iter().find_map(|line| {
                    let (found, value) = line.split_once('=')?;
                    (found.trim() == key).then(|| value.trim())
                })
            };
            let number = |key: &str| field(key)?.parse::<u64>().ok();
            let entry = || {
                let name = unquote(field("name")?)?;
                let stats = PriceStats {
                    min: number("min")?,
                    max: number("max")?,
                    total: number("total")?,
                    count: number("count")?,
                };
                (stats.count > 0 && stats.min <= stats.max).then_some((name, stats))
            };
            if let Some((name, stats)) = entry()
                && state.items.len() < MAX_ITEMS
            {
                state.items.insert(name, stats);
            }
        }
        state
    }

    /// Records a listing of `amount` items for `price_emeralds` in all. Returns whether the
    /// history changed, and so is worth saving.
    ///
    /// The same name, price and amount only count once until the game restarts, so this can be
    /// called every time a listing is shown.
    pub fn observe_listing(&mut self, item_name: &str, price_emeralds: u64, amount: u32) -> bool {
        let name = clean(item_name);
        let Some(unit) = unit_price(price_emeralds, amount) else {
            return false;
        };
        if name.is_empty() {
            return false;
        }
        if self.seen.len() >= MAX_SEEN {
            self.seen.clear();
        }
        if !self.seen.insert((name.clone(), price_emeralds, amount)) {
            return false;
        }
        if !self.items.contains_key(&name) && self.items.len() >= MAX_ITEMS {
            let rarest = self
                .items
                .iter()
                .min_by_key(|(_, stats)| stats.count)
                .map(|(name, _)| name.clone());
            if let Some(rarest) = rarest {
                self.items.remove(&rarest);
            }
        }
        let stats = self.items.entry(name).or_insert(PriceStats {
            min: unit,
            max: unit,
            total: 0,
            count: 0,
        });
        stats.min = stats.min.min(unit);
        stats.max = stats.max.max(unit);
        // A total or count that no longer fits keeps the average as it is.
        if let (Some(total), Some(count)) =
            (stats.total.checked_add(unit), stats.count.checked_add(1))
        {
            stats.total = total;
            stats.count = count;
        }
        self.dirty = true;
        true
    }

    /// Reads a trade market item and records it if it is someone's active offer: the player's own
    /// trades, and finished ones, would skew the history. `None` for what isn't a listing.
    pub fn observe_item<S: AsRef<str>>(&mut self, name: &str, lore: &[S]) -> Option<TradeListing> {
        let listing = TradeListing::parse(name, lore)?;
        if listing.side.is_none() && listing.status == TradeStatus::Active {
            let amount = u32::try_from(listing.quantity).unwrap_or(u32::MAX);
            self.observe_listing(&listing.item_name, listing.total_price, amount);
        }
        Some(listing)
    }

    #[cfg(test)]
    pub fn price_summary(&self, item_name: &str) -> Option<PriceSummary> {
        self.items.get(&clean(item_name)).map(PriceStats::summary)
    }

    #[cfg(test)]
    /// How a listing of `amount` items for `price_emeralds` compares with the history; `None`
    /// with fewer than two listings seen.
    pub fn classify(&self, item_name: &str, price_emeralds: u64, amount: u32) -> Option<Deal> {
        let unit = unit_price(price_emeralds, amount)?;
        self.items.get(&clean(item_name))?.classify(unit)
    }

    /// The lines of `/wynn tm`: the most seen items.
    pub fn format_summary_lines(&self) -> Vec<String> {
        if self.items.is_empty() {
            return vec!["Trade market: no prices seen yet".to_owned()];
        }
        let mut items: Vec<_> = self.items.iter().collect();
        // Stable, so equally seen items stay in the order of their names.
        items.sort_by_key(|(_, stats)| std::cmp::Reverse(stats.count));
        let header = format!("Trade market: {} item(s) tracked", items.len());
        let lines = items.into_iter().take(MAX_SUMMARY).map(|(name, stats)| {
            let summary = stats.summary();
            format!(
                "{name}: avg {} (min {}, max {}, {} seen)",
                format_price(summary.avg),
                format_price(summary.min),
                format_price(summary.max),
                summary.samples,
            )
        });
        std::iter::once(header).chain(lines).collect()
    }

    /// The lines to add to an item's tooltip, with their colours. `listing_price` is that of the
    /// whole listing, for items on sale.
    pub fn tooltip_price_lines(
        &self,
        item_name: &str,
        listing_price: Option<u64>,
        amount: u32,
    ) -> Vec<(String, u32)> {
        let mut lines = Vec::new();
        let unit = listing_price.and_then(|price| unit_price(price, amount));
        if amount > 1
            && let Some(unit) = unit
        {
            lines.push((format!("Unit price: {}", format_price(unit)), UNIT_TEXT));
        }
        let Some(stats) = self.items.get(&clean(item_name)) else {
            return lines;
        };
        let summary = stats.summary();
        lines.push((
            format!(
                "Seen avg: {} ({} seen)",
                format_price(summary.avg),
                summary.samples
            ),
            HISTORY_TEXT,
        ));
        lines.push((
            format!(
                "Seen range: {} - {}",
                format_price(summary.min),
                format_price(summary.max)
            ),
            HISTORY_TEXT,
        ));
        let Some(unit) = unit else {
            return lines;
        };
        // How far from the average, in whole percent of it.
        let percent = || {
            let average = u128::from(stats.total);
            let price = u128::from(unit) * u128::from(stats.count);
            price.abs_diff(average) * 100 / average.max(1)
        };
        match stats.classify(unit) {
            Some(Deal::Good) => {
                lines.push((format!("Good deal: {}% under avg", percent()), DEAL_TEXT));
            }
            Some(Deal::Overpriced) => {
                lines.push((
                    format!("Overpriced: {}% over avg", percent()),
                    OVERPRICED_TEXT,
                ));
            }
            Some(Deal::Fair) | None => {}
        }
        lines
    }
}

/// `None` for a listing without items or a price. Fractions of an emerald are dropped.
fn unit_price(price_emeralds: u64, amount: u32) -> Option<u64> {
    price_emeralds
        .checked_div(u64::from(amount))
        .filter(|&unit| unit > 0)
}

/// A TOML basic string. `text` has no control characters but those `clean` leaves, which are
/// dropped.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars().filter(|c| !c.is_control()) {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn unquote(text: &str) -> Option<String> {
    let mut chars = text.strip_prefix('"')?.strip_suffix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' { chars.next()? } else { c });
    }
    Some(out)
}

fn is_trade_market(screen: &ScreenView<'_>) -> bool {
    let title = screen.title.map(from_mod_text);
    ContainerKind::classify(screen.id, title.as_ref(), Some(screen.slots))
        == ContainerKind::TradeMarket
}

/// The chips are stacked left of the panel, as the search bar is above it.
fn chip_rect(panel: [f32; 4], index: usize) -> [f32; 4] {
    let x = (panel[0] - CHIP_GAP - CHIP_WIDTH).max(CHIP_GAP);
    let y = panel[1] + index as f32 * (CHIP_HEIGHT + CHIP_GAP);
    [x, y, CHIP_WIDTH, CHIP_HEIGHT]
}

fn contains([x, y, w, h]: [f32; 4], at: [f32; 2]) -> bool {
    (x..x + w).contains(&at[0]) && (y..y + h).contains(&at[1])
}

/// Draws the quick filter chips over a trade market screen, and nothing over others.
pub fn draw_quick_filters(draw: &mut dyn DrawContext, screen: &ScreenView<'_>) {
    if !is_trade_market(screen) {
        return;
    }
    for (index, (label, _)) in CHIPS.iter().enumerate() {
        let rect = chip_rect(screen.rect, index);
        let background = if contains(rect, screen.mouse) {
            CHIP_HOVERED
        } else {
            CHIP_BACKGROUND
        };
        draw.fill(rect, background);
        let x = rect[0] + (rect[2] - draw.text_width(label)) / 2.0;
        draw.text(label, [x, rect[1] + 3.0], CHIP_TEXT, false);
    }
}

/// The search query of the chip at `mouse` on a trade market screen; empty for `Clear`, and
/// `None` off the chips.
pub fn click_quick_filter(mouse: [f32; 2], screen: &ScreenView<'_>) -> Option<&'static str> {
    if !is_trade_market(screen) {
        return None;
    }
    CHIPS
        .iter()
        .enumerate()
        .find(|&(index, _)| contains(chip_rect(screen.rect, index), mouse))
        .map(|(_, &(_, query))| query)
}

#[cfg(test)]
mod tests {
    use mod_api::Text;

    use super::*;
    use crate::core::search::ItemFilterQuery;

    const PANEL: [f32; 4] = [125.0, 9.0, 176.0, 222.0];

    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<String>,
    }

    impl DrawContext for Recorder {
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text(&mut self, text: &str, _: [f32; 2], _: u32, _: bool) {
            self.texts.push(text.to_owned());
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    fn seen(prices: &[u64]) -> TradeMarketState {
        let mut state = TradeMarketState::default();
        for &price in prices {
            state.observe_listing("Warp", price, 1);
        }
        state
    }

    fn screen<'a>(title: &'a Text, mouse: [f32; 2]) -> ScreenView<'a> {
        // The API's struct can't be built from outside of it.
        mod_api::__private::built::ScreenView {
            id: "inventory",
            menu: Some("minecraft:generic_9x6"),
            title: Some(title),
            rect: PANEL,
            slots: 90,
            mouse,
            partial_tick: 0.0,
        }
        .into()
    }

    #[test]
    fn tracks_unit_prices() {
        let mut state = TradeMarketState::default();
        assert_eq!(state.price_summary("Warp"), None);
        assert!(state.observe_listing("§5Warp", 100, 1));
        assert!(state.observe_listing("Warp", 900, 3));
        assert!(state.observe_listing("Warp", 201, 1));
        assert_eq!(
            state.price_summary("§5Warp"),
            Some(PriceSummary {
                min: 100,
                max: 300,
                avg: 200,
                samples: 3
            })
        );
    }

    #[test]
    fn a_listing_shown_again_is_not_counted_again() {
        let mut state = seen(&[100]);
        assert!(!state.observe_listing("Warp", 100, 1));
        assert!(state.observe_listing("Warp", 200, 2));
        assert_eq!(state.price_summary("Warp").map(|s| s.samples), Some(2));
    }

    #[test]
    fn what_has_no_unit_price_is_ignored() {
        let mut state = TradeMarketState::default();
        assert!(!state.observe_listing("Warp", 100, 0));
        assert!(!state.observe_listing("Warp", 0, 1));
        assert!(!state.observe_listing("Warp", 3, 4));
        assert!(!state.observe_listing("§5 ", 100, 1));
        assert!(state.items.is_empty());
    }

    #[test]
    fn only_others_active_offers_are_observed() {
        let mut state = TradeMarketState::default();
        let lore = ["Price: 2 x 50e"];
        let listing = state.observe_item("§5Warp", &lore).unwrap();
        assert_eq!(listing.total_price, 100);
        state.observe_item("Selling 1x Warp", &["Price: 9le"]);
        state.observe_item("Warp", &["Price: 9le", "Sold"]);
        assert_eq!(state.observe_item("Warp", &["§7Combat Level: 5"]), None);
        assert_eq!(
            state.price_summary("Warp"),
            Some(PriceSummary {
                min: 50,
                max: 50,
                avg: 50,
                samples: 1
            })
        );
    }

    #[test]
    fn the_least_seen_item_makes_room() {
        let mut state = TradeMarketState::default();
        for i in 0..MAX_ITEMS {
            state.observe_listing(&format!("Item {i}"), 10, 1);
            state.observe_listing(&format!("Item {i}"), 11, 1);
        }
        state.items.get_mut("Item 7").unwrap().count = 1;
        state.observe_listing("Warp", 10, 1);
        assert_eq!(state.items.len(), MAX_ITEMS);
        assert_eq!(state.price_summary("Item 7"), None);
        assert!(state.price_summary("Warp").is_some());
    }

    #[test]
    fn classifies_deals_against_the_average() {
        let state = seen(&[90, 110]);
        for (price, deal) in [
            (1, Deal::Good),
            (85, Deal::Good),
            (86, Deal::Fair),
            (124, Deal::Fair),
            (125, Deal::Overpriced),
        ] {
            assert_eq!(state.classify("Warp", price, 1), Some(deal), "{price}");
            assert_eq!(state.classify("Warp", price * 4, 4), Some(deal), "{price}");
        }
        assert_eq!(seen(&[100]).classify("Warp", 1, 1), None);
        assert_eq!(state.classify("Idol", 1, 1), None);
        assert_eq!(state.classify("Warp", 1, 0), None);
    }

    #[test]
    fn tooltip_lines() {
        let state = seen(&[90, 110]);
        let texts = |price, amount| -> Vec<String> {
            let lines = state.tooltip_price_lines("§5Warp", price, amount);
            lines.into_iter().map(|(text, _)| text).collect()
        };
        let history = [
            "Seen avg: 1eb 36e (2 seen)",
            "Seen range: 1eb 26e - 1eb 46e",
        ];
        assert_eq!(texts(None, 1), history);
        assert_eq!(texts(Some(100), 1), history);
        assert_eq!(texts(Some(80), 1)[2], "Good deal: 20% under avg");
        assert_eq!(texts(Some(260), 2)[0], "Unit price: 2eb 2e");
        assert_eq!(texts(Some(260), 2)[3], "Overpriced: 30% over avg");
        let colors = state.tooltip_price_lines("Warp", Some(80), 1);
        assert_eq!(colors[2].1, DEAL_TEXT);
        assert!(state.tooltip_price_lines("Idol", Some(80), 1).is_empty());
        assert_eq!(state.tooltip_price_lines("Idol", Some(80), 2).len(), 1);
    }

    #[test]
    fn summary_lists_the_most_seen_first() {
        let mut state = seen(&[100, 200]);
        assert_eq!(
            TradeMarketState::default().format_summary_lines(),
            ["Trade market: no prices seen yet"]
        );
        for i in 0..MAX_SUMMARY {
            state.observe_listing(&format!("Item {i}"), 5, 1);
        }
        let lines = state.format_summary_lines();
        assert_eq!(lines.len(), MAX_SUMMARY + 1);
        assert_eq!(lines[0], "Trade market: 11 item(s) tracked");
        assert_eq!(
            lines[1],
            "Warp: avg 2eb 22e (min 1eb 36e, max 3eb 8e, 2 seen)"
        );
    }

    #[test]
    fn history_is_saved_and_loaded_back() {
        let dir = std::env::temp_dir().join(format!("wynntils_horizon_tm_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join(FILE_NAME);
        assert!(TradeMarketState::load_from(&path).items.is_empty());

        let mut state = seen(&[100, 300]);
        state.observe_listing(r#"Odd "name" \ [[item]] = #"#, 7, 1);
        state.save_to(&path).unwrap();
        assert_eq!(TradeMarketState::load_from(&path).items, state.items);

        // A second save replaces the first.
        state.observe_listing("Warp", 500, 1);
        state.save_to(&path).unwrap();
        assert_eq!(TradeMarketState::load_from(&path).items, state.items);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_entries_are_dropped() {
        let toml = "junk\n[[item]]\nname = \"A\"\nmin = 1\nmax = 2\ntotal = 3\ncount = 0\n\
                    [[item]]\nname = \"B\"\nmin = 1\n\
                    [[item]]\nname = \"C\"\nmin = 1\nmax = 2\ntotal = 3\ncount = 2\n";
        let state = TradeMarketState::from_toml(toml);
        assert_eq!(state.items.keys().collect::<Vec<_>>(), ["C"]);
    }

    #[test]
    fn chips_are_hit_where_they_are_drawn() {
        let title = Text::literal("What would you like to reveal?");
        let mut recorder = Recorder::default();
        draw_quick_filters(&mut recorder, &screen(&title, [0.0, 0.0]));
        assert_eq!(recorder.texts, CHIPS.map(|(label, _)| label));
        for (&([x, y, w, h], _), (_, query)) in recorder.fills.iter().zip(CHIPS) {
            assert!(x >= 0.0 && x + w <= PANEL[0]);
            for at in [[x, y], [x + w - 0.5, y + h - 0.5]] {
                assert_eq!(click_quick_filter(at, &screen(&title, at)), Some(query));
            }
        }
        let [x, y, _, h] = recorder.fills[0].0;
        for at in [[x - 0.5, y], [x, y - 0.5], [x, y + h + 0.5], [200.0, 100.0]] {
            assert_eq!(click_quick_filter(at, &screen(&title, at)), None, "{at:?}");
        }
    }

    #[test]
    fn chips_are_only_on_the_trade_market() {
        let title = Text::literal("Chest");
        let at = [chip_rect(PANEL, 0)[0], PANEL[1]];
        let mut recorder = Recorder::default();
        draw_quick_filters(&mut recorder, &screen(&title, at));
        assert!(recorder.fills.is_empty() && recorder.texts.is_empty());
        assert_eq!(click_quick_filter(at, &screen(&title, at)), None);
    }

    #[test]
    fn chip_queries_are_valid_searches() {
        for (label, query) in CHIPS {
            let parsed = ItemFilterQuery::parse(query);
            assert!(parsed.errors().is_empty(), "{label}");
            assert_eq!(parsed.is_empty(), query.is_empty(), "{label}");
        }
    }
}
