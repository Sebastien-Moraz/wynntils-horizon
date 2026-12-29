//! A ledger of Trade Market sales and purchases read from chat, kept in `tm_sales.toml`.
//!
//! The message shapes read here have not been checked against a live capture, and the Java
//! reference mod has no pattern for them.

use std::io;
use std::path::{Path, PathBuf};

use super::config_store;
use crate::core::emeralds::EmeraldAmount;
use crate::core::text_strip::clean;

const FILE_NAME: &str = "tm_sales.toml";
const MARKET_TAG: &str = "[Trade Market] ";
/// How many trades the summary lists.
const RECENT: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeEventKind {
    Sold,
    Bought,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeRecord {
    pub kind: TradeEventKind,
    pub item_name: String,
    pub quantity: u32,
    /// The price of the whole trade, not of one item.
    pub total_emeralds: u64,
    /// Seconds since the Unix epoch.
    pub timestamp_secs: u64,
}

/// Reads a line such as `[Trade Market] You sold 3x Dernic Ingot for 2le 3eb.`
///
/// The line must start with the message itself, so that a player quoting it in chat is not
/// recorded. `You have sold` needs the tag: NPCs that buy items use it too.
pub fn parse_trade_chat(plain: &str, now_secs: u64) -> Option<TradeRecord> {
    let line = clean(plain);
    let (tagged, message) = match line.strip_prefix(MARKET_TAG) {
        Some(message) => (true, message),
        None => (false, line.as_str()),
    };
    let message = message.strip_prefix("You ")?;
    let message = match message.strip_prefix("have ") {
        Some(rest) if tagged => rest,
        Some(_) => return None,
        None => message,
    };
    let (kind, deal) = if let Some(deal) = message.strip_prefix("sold ") {
        (TradeEventKind::Sold, deal)
    } else {
        (TradeEventKind::Bought, message.strip_prefix("bought ")?)
    };

    // An item's name may hold "for", a price can't.
    let (item, price) = deal.rsplit_once(" for ")?;
    let (quantity, item_name) = split_quantity(item)?;
    Some(TradeRecord {
        kind,
        item_name: item_name.to_owned(),
        quantity,
        total_emeralds: parse_price(price)?,
        timestamp_secs: now_secs,
    })
}

/// Splits `3x Dernic Ingot` or `3 x Dernic Ingot`. A name alone is one item.
fn split_quantity(item: &str) -> Option<(u32, &str)> {
    let digits_end = item
        .find(|c: char| !(c.is_ascii_digit() || c == ','))
        .unwrap_or(item.len());
    let (number, rest) = item.split_at(digits_end);
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let counted = rest.strip_prefix("x ").filter(|_| !number.is_empty());
    let (quantity, name) = match counted {
        Some(name) => (number.replace(',', "").parse().ok()?, name),
        None => (1, item),
    };
    (quantity > 0 && !name.is_empty()).then_some((quantity, name))
}

/// Reads `1,234²`, `1stx 2le 3eb 4e` or the symbols `¼²` (LE), `²½` (EB) and `²`, with or
/// without a conversion in parentheses after it.
fn parse_price(price: &str) -> Option<u64> {
    let price = price.trim_end_matches(['.', '!']);
    let price = price.split_once(" (").map_or(price, |(amount, _)| amount);
    let price = price
        .strip_prefix("a total of ")
        .unwrap_or(price)
        .replace("¼²", "le")
        .replace("²½", "eb")
        .replace('²', "e")
        .replace(" emeralds", "e");
    price.parse::<EmeraldAmount>().ok().map(|amount| amount.0)
}

/// The latest trades, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TradeLedger {
    pub records: Vec<TradeRecord>,
}

impl TradeLedger {
    /// Past this many trades, the oldest are dropped and leave the totals.
    pub const CAPACITY: usize = 500;

    pub fn record(&mut self, rec: TradeRecord) {
        self.records.push(rec);
        let excess = self.records.len().saturating_sub(Self::CAPACITY);
        self.records.drain(..excess);
    }

    pub fn total_sold_emeralds(&self) -> u64 {
        self.total(TradeEventKind::Sold)
    }

    pub fn total_bought_emeralds(&self) -> u64 {
        self.total(TradeEventKind::Bought)
    }

