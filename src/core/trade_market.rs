//! Trade market: emerald prices, tax, listings read from item lore, quick searches and a history
//! of trades.
//!
//! Prices are whole emeralds in a `u64`.

use std::collections::VecDeque;

use super::search::SearchQuery;
use super::text_strip::clean;

pub const EMERALD_BLOCK: u64 = 64;
pub const LIQUID_EMERALD: u64 = 64 * EMERALD_BLOCK;
pub const LIQUID_EMERALD_STACK: u64 = 64 * LIQUID_EMERALD;

/// Units prices are written in, largest first.
const UNITS: [(&str, u64); 4] = [
    ("stx", LIQUID_EMERALD_STACK),
    ("le", LIQUID_EMERALD),
    ("eb", EMERALD_BLOCK),
    ("e", 1),
];

/// Reads a price such as `1.5stx`, `1stx 12le`, `45e`, `20k`, `15,000²` or the market's own
/// `5¼² 9²½ 55²`. A number without a unit is in emeralds, and can only come last.
///
/// Fractions of an emerald are dropped from each term. `None` if any part of the text isn't a
/// price, or if it is too large.
pub fn parse_price(text: &str) -> Option<u64> {
    let text = clean(text).to_ascii_lowercase();
    if text.is_empty() {
        return None;
    }
    let mut total: u64 = 0;
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let (number, after) = split_while(rest, |c| c.is_ascii_digit() || matches!(c, '.' | ','));
        let (unit, after) = split_while(after.trim_start(), |c| {
            c.is_ascii_alphabetic() || matches!(c, '²' | '½' | '¼')
        });
        if unit.is_empty() && !after.is_empty() {
            return None;
        }
        total = total.checked_add(scaled(number, unit_value(unit)?)?)?;
        rest = after.trim_start();
    }
    Some(total)
}

/// Splits `text` after its longest start made of characters that `matches`.
fn split_while(text: &str, matches: impl Fn(char) -> bool) -> (&str, &str) {
    text.split_at(text.find(|c| !matches(c)).unwrap_or(text.len()))
}

fn unit_value(unit: &str) -> Option<u64> {
    Some(match unit {
        "" | "e" | "em" | "emerald" | "emeralds" | "²" => 1,
        "b" | "eb" | "²½" => EMERALD_BLOCK,
        "l" | "le" | "¼²" => LIQUID_EMERALD,
        "s" | "stx" | "stack" | "stacks" => LIQUID_EMERALD_STACK,
        "k" => 1_000,
        "m" => 1_000_000,
        _ => return None,
    })
}

/// `number`, which can have decimals and thousands separators, times `unit`.
fn scaled(number: &str, unit: u64) -> Option<u64> {
    let Some((whole, decimals)) = number.split_once('.') else {
        return parse_integer(number)?.checked_mul(unit);
    };
    // There is nothing smaller than an emerald.
    if unit == 1 || decimals.is_empty() || !decimals.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let whole = if whole.is_empty() {
        0
    } else {
        parse_integer(whole)?
    };
    // Digits past the ninth are worth less than an emerald in every unit.
    let decimals = decimals.get(..9).unwrap_or(decimals);
    let divisor = 10_u64.pow(u32::try_from(decimals.len()).ok()?);
    let fraction = decimals.parse::<u64>().ok()? * unit / divisor;
    whole.checked_mul(unit)?.checked_add(fraction)
}

/// `15000` or `15,000`. Misplaced separators are refused, as `1,5` is likely meant as a decimal.
fn parse_integer(text: &str) -> Option<u64> {
    let mut groups = text.split(',');
    let first = groups.next()?;
    let grouped = text.len() > first.len();
    if (grouped && !(1..=3).contains(&first.len())) || groups.any(|group| group.len() != 3) {
        return None;
    }
    let digits = text.replace(',', "");
    // `u64::from_str` would take a sign.
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The exact price in units, like `1stx 12le 3eb 5e`.
pub fn format_price(emeralds: u64) -> String {
    let mut rest = emeralds;
    let mut parts = Vec::new();
    for (symbol, value) in UNITS {
        if rest >= value {
            parts.push(format!("{}{symbol}", rest / value));
            rest %= value;
        }
    }
    if parts.is_empty() {
        return "0e".to_owned();
    }
    parts.join(" ")
}

/// The price in its largest unit, like `1.5stx`, rounded down to two decimals.
pub fn format_price_short(emeralds: u64) -> String {
    let (symbol, value) = UNITS
        .into_iter()
        .find(|&(_, value)| emeralds >= value)
        .unwrap_or(("e", 1));
    let whole = emeralds / value;
    let hundredths = emeralds % value * 100 / value;
    let number = format!("{whole}.{hundredths:02}");
    let number = number.trim_end_matches('0').trim_end_matches('.');
    format!("{number}{symbol}")
}

/// The price in emeralds as the market writes it, like `15,000²`.
pub fn format_emeralds(emeralds: u64) -> String {
    let digits = emeralds.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out.push('²');
    out
}

/// The market's cut. It is added to what the seller asks for: an item sold for 100 emeralds is
/// listed at 105, and the seller gets 100.
///
/// It is rounded for each unit, so these methods take unit prices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TaxRate {
    #[default]
    Standard,
    /// For Silverbull subscribers.
    Silverbull,
}

