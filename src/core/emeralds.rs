//! Emerald currency, Emerald Pouch capacity, and per-hour rates over a play session.

use std::collections::VecDeque;
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use super::items::parse_tier;
use super::text_strip::clean;

/// Emeralds in an Emerald Block.
pub const EMERALDS_PER_EB: u64 = 64;
/// Emeralds in a Liquid Emerald.
pub const EMERALDS_PER_LE: u64 = 64 * EMERALDS_PER_EB;
/// Emeralds in a stack of Liquid Emeralds.
pub const EMERALDS_PER_STX: u64 = 64 * EMERALDS_PER_LE;

/// The units as written, largest first.
const UNITS: [(&str, u64); 4] = [
    ("stx", EMERALDS_PER_STX),
    ("le", EMERALDS_PER_LE),
    ("eb", EMERALDS_PER_EB),
    ("e", 1),
];

/// An amount of money, counted in single emeralds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmeraldAmount(pub u64);

/// An amount split into its units, each but `stx` below 64 when it comes from
/// [`EmeraldAmount::parts`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmeraldParts {
    pub stx: u64,
    pub le: u64,
    pub eb: u64,
    pub e: u64,
}

impl EmeraldAmount {
    /// Adds up the units. A total too large to hold stays at `u64::MAX`.
    pub fn from_parts(parts: EmeraldParts) -> Self {
        let counts = [parts.stx, parts.le, parts.eb, parts.e];
        Self(
            counts
                .into_iter()
                .zip(UNITS)
                .fold(0, |total, (count, (_, value))| {
                    total.saturating_add(count.saturating_mul(value))
                }),
        )
    }

    pub fn parts(self) -> EmeraldParts {
        EmeraldParts {
            stx: self.0 / EMERALDS_PER_STX,
            le: self.0 % EMERALDS_PER_STX / EMERALDS_PER_LE,
            eb: self.0 % EMERALDS_PER_LE / EMERALDS_PER_EB,
            e: self.0 % EMERALDS_PER_EB,
        }
    }

    /// A short form for overlays: `1.5stx`, rounded down, from a stack up, else every unit held,
    /// such as `12le 3eb 9e`.
    pub fn compact(self) -> String {
        if self.0 >= EMERALDS_PER_STX {
            let stx = self.0 / EMERALDS_PER_STX;
            // Widened so that the multiplication can't overflow.
            let hundredths = u128::from(self.0 % EMERALDS_PER_STX) * 100;
            let hundredths = hundredths / u128::from(EMERALDS_PER_STX);
            return match hundredths {
                0 => format!("{stx}stx"),
                h if h % 10 == 0 => format!("{stx}.{}stx", h / 10),
                h => format!("{stx}.{h:02}stx"),
            };
        }
        self.full()
    }

    /// Every unit held, exactly: `1stx 2le 3eb 4e`. [`FromStr`] reads it back.
    pub fn full(self) -> String {
        let parts = self.parts();
        let held: Vec<String> = [parts.stx, parts.le, parts.eb, parts.e]
            .into_iter()
            .zip(UNITS)
            .filter(|&(count, _)| count > 0)
            .map(|(count, (unit, _))| format!("{count}{unit}"))
            .collect();
        if held.is_empty() {
            "0e".to_owned()
        } else {
            held.join(" ")
        }
    }
}

impl fmt::Display for EmeraldAmount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.full())
    }
}

/// The text is not an emerald amount, or is too large to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseEmeraldError;

impl fmt::Display for ParseEmeraldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an emerald amount")
    }
}

impl std::error::Error for ParseEmeraldError {}