    /// Sales minus purchases, held within the range of `i64`.
    pub fn net_profit_emeralds(&self) -> i64 {
        let net = i128::from(self.total_sold_emeralds()) - i128::from(self.total_bought_emeralds());
        net.clamp(i64::MIN.into(), i64::MAX.into()) as i64
    }

    fn total(&self, kind: TradeEventKind) -> u64 {
        self.records
            .iter()
            .filter(|rec| rec.kind == kind)
            .fold(0, |total, rec| total.saturating_add(rec.total_emeralds))
    }

    /// The lines of `/wynn tm sales`: the totals, then the latest trades, newest first.
    pub fn format_summary(&self) -> Vec<String> {
        if self.records.is_empty() {
            return vec!["No Trade Market sales or purchases recorded yet.".to_owned()];
        }
        let sales = self
            .records
            .iter()
            .filter(|rec| rec.kind == TradeEventKind::Sold)
            .count();
        let net = self.net_profit_emeralds();
        let sign = match net {
            0 => "",
            1.. => "+",
            _ => "-",
        };
        let mut lines = vec![
            format!(
                "Trade Market: {sales} sold, {} bought",
                self.records.len() - sales
            ),
            format!("Sales: {}", EmeraldAmount(self.total_sold_emeralds())),
            format!("Purchases: {}", EmeraldAmount(self.total_bought_emeralds())),
            format!("Net: {sign}{}", EmeraldAmount(net.unsigned_abs())),
        ];
        lines.extend(self.records.iter().rev().take(RECENT).map(|rec| {
            let verb = match rec.kind {
                TradeEventKind::Sold => "Sold",
                TradeEventKind::Bought => "Bought",
            };
            format!(
                "{verb} {}x {} for {}",
                rec.quantity,
                rec.item_name,
                EmeraldAmount(rec.total_emeralds)
            )
        }));
        lines
    }

    /// The ledger's file, in the mod's configuration directory.
    pub fn path() -> PathBuf {
        config_store::data_dir().join(FILE_NAME)
    }

    /// A missing file is an empty ledger. Any other failure is an error, so that the caller
    /// doesn't save an empty ledger over a history it couldn't read.
    pub fn load_from(path: &Path) -> io::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(toml) => Ok(Self::from_toml(&toml)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Replaces the file in one step, so that a crash can't leave half of it.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temporary = path.with_extension("toml.tmp");
        std::fs::write(&temporary, self.to_toml())?;
        std::fs::rename(&temporary, path)
    }

    fn to_toml(&self) -> String {
        self.records
            .iter()
            .map(|rec| {
                let kind = match rec.kind {
                    TradeEventKind::Sold => "sold",
                    TradeEventKind::Bought => "bought",
                };
                format!(
                    "[[trade]]\nkind = \"{kind}\"\nitem = \"{}\"\nquantity = {}\n\
                     emeralds = {}\ntime = {}\n\n",
                    escape(&rec.item_name),
                    rec.quantity,
                    rec.total_emeralds,
                    rec.timestamp_secs
                )
            })
            .collect()
    }

    /// Reads what `to_toml` writes. Incomplete entries are dropped.
    fn from_toml(toml: &str) -> Self {
        let mut ledger = Self::default();
        // A header is a whole line: an item's name may hold the same text.
        let lines: Vec<&str> = toml.lines().map(str::trim).collect();
        for block in lines.split(|line| *line == "[[trade]]").skip(1) {
            if let Some(rec) = read_record(block) {
                ledger.record(rec);
            }
        }
        ledger
    }
}

/// The ledger in use, and whether it may be saved.
#[derive(Debug, Default)]
pub struct TradeSales {
    ledger: TradeLedger,
    /// The file the ledger is kept in; `None` if it couldn't be read, so that it is never replaced.
    path: Option<PathBuf>,
    /// Why trades aren't being saved.
    error: Option<String>,
}

impl TradeSales {
    /// The ledger of the mod's configuration directory.
    pub fn load() -> Self {
        Self::open(TradeLedger::path())
    }

    fn open(path: PathBuf) -> Self {
        match TradeLedger::load_from(&path) {
            Ok(ledger) => Self {
                ledger,
                path: Some(path),
                error: None,
            },
            Err(error) => Self {
                error: Some(error.to_string()),
                ..Self::default()
            },
        }
    }