impl TaxRate {
    pub fn percent(self) -> u64 {
        match self {
            Self::Standard => 5,
            Self::Silverbull => 3,
        }
    }

    /// The listed price of an item its seller gets `received` for.
    pub fn with_tax(self, received: u64) -> u64 {
        saturate(u128::from(received) * u128::from(100 + self.percent()) / 100)
    }

    /// What the seller gets for an item listed at `listed`: the most that is listed at no more
    /// than that. The inverse of [`Self::with_tax`].
    pub fn without_tax(self, listed: u64) -> u64 {
        saturate(((u128::from(listed) + 1) * 100 - 1) / u128::from(100 + self.percent()))
    }

    /// The part of `listed` the market keeps.
    pub fn tax_on(self, listed: u64) -> u64 {
        listed - self.without_tax(listed)
    }

    /// The gain, or loss if negative, from selling `quantity` items listed at `listed` each that
    /// were bought for `cost` each.
    pub fn net_profit(self, listed: u64, cost: u64, quantity: u64) -> i64 {
        let each = i128::from(self.without_tax(listed)) - i128::from(cost);
        saturate_signed(each.saturating_mul(i128::from(quantity)))
    }

    /// The lowest listed price that doesn't lose on an item bought for `cost`.
    pub fn break_even(self, cost: u64) -> u64 {
        self.with_tax(cost)
    }

    /// The highest price at least `by` under `lowest_listed`, the cheapest offer. With 0, it
    /// matches that offer. `None` if that leaves nothing to ask for.
    pub fn undercut(self, lowest_listed: u64, by: u64) -> Option<AskingPrice> {
        let target = lowest_listed.checked_sub(by).filter(|&price| price > 0)?;
        let received = self.without_tax(target);
        Some(AskingPrice {
            received,
            listed: self.with_tax(received),
        })
    }
}

/// Both sides of a sell offer's unit price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskingPrice {
    /// What the seller gets, which is the price the sell menu asks for.
    pub received: u64,
    /// What buyers see.
    pub listed: u64,
}