/// Reads `1.5stx`, `12le 3eb`, `12 LE3EB` or a bare count of emeralds such as `1,234`. Units are
/// `stx`, `le`, `eb` and `e`, and a fraction of an emerald is dropped.
impl FromStr for EmeraldAmount {
    type Err = ParseEmeraldError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim().to_ascii_lowercase();
        let mut rest = text.as_str();
        let mut total: Option<u64> = None;
        while !rest.is_empty() {
            let number_end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
                .unwrap_or(rest.len());
            let (number, after) = rest.split_at(number_end);
            let after = after.trim_start();
            let unit_end = after
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(after.len());
            let (unit, after) = after.split_at(unit_end);

            let value = if unit.is_empty() {
                // Only a number standing alone may leave its unit out.
                if total.is_some() || !after.is_empty() || number.contains('.') {
                    return Err(ParseEmeraldError);
                }
                1
            } else {
                UNITS
                    .iter()
                    .find(|(name, _)| *name == unit)
                    .ok_or(ParseEmeraldError)?
                    .1
            };
            let amount = scaled(number, value).ok_or(ParseEmeraldError)?;
            total = Some(
                total
                    .unwrap_or(0)
                    .checked_add(amount)
                    .ok_or(ParseEmeraldError)?,
            );
            rest = after.trim_start();
        }
        total.map(Self).ok_or(ParseEmeraldError)
    }
}

/// `number * value`, rounded down. Commas must group thousands, so that a decimal comma is
/// refused rather than read as a number ten times too large.
fn scaled(number: &str, value: u64) -> Option<u64> {
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (number, None),
    };

    let mut digits = String::with_capacity(whole.len());
    for (index, group) in whole.split(',').enumerate() {
        let grouped = whole.contains(',');
        let valid_length = match index {
            0 => !grouped || (1..=3).contains(&group.len()),
            _ => group.len() == 3,
        };
        if !valid_length {
            return None;
        }
        digits.push_str(group);
    }
    let whole = match digits.as_str() {
        // `.5le` has no whole part.
        "" if fraction.is_some() => 0,
        digits => digits.parse::<u64>().ok()?,
    };

    let mut total = whole.checked_mul(value)?;
    if let Some(fraction) = fraction {
        if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // Long division from the last digit: exact, whatever the number of digits.
        let part = fraction.bytes().rev().fold(0, |carry, digit| {
            (u64::from(digit - b'0') * value + carry) / 10
        });
        total = total.checked_add(part)?;
    }
    Some(total)
}

/// What each Emerald Pouch holds at most, from tier I to tier X.
pub const POUCH_CAPACITIES: [EmeraldAmount; 10] = [
    EmeraldAmount(9 * EMERALDS_PER_EB),
    EmeraldAmount(27 * EMERALDS_PER_EB),
    EmeraldAmount(54 * EMERALDS_PER_EB),
    EmeraldAmount(9 * EMERALDS_PER_LE),
    EmeraldAmount(27 * EMERALDS_PER_LE),
    EmeraldAmount(54 * EMERALDS_PER_LE),
    EmeraldAmount(EMERALDS_PER_STX),
    EmeraldAmount(2 * EMERALDS_PER_STX),
    EmeraldAmount(3 * EMERALDS_PER_STX),
    EmeraldAmount(4 * EMERALDS_PER_STX),
];

/// The capacity of a pouch of `tier`, or `None` outside I to X.
pub fn pouch_capacity(tier: u8) -> Option<EmeraldAmount> {
    let index = usize::from(tier).checked_sub(1)?;
    POUCH_CAPACITIES.get(index).copied()
}

/// How full a pouch of `tier` is, from 0 to 100.
pub fn pouch_fill_percentage(tier: u8, held: EmeraldAmount) -> Option<f64> {
    let capacity = pouch_capacity(tier)?;
    Some((held.0 as f64 / capacity.0 as f64 * 100.0).min(100.0))
}

/// Reads an Emerald Pouch's tier and contents from its name and lore. A pouch without an amount
/// line, such as an empty one or a Trade Market listing, holds nothing.
pub fn parse_emerald_pouch(name: &str, lore: &[String]) -> Option<(u8, EmeraldAmount)> {
    let name = clean(name);
    let tier = name
        .strip_prefix("Emerald Pouch [Tier ")?
        .strip_suffix(']')?;
    let tier = parse_tier(tier)?;
    pouch_capacity(tier)?;
    let held = lore.iter().find_map(|line| pouch_amount(&clean(line)));
    Some((tier, held.unwrap_or_default()))
}

