//! Combat statistics: rolling DPS and HPS, spell cycles and the powder special.
//!
//! Nothing here reads a clock. Callers pass `now_ms`, milliseconds from any monotonic origin, and
//! use the same origin for every call. A time earlier than one already recorded counts as the
//! latest one.

use std::collections::VecDeque;

use crate::core::spell_cast::SpellSlot;

/// Default length of the DPS and HPS window.
pub const DEFAULT_WINDOW_MS: u64 = 5_000;

/// Default quiet time after which a fight is over.
pub const DEFAULT_COMBAT_TIMEOUT_MS: u64 = 5_000;

/// Shortest span a rate is averaged over, so that a first hit isn't divided by almost nothing.
const MIN_RATE_SPAN_MS: u64 = 1_000;

/// How far back casts are remembered for the per-minute rates.
const MINUTE_MS: u64 = 60_000;

/// Upper bound on remembered casts, well above what a minute of play can hold.
const MAX_CASTS: usize = 512;

/// Amounts over a sliding window, averaged since the current streak began.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RollingSum {
    /// `(time, amount)`, oldest first.
    samples: VecDeque<(u64, u64)>,
    streak_start_ms: u64,
}

impl RollingSum {
    fn push(&mut self, amount: u64, now_ms: u64, window_ms: u64, timeout_ms: u64) {
        let last = self.samples.back().map(|&(time, _)| time);
        let now_ms = last.map_or(now_ms, |last| now_ms.max(last));
        if last.is_none_or(|last| now_ms - last >= timeout_ms) {
            self.samples.clear();
            self.streak_start_ms = now_ms;
        }
        match self.samples.back_mut() {
            Some((time, sum)) if *time == now_ms => *sum = sum.saturating_add(amount),
            _ => self.samples.push_back((now_ms, amount)),
        }
        while self
            .samples
            .front()
            .is_some_and(|&(time, _)| now_ms - time >= window_ms)
        {
            self.samples.pop_front();
        }
    }

    fn per_second(&self, now_ms: u64, window_ms: u64) -> f64 {
        let Some(&(last, _)) = self.samples.back() else {
            return 0.0;
        };
        let now_ms = now_ms.max(last);
        let sum = self
            .samples
            .iter()
            .filter(|&&(time, _)| now_ms - time < window_ms)
            .fold(0u64, |sum, &(_, amount)| sum.saturating_add(amount));
        let span_ms = (now_ms - self.streak_start_ms)
            .min(window_ms)
            .max(MIN_RATE_SPAN_MS);
        sum as f64 * 1_000.0 / span_ms as f64
    }
}

/// Damage, healing and kills.
///
/// Dealing damage and killing keep the player in combat; healing doesn't, as health also comes
/// back between fights. Totals, the peak and the kill count last until [`CombatTracker::reset`].
#[derive(Clone, Debug, PartialEq)]
pub struct CombatTracker {
    window_ms: u64,
    timeout_ms: u64,
    damage: RollingSum,
    healing: RollingSum,
    last_combat_ms: Option<u64>,
    total_damage: u64,
    total_healing: u64,
    peak_dps: f64,
    kills: u32,
}

impl Default for CombatTracker {
    fn default() -> Self {
        Self::new(DEFAULT_WINDOW_MS, DEFAULT_COMBAT_TIMEOUT_MS)
    }
}

impl CombatTracker {
    /// A window shorter than a second is raised to a second.
    pub fn new(window_ms: u64, timeout_ms: u64) -> Self {
        Self {
            window_ms: window_ms.max(MIN_RATE_SPAN_MS),
            timeout_ms,
            damage: RollingSum::default(),
            healing: RollingSum::default(),
            last_combat_ms: None,
            total_damage: 0,
            total_healing: 0,
            peak_dps: 0.0,
            kills: 0,
        }
    }

    pub fn record_damage(&mut self, amount: u64, now_ms: u64) {
        if amount == 0 {
            return;
        }
        self.damage
            .push(amount, now_ms, self.window_ms, self.timeout_ms);
        self.total_damage = self.total_damage.saturating_add(amount);
        self.peak_dps = self.peak_dps.max(self.dps(now_ms));
        self.mark_combat(now_ms);
    }

    pub fn record_healing(&mut self, amount: u64, now_ms: u64) {
        if amount == 0 {
            return;
        }
        self.healing
            .push(amount, now_ms, self.window_ms, self.timeout_ms);
        self.total_healing = self.total_healing.saturating_add(amount);
    }