fn saturate(value: u128) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn saturate_signed(value: i128) -> i64 {
    i64::try_from(value).unwrap_or(if value < 0 { i64::MIN } else { i64::MAX })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TradeSide {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TradeStatus {
    /// Also the status of listings that don't state one.
    #[default]
    Active,
    Sold,
    Expired,
    /// A buy order that got all its items.
    Fulfilled,
}

impl TradeStatus {
    /// Reads a complete, lowercase status. Text that only mentions one is not a status.
    fn parse(text: &str) -> Option<Self> {
        Some(match text.trim_end_matches(['!', '.']) {
            "active" => Self::Active,
            "sold" | "sold out" | "item sold" => Self::Sold,
            "expired" | "offer expired" | "order expired" | "listing expired" => Self::Expired,
            "fulfilled" | "order fulfilled" => Self::Fulfilled,
            _ => return None,
        })
    }
}

/// An offer or an order of the trade market.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeListing {
    /// Without the `Selling 8x` of the player's own trades.
    pub item_name: String,
    /// Set for the player's own trades, which are named after it.
    pub side: Option<TradeSide>,
    pub unit_price: u64,
    /// The discounted unit price for Silverbull subscribers, when there is one.
    pub silverbull_price: Option<u64>,
    pub quantity: u64,
    /// The stated total, or else the unit price times the quantity.
    pub total_price: u64,
    pub status: TradeStatus,
    pub time_remaining_secs: Option<u64>,
}

impl TradeListing {
    /// Reads a listing from an item's name and lore, or `None` if they show no price.
    ///
    /// Shops write their prices the same way, so this is only for items of a trade market menu.
    ///
    /// The `Price:` section and the names follow Wynntils' patterns. No capture of a listing's
    /// status, time, or separate quantity and total was available: those are read from the
    /// plainest wordings, and anything else is ignored.
    pub fn parse<S: AsRef<str>>(name: &str, lore: &[S]) -> Option<Self> {
        let title = Title::parse(name);
        let facts = LoreFacts::read(lore);
        let quantity = facts.quantity.or(title.quantity).unwrap_or(1);
        let unit_price = facts
            .unit_price
            .or(title.unit_price)
            .or_else(|| facts.total_price.map(|total| total / quantity))
            .filter(|&price| price > 0)?;
        Some(Self {
            item_name: title.item_name,
            side: title.side,
            unit_price,
            silverbull_price: facts.silverbull_price,
            quantity,
            total_price: facts
                .total_price
                .unwrap_or_else(|| unit_price.saturating_mul(quantity)),
            status: facts.status.unwrap_or_default(),
            time_remaining_secs: facts.time_remaining_secs,
        })
    }

    /// What one item costs a buyer, who gets the discount if they are a Silverbull subscriber.
    pub fn unit_price_for(&self, buyer: TaxRate) -> u64 {
        match buyer {
            TaxRate::Standard => self.unit_price,
            TaxRate::Silverbull => self.silverbull_price.unwrap_or(self.unit_price),
        }
    }
}

/// What a listing's name states: `Selling 8x Item`, `Buying 8x Item for 12² Each`, `8x Item` or
/// just `Item`.
#[derive(Default)]
struct Title {
    item_name: String,
    side: Option<TradeSide>,
    quantity: Option<u64>,
    unit_price: Option<u64>,
}

impl Title {
    fn parse(name: &str) -> Self {
        let name = clean(name);
        let (side, rest) = if let Some(rest) = name.strip_prefix("Selling ") {
            (Some(TradeSide::Sell), rest)
        } else if let Some(rest) = name.strip_prefix("Buying ") {
            (Some(TradeSide::Buy), rest)
        } else {
            (None, name.as_str())
        };
        let counted = rest.split_once(' ').and_then(|(count, item)| {
            let digits = match count.strip_suffix('x') {
                Some(digits) => digits,
                // A bare number can start an item's own name.
                None if side.is_some() => count,
                None => return None,
            };
            Some((parse_quantity(digits)?, item))
        });
        let Some((quantity, item)) = counted else {
            return Self {
                item_name: name,
                ..Self::default()
            };
        };
        let priced = item.strip_suffix(" Each").and_then(|item| {
            let (item, price) = item.rsplit_once(" for ")?;
            Some((item, parse_offer(price)?.unit_price))
        });
        let (item, unit_price) = match priced {
            Some((item, price)) if side.is_some() => (item, Some(price)),
            _ => (item, None),
        };
        Self {
            item_name: item.to_owned(),
            side,
            quantity: Some(quantity),
            unit_price,
        }
    }
}

/// What a listing's lore states. The first of repeated lines counts, as the item's own lore
/// follows the market's.
#[derive(Default)]
struct LoreFacts {
    unit_price: Option<u64>,
    silverbull_price: Option<u64>,
    quantity: Option<u64>,
    total_price: Option<u64>,
    status: Option<TradeStatus>,
    time_remaining_secs: Option<u64>,
}

impl LoreFacts {
    fn read<S: AsRef<str>>(lore: &[S]) -> Self {
        let lines: Vec<String> = lore
            .iter()
            .map(|line| clean(line.as_ref()).to_ascii_lowercase())
            .collect();
        let mut facts = Self::default();
        for (i, line) in lines.iter().enumerate() {
            let line = without_bullet(line);
            if let Some(time) = line.strip_prefix("expires in ") {
                set_once(&mut facts.time_remaining_secs, parse_duration(time));
                continue;
            }
            let Some((label, value)) = line.split_once(':') else {
                set_once(&mut facts.status, TradeStatus::parse(line));
                continue;
            };
            // A label alone on its line is about the next one.
            let value = match value.trim() {
                "" => lines.get(i + 1).map_or("", |next| without_bullet(next)),
                value => value,
            };
            facts.read_labelled(label.trim_end(), value);
        }
        facts
    }

    fn read_labelled(&mut self, label: &str, value: &str) {
        match label {
            "price" | "unit price" | "per unit" | "price each" | "price per unit" => {
                if self.unit_price.is_none()
                    && let Some(offer) = parse_offer(value)
                {
                    self.unit_price = Some(offer.unit_price);
                    self.silverbull_price = offer.silverbull_price;
                    set_once(&mut self.quantity, offer.quantity);
                }
            }
            "total" | "total price" => {
                let total = parse_offer(value).map(|offer| offer.unit_price);
                set_once(&mut self.total_price, total);
            }
            "quantity" | "amount" => {
                let count = value.strip_suffix('x').unwrap_or(value);
                set_once(&mut self.quantity, parse_quantity(count));
            }
            "status" => set_once(&mut self.status, TradeStatus::parse(value)),
            "time left" | "time remaining" | "expires in" => {
                set_once(&mut self.time_remaining_secs, parse_duration(value));
            }
            _ => {}
        }
    }
}

fn set_once<T>(fact: &mut Option<T>, value: Option<T>) {
    if fact.is_none() {
        *fact = value;
    }
}

fn without_bullet(line: &str) -> &str {
    line.strip_prefix("- ").unwrap_or(line)
}

fn parse_quantity(text: &str) -> Option<u64> {
    parse_integer(text).filter(|&quantity| quantity > 0)
}

#[derive(Debug, PartialEq, Eq)]
struct Offer {
    quantity: Option<u64>,
    unit_price: u64,
    silverbull_price: Option<u64>,
}

/// Reads `525² (8²½ 13²)`, `8 x 127² (1²½ 63²)` or the discounted `308 x 16² ✮ 15² (15²)`. The
/// price can follow a `✔` or `✖`, for whether the player can afford it.
fn parse_offer(text: &str) -> Option<Offer> {
    // The brackets repeat the price in larger units.
    let text = text.split_once('(').map_or(text, |(price, _)| price);
    let (text, discounted) = match text.split_once('✮') {
        Some((text, discounted)) => (text, Some(discounted)),
        None => (text, None),
    };
    let (quantity, price) = match text.split_once("x ") {
        Some((count, price)) => (Some(parse_quantity(count.trim())?), price),
        None => (None, text),
    };
    let price = price.trim_start().trim_start_matches(['✔', '✖']);
    Some(Offer {
        quantity,
        unit_price: parse_price(price)?,
        silverbull_price: discounted.and_then(parse_price),
    })
}

/// Seconds in a lowercase `2d 5h`, `1h30m` or `3 days, 2 hours`. A bare number has no unit, so it
/// is not a duration.
fn parse_duration(text: &str) -> Option<u64> {
    let mut rest = text.trim();
    let mut total: u64 = 0;
    loop {
        let (number, after) = split_while(rest, |c| c.is_ascii_digit());
        let (unit, after) = split_while(after.trim_start(), |c| c.is_ascii_alphabetic());
        let scale = match unit {
            "w" | "week" | "weeks" => 7 * 86_400,
            "d" | "day" | "days" => 86_400,
            "h" | "hour" | "hours" => 3_600,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            _ => return None,
        };
        total = total.checked_add(number.parse::<u64>().ok()?.checked_mul(scale)?)?;
        if after.is_empty() {
            return Some(total);
        }
        rest = after.strip_prefix(',').unwrap_or(after).trim_start();
    }
}

/// A saved quick search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeFilterPreset {
    pub name: String,
    /// As typed in the search bar.
    pub query: String,
}