    /// Records and saves the trade a line of the server announces. Whether there was one.
    pub fn on_chat(&mut self, plain: &str, now_secs: u64) -> bool {
        let Some(trade) = parse_trade_chat(plain, now_secs) else {
            return false;
        };
        self.ledger.record(trade);
        if let Some(path) = &self.path {
            let saved = self.ledger.save_to(path);
            self.error = saved.err().map(|error| error.to_string());
        }
        true
    }

    /// The lines of `/wynn tm sales`.
    pub fn format_summary(&self) -> Vec<String> {
        let mut lines = self.ledger.format_summary();
        if let Some(error) = &self.error {
            lines.push(format!("Trades are not being saved: {error}"));
        }
        lines
    }
}

fn read_record(block: &[&str]) -> Option<TradeRecord> {
    let value = |key: &str| {
        block.iter().find_map(|line| {
            let (found, value) = line.split_once('=')?;
            (found.trim() == key).then(|| value.trim())
        })
    };
    let string = |key| value(key)?.strip_prefix('"')?.strip_suffix('"');
    let kind = match string("kind")? {
        "sold" => TradeEventKind::Sold,
        "bought" => TradeEventKind::Bought,
        _ => return None,
    };
    Some(TradeRecord {
        kind,
        item_name: unescape(string("item")?)?,
        quantity: value("quantity")?.parse().ok()?,
        total_emeralds: value("emeralds")?.parse().ok()?,
        timestamp_secs: value("time")?.parse().ok()?,
    })
}

/// The inside of a TOML basic string.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