    pub fn record_kill(&mut self, now_ms: u64) {
        self.kills = self.kills.saturating_add(1);
        self.mark_combat(now_ms);
    }

    fn mark_combat(&mut self, now_ms: u64) {
        self.last_combat_ms = self.last_combat_ms.max(Some(now_ms));
    }

    pub fn in_combat(&self, now_ms: u64) -> bool {
        self.last_combat_ms
            .is_some_and(|last| now_ms.saturating_sub(last) < self.timeout_ms)
    }

    pub fn dps(&self, now_ms: u64) -> f64 {
        self.damage.per_second(now_ms, self.window_ms)
    }

    pub fn hps(&self, now_ms: u64) -> f64 {
        self.healing.per_second(now_ms, self.window_ms)
    }

    pub fn peak_dps(&self) -> f64 {
        self.peak_dps
    }

    pub fn total_damage(&self) -> u64 {
        self.total_damage
    }

    pub fn total_healing(&self) -> u64 {
        self.total_healing
    }

    pub fn kills(&self) -> u32 {
        self.kills
    }

    /// Forgets everything but the window and timeout.
    pub fn reset(&mut self) {
        *self = Self::new(self.window_ms, self.timeout_ms);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastRecord {
    pub spell: SpellSlot,
    pub time_ms: u64,
}

/// The spells cast over the last minute.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpellComboTracker {
    casts: VecDeque<CastRecord>,
}

impl SpellComboTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, spell: SpellSlot, now_ms: u64) {
        let time_ms = self
            .casts
            .back()
            .map_or(now_ms, |last| now_ms.max(last.time_ms));
        self.casts.push_back(CastRecord { spell, time_ms });
        while self.casts.len() > MAX_CASTS
            || self
                .casts
                .front()
                .is_some_and(|cast| time_ms - cast.time_ms >= MINUTE_MS)
        {
            self.casts.pop_front();
        }
    }

    /// The remembered casts, newest first. Some may be over a minute old if nothing was cast
    /// since.
    pub fn recent(&self) -> impl Iterator<Item = CastRecord> + '_ {
        self.casts.iter().rev().copied()
    }

    fn last_minute(&self, now_ms: u64) -> impl Iterator<Item = SpellSlot> + '_ {
        self.casts
            .iter()
            .filter(move |cast| now_ms.saturating_sub(cast.time_ms) < MINUTE_MS)
            .map(|cast| cast.spell)
    }

    pub fn casts_per_minute(&self, now_ms: u64) -> usize {
        self.last_minute(now_ms).count()
    }

    /// How many times `cycle` was cast in full, in order and without another spell in between,
    /// over the last minute. A cast counts towards one cycle only.
    pub fn cycles_per_minute(&self, cycle: &[SpellSlot], now_ms: u64) -> usize {
        if cycle.is_empty() {
            return 0;
        }
        let spells: Vec<SpellSlot> = self.last_minute(now_ms).collect();
        let mut rest = spells.as_slice();
        let mut count = 0;
        while rest.len() >= cycle.len() {
            if rest.starts_with(cycle) {
                count += 1;
                rest = &rest[cycle.len()..];
            } else {
                rest = &rest[1..];
            }
        }
        count
    }

    pub fn clear(&mut self) {
        self.casts.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Earth,
    Thunder,
    Water,
    Fire,
    Air,
}

/// The powder special: the charge being built, and the one in effect.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PowderSpecialTracker {
    element: Option<Element>,
    charge: u8,
    /// The element in effect and when it ends.
    active: Option<(Element, u64)>,
}