impl TradeFilterPreset {
    pub fn search(&self) -> SearchQuery {
        SearchQuery::parse(&self.query)
    }
}

/// The saved quick searches, in the order they were added. Names are unique, ignoring case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TradeFilterPresets {
    presets: Vec<TradeFilterPreset>,
}

impl TradeFilterPresets {
    pub fn presets(&self) -> &[TradeFilterPreset] {
        &self.presets
    }

    pub fn get(&self, name: &str) -> Option<&TradeFilterPreset> {
        self.position(name).map(|i| &self.presets[i])
    }

    /// Adds a preset, or replaces the one of the same name in its place. Does nothing and returns
    /// false if the name or the query is blank.
    pub fn save(&mut self, name: &str, query: &str) -> bool {
        let (name, query) = (name.trim(), query.trim());
        if name.is_empty() || query.is_empty() {
            return false;
        }
        let preset = TradeFilterPreset {
            name: name.to_owned(),
            query: query.to_owned(),
        };
        match self.position(name) {
            Some(i) => self.presets[i] = preset,
            None => self.presets.push(preset),
        }
        true
    }

    pub fn remove(&mut self, name: &str) -> Option<TradeFilterPreset> {
        self.position(name).map(|i| self.presets.remove(i))
    }

    fn position(&self, name: &str) -> Option<usize> {
        let name = name.trim().to_lowercase();
        self.presets
            .iter()
            .position(|preset| preset.name.to_lowercase() == name)
    }
}