fn unescape(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'u' => {
                let code: String = chars.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?);
            }
            escaped @ ('"' | '\\') => out.push(escaped),
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use TradeEventKind::{Bought, Sold};

    fn trade(kind: TradeEventKind, item: &str, emeralds: u64) -> TradeRecord {
        TradeRecord {
            kind,
            item_name: item.to_owned(),
            quantity: 1,
            total_emeralds: emeralds,
            timestamp_secs: 100,
        }
    }

    #[test]
    fn sales_and_purchases_are_read_from_chat() {
        let sold = parse_trade_chat("[Trade Market] You sold 3x Dernic Ingot for 2le 3eb.", 42);
        assert_eq!(
            sold,
            Some(TradeRecord {
                kind: Sold,
                item_name: "Dernic Ingot".to_owned(),
                quantity: 3,
                total_emeralds: 2 * 4096 + 3 * 64,
                timestamp_secs: 42,
            })
        );

        let bought = parse_trade_chat("You bought Cure for the Ill for 1,234²", 7).unwrap();
        assert_eq!(bought.kind, Bought);
        assert_eq!(bought.item_name, "Cure for the Ill");
        assert_eq!((bought.quantity, bought.total_emeralds), (1, 1234));

        // Colour codes, the channel's glyphs, and a count written apart.
        let styled = "§5\u{E00A}\u{E002} §d[Trade Market] §7You have sold 1,000 x §fOak Log§7 \
                      for a total of §a5eb§7!";
        let styled = parse_trade_chat(styled, 0).unwrap();
        assert_eq!(styled.item_name, "Oak Log");
        assert_eq!((styled.quantity, styled.total_emeralds), (1000, 320));
    }

    #[test]
    fn other_chat_is_not_a_trade() {
        for line in [
            "Steve: You sold Bread for 5le",
            "Steve: [Trade Market] You sold Bread for 5le",
            // The ingredient pouch.
            "You have sold 12 ingredients for a total of 3eb.",
            "[Trade Market] Type the amount you wish to sell or type 'cancel' to cancel:",
            "[Trade Market] You sold Bread for nothing",
            "[Trade Market] You sold 0x Bread for 5e",
            "[Trade Market] You sold  for 5e",
            "",
        ] {
            assert_eq!(parse_trade_chat(line, 0), None, "{line:?}");
        }
    }

    #[test]
    fn prices_are_read_in_every_form() {
        for (price, emeralds) in [
            ("1234²", 1234),
            ("1stx 2le 3eb 4e", 262_144 + 2 * 4096 + 3 * 64 + 4),
            ("12,345", 12_345),
            ("12,345 emeralds.", 12_345),
            ("2¼² 12²½ 38²", 2 * 4096 + 12 * 64 + 38),
            ("806² (12²½ 38²)", 806),
        ] {
            assert_eq!(parse_price(price), Some(emeralds), "{price}");
        }
        assert_eq!(parse_price("12,34"), None);
        assert_eq!(parse_price("5le each"), None);
    }

    #[test]
    fn totals_and_net_profit_follow_the_records() {
        let mut ledger = TradeLedger::default();
        ledger.record(trade(Sold, "A", 100));
        ledger.record(trade(Bought, "B", 250));
        ledger.record(trade(Sold, "C", 50));
        assert_eq!(ledger.total_sold_emeralds(), 150);
        assert_eq!(ledger.total_bought_emeralds(), 250);
        assert_eq!(ledger.net_profit_emeralds(), -100);

        ledger.record(trade(Sold, "D", u64::MAX));
        assert_eq!(ledger.total_sold_emeralds(), u64::MAX);
        assert_eq!(ledger.net_profit_emeralds(), i64::MAX);
    }

    #[test]
    fn the_oldest_trades_are_evicted_past_capacity() {
        let mut ledger = TradeLedger::default();
        for emeralds in 0..TradeLedger::CAPACITY as u64 + 3 {
            ledger.record(trade(Sold, "A", emeralds));
        }
        assert_eq!(ledger.records.len(), TradeLedger::CAPACITY);
        assert_eq!(ledger.records[0].total_emeralds, 3);
    }

    #[test]
    fn the_ledger_survives_a_round_trip_through_its_file() {
        let dir = std::env::temp_dir().join(format!("wynntils_tm_sales_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        assert_eq!(
            TradeLedger::load_from(&path).unwrap(),
            TradeLedger::default()
        );

        let mut ledger = TradeLedger::default();
        ledger.record(trade(Sold, "A \"quoted\" \\ [[trade]]\nname = ¼²", 5));
        ledger.record(trade(Bought, "B", u64::MAX));
        ledger.save_to(&path).unwrap();
        assert_eq!(TradeLedger::load_from(&path).unwrap(), ledger);

        std::fs::write(&path, b"\xFF").unwrap();
        assert!(TradeLedger::load_from(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn incomplete_entries_are_dropped() {
        let mut ledger = TradeLedger::default();
        ledger.record(trade(Sold, "A", 5));
        let toml = format!("junk\n[[trade]]\nkind = \"sold\"\n{}", ledger.to_toml());
        assert_eq!(TradeLedger::from_toml(&toml), ledger);
    }

    #[test]
    fn the_summary_shows_totals_then_latest_trades() {
        let mut ledger = TradeLedger::default();
        assert_eq!(
            ledger.format_summary(),
            ["No Trade Market sales or purchases recorded yet."]
        );

        ledger.record(trade(Sold, "Bread", 64));
        ledger.record(trade(Bought, "Oak Log", 4096));
        assert_eq!(
            ledger.format_summary(),
            [
                "Trade Market: 1 sold, 1 bought",
                "Sales: 1eb",
                "Purchases: 1le",
                "Net: -63eb",
                "Bought 1x Oak Log for 1le",
                "Sold 1x Bread for 1eb",
            ]
        );

        for _ in 0..10 {
            ledger.record(trade(Sold, "Bread", 4096));
        }
        let summary = ledger.format_summary();
        assert_eq!(summary.len(), 4 + RECENT);
        assert!(summary[3].starts_with("Net: +"), "{}", summary[3]);
    }

    #[test]
    fn announced_trades_are_saved_but_never_over_an_unreadable_file() {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_trade_sales_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        const SALE: &str = "[Trade Market] You sold 3x Dernic Ingot for 2le 3eb.";

        let mut sales = TradeSales::open(path.clone());
        assert!(!sales.on_chat("Bob: You sold 1x Idol for 1le", 5));
        assert!(!path.exists());
        assert!(sales.on_chat(SALE, 5));
        assert_eq!(TradeSales::open(path.clone()).ledger, sales.ledger);

        std::fs::write(&path, b"\xFF").unwrap();
        let mut sales = TradeSales::open(path.clone());
        assert!(sales.on_chat(SALE, 5));
        assert_eq!(sales.ledger.records.len(), 1);
        assert_eq!(std::fs::read(&path).unwrap(), b"\xFF");
        let last = sales.format_summary().pop().unwrap();
        assert!(last.starts_with("Trades are not being saved"), "{last}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
