//! Spell click sequences and a tick-paced queue for casting them.
//!
//! Wynncraft spells are cast with three mouse clicks. Archer (and its donator skin Hunter)
//! starts every spell with a left click; every other class starts with a right click.

use std::collections::VecDeque;

use crate::core::actionbar::Click;
use crate::core::tab_list::CharacterClass;

/// Default delay in client ticks between emitted clicks.
pub const DEFAULT_TICK_INTERVAL: u8 = 2;

/// Maximum clicks allowed in the queue before new casts are rejected.
const MAX_QUEUED_CLICKS: usize = 6;

/// One of the four class spells, in Wynncraft's standard numbering (1 to 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpellSlot {
    First,
    Second,
    Third,
    Fourth,
}

/// The three clicks that cast `slot` for `class`.
///
/// Unknown classes (`None`) use the standard (non-Archer) click order.
pub fn sequence(slot: SpellSlot, class: Option<CharacterClass>) -> [Click; 3] {
    use Click::{Left, Right};

    match (class, slot) {
        (Some(CharacterClass::Archer), SpellSlot::First) => [Left, Right, Left],
        (Some(CharacterClass::Archer), SpellSlot::Second) => [Left, Left, Left],
        (Some(CharacterClass::Archer), SpellSlot::Third) => [Left, Right, Right],
        (Some(CharacterClass::Archer), SpellSlot::Fourth) => [Left, Left, Right],
        (_, SpellSlot::First) => [Right, Left, Right],
        (_, SpellSlot::Second) => [Right, Right, Right],
        (_, SpellSlot::Third) => [Right, Left, Left],
        (_, SpellSlot::Fourth) => [Right, Right, Left],
    }
}

/// A paced queue of spell clicks that emits at most one click every `tick_interval` ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellQueue {
    pending: VecDeque<Click>,
    cooldown: u8,
    tick_interval: u8,
}

impl Default for SpellQueue {
    fn default() -> Self {
        Self::new(DEFAULT_TICK_INTERVAL)
    }
}

impl SpellQueue {
    /// Creates an empty queue emitting one click every `tick_interval` ticks (minimum 1).
    pub fn new(tick_interval: u8) -> Self {
        Self {
            pending: VecDeque::new(),
            cooldown: 0,
            tick_interval: tick_interval.max(1),
        }
    }

    /// Updates the tick interval between clicks (minimum 1).
    pub fn set_interval(&mut self, tick_interval: u8) {
        self.tick_interval = tick_interval.max(1);
    }

    /// Enqueues the three clicks for `slot`.
    ///
    /// Returns `false` without modifying the queue if 6 or more clicks are already queued.
    pub fn enqueue(&mut self, slot: SpellSlot, class: Option<CharacterClass>) -> bool {
        if self.pending.len() >= MAX_QUEUED_CLICKS {
            return false;
        }
        self.pending.extend(sequence(slot, class));
        true
    }

    /// Drops all pending clicks and resets the cooldown.
    pub fn clear(&mut self) {
        self.pending.clear();
        self.cooldown = 0;
    }

    /// Whether there are no clicks waiting to be emitted.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Advances the queue by one client tick and returns the next click to send, if any.
    ///
    /// When `cooldown == 0`, the next click fires immediately and resets the cooldown to
    /// `tick_interval - 1`.
    pub fn tick(&mut self) -> Option<Click> {
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return None;
        }
        let click = self.pending.pop_front()?;
        self.cooldown = self.tick_interval - 1;
        Some(click)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Click::{Left, Right};

    #[test]
    fn standard_class_sequences() {
        for class in [
            None,
            Some(CharacterClass::Mage),
            Some(CharacterClass::Warrior),
            Some(CharacterClass::Assassin),
            Some(CharacterClass::Shaman),
        ] {
            assert_eq!(sequence(SpellSlot::First, class), [Right, Left, Right]);
            assert_eq!(sequence(SpellSlot::Second, class), [Right, Right, Right]);
            assert_eq!(sequence(SpellSlot::Third, class), [Right, Left, Left]);
            assert_eq!(sequence(SpellSlot::Fourth, class), [Right, Right, Left]);
        }
    }