/// A completed trade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeRecord {
    pub side: TradeSide,
    pub item_name: String,
    pub quantity: u64,
    /// Emeralds paid, or received after tax.
    pub total: u64,
    /// When it happened, on a clock of the caller's choice.
    pub at_secs: u64,
}

impl TradeRecord {
    pub fn bought(item_name: &str, quantity: u64, unit_price: u64, at_secs: u64) -> Self {
        Self {
            side: TradeSide::Buy,
            item_name: item_name.to_owned(),
            quantity,
            total: unit_price.saturating_mul(quantity),
            at_secs,
        }
    }

    /// `listed` is the unit price buyers saw, and `rate` the seller's.
    pub fn sold(item_name: &str, quantity: u64, listed: u64, rate: TaxRate, at_secs: u64) -> Self {
        Self {
            side: TradeSide::Sell,
            item_name: item_name.to_owned(),
            quantity,
            total: rate.without_tax(listed).saturating_mul(quantity),
            at_secs,
        }
    }
}

/// The latest trades, and totals of all those recorded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TradeHistory {
    /// Oldest first.
    records: VecDeque<TradeRecord>,
    spent: u64,
    earned: u64,
}

impl TradeHistory {
    /// How many trades are kept. Older ones only count in the totals.
    pub const CAPACITY: usize = 100;

    pub fn record(&mut self, trade: TradeRecord) {
        let total = match trade.side {
            TradeSide::Buy => &mut self.spent,
            TradeSide::Sell => &mut self.earned,
        };
        *total = total.saturating_add(trade.total);
        if self.records.len() >= Self::CAPACITY {
            self.records.pop_front();
        }
        self.records.push_back(trade);
    }

    /// The kept trades, latest first.
    pub fn recent(&self) -> impl Iterator<Item = &TradeRecord> {
        self.records.iter().rev()
    }

    /// The kept trades of one side, latest first.
    pub fn recent_on(&self, side: TradeSide) -> impl Iterator<Item = &TradeRecord> {
        self.recent().filter(move |trade| trade.side == side)
    }

    pub fn total_spent(&self) -> u64 {
        self.spent
    }

    pub fn total_earned(&self) -> u64 {
        self.earned
    }