/// Reads a cleaned lore line starting with an amount, such as `12 345² (3le 0eb 57e)`.
fn pouch_amount(line: &str) -> Option<EmeraldAmount> {
    let end = line.find(|c: char| !(c.is_ascii_digit() || c == ',' || c == ' '))?;
    let (number, unit) = line.split_at(end);
    let is_unit = ["²", "e", "Emeralds"].iter().any(|symbol| {
        unit.strip_prefix(symbol)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    });
    if !is_unit {
        return None;
    }
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok().map(EmeraldAmount)
}

/// Tells what was gained between two readings of the emeralds carried.
///
/// The client's inventory is empty while it loads, at character selection and between worlds. A
/// reading of zero is therefore never taken as the baseline, or the whole purse would count as a
/// gain when it shows again. The price: what is earned right after spending everything only
/// counts once it passes the last amount held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmeraldBaseline {
    held: Option<u64>,
}

impl EmeraldBaseline {
    /// Takes the emeralds carried now, pouches included, and returns the gain.
    pub fn observe(&mut self, held: u64) -> u64 {
        if held == 0 {
            return 0;
        }
        let gained = held.saturating_sub(self.held.unwrap_or(held));
        self.held = Some(held);
        gained
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profession {
    Woodcutting,
    Mining,
    Fishing,
    Farming,
    Alchemism,
    Armouring,
    Cooking,
    Jeweling,
    Scribing,
    Tailoring,
    Weaponsmithing,
    Woodworking,
}

/// Something counted per hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RateKind {
    Emeralds,
    CombatXp,
    ProfessionXp(Profession),
}

/// Gains of one kind within one second of active time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Gain {
    second: u64,
    kind: RateKind,
    amount: u64,
}

/// Gains over a play session, and their hourly rate over a rolling window.
///
/// Every `now` is the time since one fixed, monotonic origin of the caller's choosing. The window
/// covers active time only: a pause neither lowers a rate nor ages the gains before it.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionRateTracker {
    window: Duration,
    /// Active time up to the last pause.
    banked: Duration,
    /// When the clock last started, or `None` while paused.
    running_since: Option<Duration>,
    recent: VecDeque<Gain>,
    totals: Vec<(RateKind, u64)>,
}

impl SessionRateTracker {
    pub const DEFAULT_WINDOW: Duration = Duration::from_secs(10 * 60);
    /// The shortest span a rate is computed over, so that a first gain doesn't show as an
    /// enormous hourly rate.
    pub const MIN_SPAN: Duration = Duration::from_secs(60);