impl PowderSpecialTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// The element being charged.
    pub fn element(&self) -> Option<Element> {
        self.element
    }

    /// From 0 to 100.
    pub fn charge(&self) -> u8 {
        self.charge
    }

    /// Takes the charge the server shows; more than 100 counts as 100.
    pub fn set_charge(&mut self, element: Element, percent: u8) {
        self.element = Some(element);
        self.charge = percent.min(100);
    }

    /// Starts the special of `element`, which uses up the charge.
    pub fn activate(&mut self, element: Element, duration_ms: u64, now_ms: u64) {
        self.element = None;
        self.charge = 0;
        self.active = Some((element, now_ms.saturating_add(duration_ms)));
    }

    /// The element in effect and the milliseconds it has left.
    pub fn active(&self, now_ms: u64) -> Option<(Element, u64)> {
        self.active
            .and_then(|(element, end)| (end > now_ms).then(|| (element, end - now_ms)))
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dps_averages_over_the_streak_then_the_window() {
        let mut combat = CombatTracker::default();
        assert_eq!(combat.dps(0), 0.0);
        combat.record_damage(1_000, 10_000);
        assert_eq!(combat.dps(10_000), 1_000.0);
        combat.record_damage(3_000, 12_000);
        assert_eq!(combat.dps(12_000), 2_000.0);
        // The first hit has left the window.
        assert_eq!(combat.dps(15_000), 600.0);
        assert_eq!(combat.dps(17_000), 0.0);
        assert_eq!(combat.peak_dps(), 2_000.0);
        assert_eq!(combat.total_damage(), 4_000);
    }

    #[test]
    fn a_longer_window_keeps_older_hits() {
        let mut combat = CombatTracker::new(10_000, 15_000);
        combat.record_damage(5_000, 0);
        combat.record_damage(5_000, 8_000);
        assert_eq!(combat.dps(8_000), 1_250.0);
        assert_eq!(combat.dps(10_000), 500.0);
    }

    #[test]
    fn a_hit_after_the_timeout_starts_a_new_fight() {
        let mut combat = CombatTracker::default();
        combat.record_damage(9_000, 0);
        assert!(combat.in_combat(4_999));
        assert!(!combat.in_combat(5_000));
        combat.record_damage(500, 60_000);
        assert_eq!(combat.dps(60_000), 500.0);
        assert_eq!(combat.peak_dps(), 9_000.0);
        assert_eq!(combat.total_damage(), 9_500);
    }

    #[test]
    fn healing_counts_without_starting_combat() {
        let mut combat = CombatTracker::default();
        combat.record_healing(400, 1_000);
        combat.record_healing(600, 3_000);
        assert_eq!(combat.hps(3_000), 500.0);
        assert_eq!(combat.total_healing(), 1_000);
        assert!(!combat.in_combat(3_000));
    }

    #[test]
    fn kills_keep_combat_going_and_reset_clears() {
        let mut combat = CombatTracker::new(10_000, 2_000);
        combat.record_damage(100, 0);
        combat.record_kill(1_500);
        assert!(combat.in_combat(3_000));
        assert_eq!(combat.kills(), 1);
        combat.reset();
        assert_eq!(combat, CombatTracker::new(10_000, 2_000));
    }

    #[test]
    fn an_earlier_time_counts_as_the_latest() {
        let mut combat = CombatTracker::default();
        combat.record_damage(100, 5_000);
        combat.record_damage(100, 4_000);
        assert_eq!(combat.dps(4_000), 200.0);
    }

    #[test]
    fn casts_are_counted_over_a_minute() {
        let mut combo = SpellComboTracker::new();
        combo.record(SpellSlot::First, 0);
        combo.record(SpellSlot::Third, 30_000);
        assert_eq!(combo.casts_per_minute(30_000), 2);
        assert_eq!(combo.casts_per_minute(60_000), 1);
        assert_eq!(combo.recent().next().unwrap().spell, SpellSlot::Third);
        combo.record(SpellSlot::First, 90_000);
        assert_eq!(combo.recent().count(), 1);
    }

    #[test]
    fn cycles_are_whole_and_do_not_overlap() {
        use SpellSlot::{First, Second, Third};

        let mut combo = SpellComboTracker::new();
        for (i, spell) in [Third, First, Third, First, Second, Third, Third, Third]
            .into_iter()
            .enumerate()
        {
            combo.record(spell, i as u64 * 1_000);
        }
        assert_eq!(combo.cycles_per_minute(&[Third, First], 8_000), 2);
        assert_eq!(combo.cycles_per_minute(&[Third, Third], 8_000), 1);
        assert_eq!(combo.cycles_per_minute(&[], 8_000), 0);
    }

    #[test]
    fn powder_special_charges_then_counts_down() {
        let mut special = PowderSpecialTracker::new();
        special.set_charge(Element::Fire, 250);
        assert_eq!(special.element(), Some(Element::Fire));
        assert_eq!(special.charge(), 100);
        special.activate(Element::Fire, 8_000, 1_000);
        assert_eq!(special.charge(), 0);
        special.set_charge(Element::Air, 10);
        assert_eq!(special.active(4_000), Some((Element::Fire, 5_000)));
        assert_eq!(special.active(9_000), None);
        special.clear();
        assert_eq!(special, PowderSpecialTracker::new());
    }
}