    /// Emeralds earned minus those spent.
    pub fn net_balance(&self) -> i64 {
        saturate_signed(i128::from(self.earned) - i128::from(self.spent))
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [TaxRate; 2] = [TaxRate::Standard, TaxRate::Silverbull];

    fn listing(lore: &[&str]) -> TradeListing {
        TradeListing::parse("§bTorrential Tide", lore).unwrap()
    }

    #[test]
    fn parses_prices() {
        for (text, emeralds) in [
            ("1.5stx", 393_216),
            ("32le", 131_072),
            ("10eb", 640),
            ("45e", 45),
            ("1stx 12le", 311_296),
            ("1stx12le", 311_296),
            ("10stx 5eb", 2_621_760),
            ("15,000²", 15_000),
            ("§f21,111§7²", 21_111),
            ("5¼² 9²½ 55²", 21_111),
            ("1 STX 2 Le", 270_336),
            ("2le 5", 8_197),
            (".5le", 2_048),
            ("0.1le", 409),
            ("1,000.5eb", 64_032),
            ("20k", 20_000),
            ("1.25m", 1_250_000),
            ("1.99999999999999le", 8_191),
            ("0", 0),
        ] {
            assert_eq!(parse_price(text), Some(emeralds), "{text}");
        }
    }

    #[test]
    fn refuses_what_is_not_a_price() {
        for text in [
            "", " ", "le", "abc", "-5le", "+5", "10 5", "5 2le", "1.5", "1.5e", "5.le", "1.2.3le",
            ".", ",", "1,5stx", "1000,000", ",500", "1,00", "12xp", "5le!", "1le, 2eb",
        ] {
            assert_eq!(parse_price(text), None, "{text}");
        }
    }

    #[test]
    fn refuses_prices_that_overflow() {
        assert_eq!(parse_price("18446744073709551615"), Some(u64::MAX));
        assert_eq!(parse_price("18446744073709551616"), None);
        assert_eq!(parse_price("18446744073709551615stx"), None);
        assert_eq!(parse_price("1e 18446744073709551615"), None);
    }

    #[test]
    fn formats_prices() {
        for (emeralds, exact, short, plain) in [
            (0, "0e", "0e", "0²"),
            (45, "45e", "45e", "45²"),
            (64, "1eb", "1eb", "64²"),
            (640, "10eb", "10eb", "640²"),
            (15_000, "3le 42eb 24e", "3.66le", "15,000²"),
            (131_072, "32le", "32le", "131,072²"),
            (311_296, "1stx 12le", "1.18stx", "311,296²"),
            (393_216, "1stx 32le", "1.5stx", "393,216²"),
            (262_145, "1stx 1e", "1stx", "262,145²"),
            (2_621_440, "10stx", "10stx", "2,621,440²"),
        ] {
            assert_eq!(format_price(emeralds), exact);
            assert_eq!(format_price_short(emeralds), short);
            assert_eq!(format_emeralds(emeralds), plain);
        }
    }

    #[test]
    fn exact_formats_parse_back() {
        for emeralds in (0..600_000).step_by(997).chain([u64::MAX]) {
            assert_eq!(parse_price(&format_price(emeralds)), Some(emeralds));
            assert_eq!(parse_price(&format_emeralds(emeralds)), Some(emeralds));
        }
    }

    #[test]
    fn tax_is_added_to_the_sellers_price() {
        assert_eq!(TaxRate::Standard.with_tax(1_000), 1_050);
        assert_eq!(TaxRate::Silverbull.with_tax(1_000), 1_030);
        assert_eq!(TaxRate::Standard.without_tax(1_050), 1_000);
        assert_eq!(TaxRate::Silverbull.without_tax(1_030), 1_000);
        assert_eq!(TaxRate::Standard.tax_on(1_050), 50);
        assert_eq!(TaxRate::Silverbull.tax_on(1_030), 30);
        // Rounded down, so cheap items aren't taxed.
        assert_eq!(TaxRate::Standard.with_tax(19), 19);
        assert_eq!(TaxRate::Standard.with_tax(20), 21);
    }

    #[test]
    fn tax_round_trips() {
        for rate in RATES {
            for price in 0..5_000 {
                assert_eq!(rate.without_tax(rate.with_tax(price)), price);
                assert!(rate.with_tax(rate.without_tax(price)) <= price);
            }
        }
    }

    #[test]
    fn net_profit_is_after_tax() {
        assert_eq!(TaxRate::Standard.net_profit(1_050, 800, 3), 600);
        assert_eq!(TaxRate::Silverbull.net_profit(1_030, 1_100, 2), -200);
        assert_eq!(TaxRate::Standard.net_profit(1_050, 800, 0), 0);
    }

    #[test]
    fn break_even_is_the_lowest_price_without_a_loss() {
        assert_eq!(TaxRate::Standard.break_even(1_000), 1_050);
        for rate in RATES {
            for cost in 1..2_000 {
                let listed = rate.break_even(cost);
                assert_eq!(rate.net_profit(listed, cost, 1), 0);
                assert!(rate.net_profit(listed - 1, cost, 1) < 0);
            }
        }
    }

    #[test]
    fn undercuts_the_cheapest_offer() {
        let price = |received, listed| Some(AskingPrice { received, listed });
        assert_eq!(
            TaxRate::Standard.undercut(1_050, 0),
            price(1_000, 1_050),
            "matches"
        );
        assert_eq!(TaxRate::Standard.undercut(1_050, 1), price(999, 1_048));
        assert_eq!(TaxRate::Silverbull.undercut(1_050, 1), price(1_019, 1_049));
        assert_eq!(TaxRate::Standard.undercut(2, 1), price(1, 1));
        assert_eq!(TaxRate::Standard.undercut(1, 1), None);
        assert_eq!(TaxRate::Standard.undercut(5, 10), None);
        for rate in RATES {
            for lowest in 2..2_000 {
                assert!(rate.undercut(lowest, 0).unwrap().listed <= lowest);
                assert!(rate.undercut(lowest, 1).unwrap().listed < lowest);
            }
        }
    }

    #[test]
    fn extreme_prices_saturate() {
        assert_eq!(TaxRate::Standard.with_tax(u64::MAX), u64::MAX);
        assert!(TaxRate::Standard.without_tax(u64::MAX) < u64::MAX);
        assert_eq!(
            TaxRate::Standard.net_profit(u64::MAX, 0, u64::MAX),
            i64::MAX
        );
        assert_eq!(
            TaxRate::Standard.net_profit(0, u64::MAX, u64::MAX),
            i64::MIN
        );
    }

    /// The price lines are those of Wynntils' tests.
    #[test]
    fn reads_market_price_lines() {
        for (line, quantity, unit, silverbull) in [
            ("§7 - §f525§7² §8(8²½ 13²)", 1, 525, None),
            ("§7 - §f21,111§7² §8(5¼² 9²½ 55²)", 1, 21_111, None),
            ("§7 - §f8 §7x §f127§7² §8(1²½ 63²)", 8, 127, None),
            (
                "§7 - §f308 §7x §f§m16§7§m²§b ✮ 15§3² §8(15²)",
                308,
                16,
                Some(15),
            ),
            ("§6 - §a✔ §f24§7²", 1, 24, None),
            ("§6 - §f1,000 §7x §c✖ §f24§7²", 1_000, 24, None),
        ] {
            let listing = listing(&["", "§6Price:", line, "", "§7Combat Level: 5"]);
            assert_eq!(listing.quantity, quantity, "{line}");
            assert_eq!(listing.unit_price, unit, "{line}");
            assert_eq!(listing.silverbull_price, silverbull, "{line}");
            assert_eq!(listing.total_price, unit * quantity, "{line}");
            assert_eq!(listing.status, TradeStatus::Active);
            assert_eq!(listing.time_remaining_secs, None);
            assert_eq!(listing.item_name, "Torrential Tide");
            assert_eq!(listing.side, None);
        }
    }

    #[test]
    fn the_discount_is_for_silverbull_buyers() {
        let discounted = listing(&["§6Price:", "§7 - §f§m16§7§m²§b ✮ 15§3² §8(15²)"]);
        assert_eq!(discounted.unit_price_for(TaxRate::Standard), 16);
        assert_eq!(discounted.unit_price_for(TaxRate::Silverbull), 15);
        let full = listing(&["§6Price:", "§7 - §f16§7²"]);
        assert_eq!(full.unit_price_for(TaxRate::Silverbull), 16);
    }

    #[test]
    fn reads_labelled_lines() {
        let listing = listing(&[
            "- §7Per Unit:§f 1,050",
            "- §7Quantity:§f 12x",
            "- §7Total Price:§f 12,600² §8(3¼² 4²½ 56²)",
            "§7Status: §aSold!",
            "§7Time Left: §f2d 5h",
        ]);
        assert_eq!(listing.unit_price, 1_050);
        assert_eq!(listing.quantity, 12);
        assert_eq!(listing.total_price, 12_600);
        assert_eq!(listing.status, TradeStatus::Sold);
        assert_eq!(listing.time_remaining_secs, Some(2 * 86_400 + 5 * 3_600));
    }

    #[test]
    fn a_missing_unit_price_comes_from_the_total() {
        let listing = listing(&["Amount: 4", "Total: 2le"]);
        assert_eq!(listing.unit_price, 2_048);
        assert_eq!(listing.total_price, 8_192);
    }

    #[test]
    fn reads_the_status() {
        for (line, status) in [
            ("§aActive", TradeStatus::Active),
            ("§aSold", TradeStatus::Sold),
            ("§cExpired!", TradeStatus::Expired),
            ("§aOrder Fulfilled", TradeStatus::Fulfilled),
            ("Status: Expired", TradeStatus::Expired),
            // Only mentions one.
            ("§7Sold by the blacksmith", TradeStatus::Active),
            ("§7Expired Rations", TradeStatus::Active),
        ] {
            assert_eq!(listing(&["Price: 5le", line]).status, status, "{line}");
        }
    }

    #[test]
    fn reads_the_time_remaining() {
        for (line, secs) in [
            ("§7Expires in §f6d 23h", Some(601_200)),
            ("Expires in: 1h30m", Some(5_400)),
            ("Time Remaining: 3 days, 2 hours", Some(266_400)),
            ("Time Left: 45s", Some(45)),
            ("Time Left: 1w", Some(604_800)),
            ("Time Left: 12", None),
            ("Time Left: soon", None),
            ("Time Left:", None),
            ("Time Left: 99999999999999999999d", None),
        ] {
            let listing = listing(&["Price: 5le", line]);
            assert_eq!(listing.time_remaining_secs, secs, "{line}");
        }
    }

    #[test]
    fn reads_the_players_own_trades() {
        let price = ["§6Price:", "§7 - §f127§7²"];
        let selling = TradeListing::parse("§6Selling 1,200x §fWheat String", &price).unwrap();
        assert_eq!(selling.side, Some(TradeSide::Sell));
        assert_eq!(selling.item_name, "Wheat String");
        assert_eq!(selling.quantity, 1_200);
        assert_eq!(selling.total_price, 152_400);

        let no_lore: [&str; 0] = [];
        let name = "§6Buying 8 §fKey for Ruins§6 for §f127§7² §8(1²½ 63²) Each";
        let buying = TradeListing::parse(name, &no_lore).unwrap();
        assert_eq!(buying.side, Some(TradeSide::Buy));
        assert_eq!(buying.item_name, "Key for Ruins");
        assert_eq!(buying.quantity, 8);
        assert_eq!(buying.unit_price, 127);

        let viewed = TradeListing::parse("§7§l64x §fOak Plank", &price).unwrap();
        assert_eq!(viewed.side, None);
        assert_eq!(viewed.item_name, "Oak Plank");
        assert_eq!(viewed.quantity, 64);
    }

    #[test]
    fn ordinary_names_are_kept_whole() {
        for name in ["Selling Sword", "8 Bit Blade", "Xx Blade", "Buying"] {
            let listing = TradeListing::parse(name, &["Price: 5le"]).unwrap();
            assert_eq!(listing.item_name, name);
            assert_eq!(listing.side, None);
            assert_eq!(listing.quantity, 1);
        }
    }

    #[test]
    fn the_first_price_counts() {
        let listing = listing(&["Price: 2 x 5le", "Price: 9 x 1e", "Quantity: 7"]);
        assert_eq!((listing.quantity, listing.unit_price), (2, 20_480));
    }

    #[test]
    fn items_without_a_price_are_not_listings() {
        let lores: [&[&str]; 7] = [
            &[],
            &["§7Combat Level: 5", "§7Quantity: 3"],
            &["§6Price:"],
            &["§6Price:", "§7Free"],
            &["§6Price:", "§7 - §f0²"],
            &["§6Price:", "§7 - §f0 §7x §f5²"],
            &["§7Highest Buy Offer: §f806 §8(12²½ 38²)"],
        ];
        for lore in lores {
            assert_eq!(TradeListing::parse("Item", lore), None, "{lore:?}");
        }
    }

    #[test]
    fn saves_presets_by_name() {
        let mut presets = TradeFilterPresets::default();
        assert!(presets.save(" Mythics ", " mythic "));
        assert!(presets.save("Keys", "key"));
        assert!(!presets.save(" ", "key"));
        assert!(!presets.save("Empty", " "));
        assert!(presets.save("mythics", "warp"));

        let names: Vec<&str> = presets.presets().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["mythics", "Keys"]);
        let preset = presets.get("MYTHICS").unwrap();
        assert_eq!(preset.query, "warp");
        assert!(preset.search().matches("§5Warp", &["§5Mythic Wand"]));
        assert!(!preset.search().matches("§5Idol", &["§5Mythic Spear"]));

        assert_eq!(presets.remove("KEYS").unwrap().query, "key");
        assert_eq!(presets.remove("KEYS"), None);
        assert_eq!(presets.get("Keys"), None);
        assert_eq!(presets.presets().len(), 1);
    }