    #[test]
    fn archer_sequences_are_inverted() {
        let archer = Some(CharacterClass::Archer);
        assert_eq!(sequence(SpellSlot::First, archer), [Left, Right, Left]);
        assert_eq!(sequence(SpellSlot::Second, archer), [Left, Left, Left]);
        assert_eq!(sequence(SpellSlot::Third, archer), [Left, Right, Right]);
        assert_eq!(sequence(SpellSlot::Fourth, archer), [Left, Left, Right]);
    }

    #[test]
    fn tick_pacing_with_default_interval() {
        let mut queue = SpellQueue::default();
        assert!(queue.is_empty());
        assert_eq!(queue.tick(), None);

        assert!(queue.enqueue(SpellSlot::First, Some(CharacterClass::Mage)));
        assert!(!queue.is_empty());

        // Interval 2: fires on ticks 1, 3, 5.
        assert_eq!(queue.tick(), Some(Right));
        assert_eq!(queue.tick(), None);
        assert_eq!(queue.tick(), Some(Left));
        assert_eq!(queue.tick(), None);
        assert_eq!(queue.tick(), Some(Right));
        assert!(queue.is_empty());
        assert_eq!(queue.tick(), None);
    }

    #[test]
    fn tick_pacing_clamps_zero_interval_to_one() {
        let mut queue = SpellQueue::new(0);
        assert!(queue.enqueue(SpellSlot::First, Some(CharacterClass::Archer)));

        assert_eq!(queue.tick(), Some(Left));
        assert_eq!(queue.tick(), Some(Right));
        assert_eq!(queue.tick(), Some(Left));
        assert_eq!(queue.tick(), None);
    }

    #[test]
    fn set_interval_updates_spacing_and_clamps() {
        let mut queue = SpellQueue::new(1);
        queue.set_interval(3);
        assert!(queue.enqueue(SpellSlot::Third, None));

        assert_eq!(queue.tick(), Some(Right));
        assert_eq!(queue.tick(), None);
        assert_eq!(queue.tick(), None);
        assert_eq!(queue.tick(), Some(Left));

        queue.set_interval(0);
        // Existing cooldown (2) ticks down, then interval 1 applies to subsequent clicks.
        assert_eq!(queue.tick(), None);
        assert_eq!(queue.tick(), None);
        assert_eq!(queue.tick(), Some(Left));
        assert_eq!(queue.tick(), None);
    }

    #[test]
    fn anti_spam_cap_rejects_at_six_clicks() {
        let mut queue = SpellQueue::new(1);
        assert!(queue.enqueue(SpellSlot::First, Some(CharacterClass::Warrior)));
        assert!(queue.enqueue(SpellSlot::Second, Some(CharacterClass::Warrior)));
        // 6 clicks queued: further enqueues must be refused.
        assert!(!queue.enqueue(SpellSlot::Third, Some(CharacterClass::Warrior)));

        // After draining one click (5 left), another spell can be queued.
        assert_eq!(queue.tick(), Some(Right));
        assert!(queue.enqueue(SpellSlot::Fourth, Some(CharacterClass::Warrior)));
        // Now 8 clicks queued: refused again.
        assert!(!queue.enqueue(SpellSlot::First, Some(CharacterClass::Warrior)));
    }

    #[test]
    fn clear_drops_clicks_and_resets_cooldown() {
        let mut queue = SpellQueue::new(5);
        assert!(queue.enqueue(SpellSlot::First, Some(CharacterClass::Mage)));
        assert_eq!(queue.tick(), Some(Right));
        // Cooldown is now 4, 2 clicks remain.
        queue.clear();
        assert!(queue.is_empty());
        assert_eq!(queue.tick(), None);

        // Next enqueued spell fires immediately on the next tick.
        assert!(queue.enqueue(SpellSlot::Second, Some(CharacterClass::Archer)));
        assert_eq!(queue.tick(), Some(Left));
    }
}