    /// Starts a session at `now`. A window shorter than [`Self::MIN_SPAN`] is raised to it.
    pub fn new(window: Duration, now: Duration) -> Self {
        Self {
            window: window.max(Self::MIN_SPAN),
            banked: Duration::ZERO,
            running_since: Some(now),
            recent: VecDeque::new(),
            totals: Vec::new(),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.running_since.is_none()
    }

    /// Stops the clock. Gains recorded until [`Self::resume`] are ignored.
    pub fn pause(&mut self, now: Duration) {
        self.banked = self.active_time(now);
        self.running_since = None;
    }

    pub fn resume(&mut self, now: Duration) {
        self.running_since.get_or_insert(now);
    }

    /// Forgets every gain and restarts the session at `now`, running even if it was paused.
    pub fn reset(&mut self, now: Duration) {
        *self = Self::new(self.window, now);
    }

    /// The length of the session without its pauses.
    pub fn active_time(&self, now: Duration) -> Duration {
        let running = self
            .running_since
            .map_or(Duration::ZERO, |since| now.saturating_sub(since));
        self.banked.saturating_add(running)
    }

    /// Counts `amount` gained at `now`.
    pub fn record(&mut self, kind: RateKind, amount: u64, now: Duration) {
        if self.is_paused() || amount == 0 {
            return;
        }
        match self.totals.iter_mut().find(|(other, _)| *other == kind) {
            Some((_, total)) => *total = total.saturating_add(amount),
            None => self.totals.push((kind, amount)),
        }

        // A clock that steps back doesn't put gains out of order.
        let latest = self.recent.back().map_or(0, |gain| gain.second);
        let second = self.active_time(now).as_secs().max(latest);
        let same = self
            .recent
            .iter_mut()
            .rev()
            .take_while(|gain| gain.second == second)
            .find(|gain| gain.kind == kind);
        match same {
            Some(gain) => gain.amount = gain.amount.saturating_add(amount),
            None => self.recent.push_back(Gain {
                second,
                kind,
                amount,
            }),
        }

        let oldest = second.saturating_sub(self.window.as_secs());
        while self.recent.front().is_some_and(|gain| gain.second < oldest) {
            self.recent.pop_front();
        }
    }

    /// Everything of `kind` gained since the session started.
    pub fn total(&self, kind: RateKind) -> u64 {
        self.totals
            .iter()
            .find(|(other, _)| *other == kind)
            .map_or(0, |&(_, total)| total)
    }

    /// The gain of `kind` per hour over the window, or over the session while it is shorter.
    pub fn per_hour(&self, kind: RateKind, now: Duration) -> f64 {
        let active = self.active_time(now);
        let span = active.clamp(Self::MIN_SPAN, self.window);
        let oldest = active.saturating_sub(self.window).as_secs();
        let gained = self
            .recent
            .iter()
            .filter(|gain| gain.kind == kind && gain.second >= oldest)
            .fold(0u64, |sum, gain| sum.saturating_add(gain.amount));
        gained as f64 * 3600.0 / span.as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMERALDS: RateKind = RateKind::Emeralds;

    fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn parse(text: &str) -> Result<u64, ParseEmeraldError> {
        text.parse::<EmeraldAmount>().map(|amount| amount.0)
    }

    fn tracker() -> SessionRateTracker {
        SessionRateTracker::new(secs(600), secs(1000))
    }

    #[test]
    fn units() {
        assert_eq!(
            (EMERALDS_PER_EB, EMERALDS_PER_LE, EMERALDS_PER_STX),
            (64, 4096, 262_144)
        );
        let parts = EmeraldParts {
            stx: 2,
            le: 63,
            eb: 1,
            e: 5,
        };
        let amount = EmeraldAmount::from_parts(parts);
        assert_eq!(amount.0, 2 * 262_144 + 63 * 4096 + 64 + 5);
        assert_eq!(amount.parts(), parts);
        let huge = EmeraldParts {
            stx: u64::MAX,
            ..EmeraldParts::default()
        };
        assert_eq!(EmeraldAmount::from_parts(huge).0, u64::MAX);
    }

    #[test]
    fn compact_and_full() {
        for (emeralds, compact, full) in [
            (0, "0e", "0e"),
            (63, "63e", "63e"),
            (12 * 4096 + 3 * 64 + 9, "12le 3eb 9e", "12le 3eb 9e"),
            (4096 + 1, "1le 1e", "1le 1e"),
            (262_143, "63le 63eb 63e", "63le 63eb 63e"),
            (262_144, "1stx", "1stx"),
            (393_216, "1.5stx", "1stx 32le"),
            (272_630, "1.04stx", "1stx 2le 35eb 54e"),
            (524_287, "1.99stx", "1stx 63le 63eb 63e"),
        ] {
            let amount = EmeraldAmount(emeralds);
            assert_eq!(amount.compact(), compact);
            assert_eq!(amount.full(), full);
            assert_eq!(amount.to_string(), full);
        }
    }

    #[test]
    fn compact_keeps_the_emerald_remainder() {
        let held = EmeraldAmount(41 * 4096 + 3 * 64 + 21);
        assert_eq!(held.compact(), "41le 3eb 21e");
    }

    #[test]
    fn parsing() {
        assert_eq!(parse("1.5stx"), Ok(393_216));
        assert_eq!(parse("12le 3eb"), Ok(12 * 4096 + 192));
        assert_eq!(parse(" 12 LE3EB 1e "), Ok(12 * 4096 + 193));
        assert_eq!(parse(".5le"), Ok(2048));
        assert_eq!(parse("0.1stx"), Ok(26_214));
        assert_eq!(parse("1234"), Ok(1234));
        assert_eq!(parse("1,234,567e"), Ok(1_234_567));
        for amount in [0, 1, 4097, 393_216, u64::MAX] {
            assert_eq!(parse(&EmeraldAmount(amount).full()), Ok(amount));
        }
    }

    #[test]
    fn parsing_refuses() {
        for text in [
            "",
            "le",
            "1x",
            "1.5",
            "1.stx",
            "1..5le",
            "1,5stx",
            "12,34",
            "1 2",
            "3le 5",
            "-1e",
            "1le,2eb",
            "99999999999999999999e",
            "99999999999999999stx",
        ] {
            assert_eq!(parse(text), Err(ParseEmeraldError), "{text:?}");
        }
    }

    #[test]
    fn pouches() {
        let capacities: Vec<String> = (1..=10)
            .map(|tier| pouch_capacity(tier).unwrap().full())
            .collect();
        assert_eq!(
            capacities,
            [
                "9eb", "27eb", "54eb", "9le", "27le", "54le", "1stx", "2stx", "3stx", "4stx"
            ]
        );
        assert_eq!(pouch_capacity(0), None);
        assert_eq!(pouch_capacity(11), None);
        assert_eq!(pouch_fill_percentage(1, EmeraldAmount(288)), Some(50.0));
        assert_eq!(pouch_fill_percentage(1, EmeraldAmount(9999)), Some(100.0));
        assert_eq!(pouch_fill_percentage(11, EmeraldAmount(1)), None);
    }

    #[test]
    fn rates_are_kept_apart() {
        let mut tracker = tracker();
        let mining = RateKind::ProfessionXp(Profession::Mining);
        tracker.record(EMERALDS, 100, secs(1010));
        tracker.record(EMERALDS, 20, secs(1010));
        tracker.record(RateKind::CombatXp, 500, secs(1020));
        tracker.record(mining, 7, secs(1020));

        let now = secs(1120);
        assert_eq!(tracker.per_hour(EMERALDS, now), 3600.0);
        assert_eq!(tracker.per_hour(RateKind::CombatXp, now), 15_000.0);
        assert_eq!(tracker.per_hour(mining, now), 210.0);
        assert_eq!(
            tracker.per_hour(RateKind::ProfessionXp(Profession::Fishing), now),
            0.0
        );
        assert_eq!(tracker.total(EMERALDS), 120);
    }

    #[test]
    fn short_sessions_use_the_minimum_span() {
        let mut tracker = tracker();
        tracker.record(EMERALDS, 10, secs(1001));
        assert_eq!(tracker.per_hour(EMERALDS, secs(1001)), 600.0);
    }

    #[test]
    fn old_gains_leave_the_window() {
        let mut tracker = tracker();
        tracker.record(EMERALDS, 600, secs(1000));
        assert_eq!(tracker.per_hour(EMERALDS, secs(1600)), 3600.0);
        assert_eq!(tracker.per_hour(EMERALDS, secs(1601)), 0.0);

        tracker.record(EMERALDS, 100, secs(1700));
        assert_eq!(tracker.recent.len(), 1);
        assert_eq!(tracker.per_hour(EMERALDS, secs(1700)), 600.0);
        assert_eq!(tracker.total(EMERALDS), 700);
    }

    #[test]
    fn pauses_freeze_the_clock() {
        let mut tracker = tracker();
        tracker.record(EMERALDS, 100, secs(1060));
        tracker.pause(secs(1120));
        tracker.pause(secs(1500));
        assert!(tracker.is_paused());
        tracker.record(EMERALDS, 999, secs(2000));
        assert_eq!(tracker.per_hour(EMERALDS, secs(9000)), 3000.0);
        assert_eq!(tracker.total(EMERALDS), 100);

        tracker.resume(secs(9000));
        tracker.resume(secs(9500));
        assert_eq!(tracker.active_time(secs(9120)), secs(240));
        assert_eq!(tracker.per_hour(EMERALDS, secs(9120)), 1500.0);
    }

    #[test]
    fn reset_starts_over() {
        let mut tracker = tracker();
        tracker.record(EMERALDS, 100, secs(1060));
        tracker.pause(secs(1100));
        tracker.reset(secs(2000));
        assert!(!tracker.is_paused());
        assert_eq!(tracker.total(EMERALDS), 0);
        assert_eq!(tracker.per_hour(EMERALDS, secs(2060)), 0.0);
        assert_eq!(tracker.active_time(secs(2060)), secs(60));
    }

    #[test]
    fn a_clock_stepping_back_is_harmless() {
        let mut tracker = tracker();
        tracker.record(EMERALDS, 1, secs(1100));
        tracker.record(EMERALDS, 1, secs(900));
        assert_eq!(tracker.total(EMERALDS), 2);
        assert_eq!(tracker.recent.len(), 1);
    }

    #[test]
    fn an_emptied_inventory_is_not_a_gain() {
        // 41le 3eb 21e, part of it in a pouch.
        let pouch = pouch("Emerald Pouch [Tier 6]", &["§6§l163 840²"])
            .unwrap()
            .1;
        let held = pouch + 4096 + 3 * 64 + 21;
        assert_eq!(held, 41 * 4096 + 3 * 64 + 21);

        let mut baseline = EmeraldBaseline::default();
        let mut gained = 0;
        // Loading, then five world changes, each emptying the inventory for a moment.
        for reading in [0, held, 0, held, 0, held, 0, held, 0, held, 0, held] {
            gained += baseline.observe(reading);
        }
        assert_eq!(gained, 0);
        assert_eq!(baseline.observe(held + 70), 70);
        assert_eq!(baseline.observe(held), 0);
        assert_eq!(baseline.observe(held + 5), 5);
    }

    fn pouch(name: &str, lore: &[&str]) -> Option<(u8, u64)> {
        let lore: Vec<String> = lore.iter().map(|&line| line.to_owned()).collect();
        parse_emerald_pouch(name, &lore).map(|(tier, held)| (tier, held.0))
    }

    #[test]
    fn reads_emerald_pouches() {
        let name = "§aEmerald Pouch §2[Tier 8]";
        for (line, held) in [
            ("§6§l12,345²", 12_345),
            ("§6§l12 345² §7(3le 0eb 57e)", 12_345),
            ("§6§l12\u{00A0}345\u{00B2}", 12_345),
            ("12,345e", 12_345),
            ("64 Emeralds", 64),
        ] {
            assert_eq!(pouch(name, &[line]), Some((8, held)), "{line}");
        }
        assert_eq!(pouch(name, &["", "§6§l7²"]), Some((8, 7)));
        assert_eq!(pouch("Emerald Pouch [Tier 10]", &[]), Some((10, 0)));
        assert_eq!(pouch(name, &["§7Holds up to 64² of money"]), Some((8, 0)));
        assert_eq!(pouch(name, &["3 entries"]), Some((8, 0)));
    }

    #[test]
    fn refuses_what_is_not_an_emerald_pouch() {
        for name in [
            "Emerald Pouch",
            "Emerald Pouch [Tier 0]",
            "Emerald Pouch [Tier 11]",
            "Ingredient Pouch",
            "§aEmerald",
        ] {
            assert_eq!(pouch(name, &["12²"]), None, "{name}");
        }
    }
}