    #[test]
    fn history_tracks_trades_and_totals() {
        let mut history = TradeHistory::default();
        assert_eq!(history.net_balance(), 0);
        history.record(TradeRecord::bought("Warp", 1, 5_000, 10));
        history.record(TradeRecord::bought("String", 10, 7, 20));
        assert_eq!(history.net_balance(), -5_070);
        history.record(TradeRecord::sold("Warp", 2, 5_250, TaxRate::Standard, 30));

        assert_eq!(history.total_spent(), 5_070);
        assert_eq!(history.total_earned(), 10_000);
        assert_eq!(history.net_balance(), 4_930);
        let times: Vec<u64> = history.recent().map(|trade| trade.at_secs).collect();
        assert_eq!(times, [30, 20, 10]);
        let buys: Vec<&str> = history
            .recent_on(TradeSide::Buy)
            .map(|trade| trade.item_name.as_str())
            .collect();
        assert_eq!(buys, ["String", "Warp"]);
        assert_eq!(history.recent_on(TradeSide::Sell).count(), 1);

        history.clear();
        assert_eq!(history, TradeHistory::default());
    }

    #[test]
    fn totals_outlive_the_oldest_trades() {
        let mut history = TradeHistory::default();
        let count = TradeHistory::CAPACITY as u64 + 5;
        for at in 0..count {
            history.record(TradeRecord::bought("String", 1, 2, at));
        }
        assert_eq!(history.recent().count(), TradeHistory::CAPACITY);
        assert_eq!(history.recent().last().unwrap().at_secs, 5);
        assert_eq!(history.total_spent(), count * 2);
    }
}
