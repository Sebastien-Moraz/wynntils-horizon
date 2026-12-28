//! Spell macros: a key queues a spell's clicks, and the ticks send them as the player's own.

use mod_api::{ClientHost, InputKeyEvent, KeyAction};

use crate::core::actionbar::Click;
use crate::core::spell_cast::{SpellQueue, SpellSlot};
use crate::core::tab_list::CharacterClass;

/// Queues the spell of a pressed macro key. A full queue ignores it.
pub fn on_key(
    host: &dyn ClientHost,
    event: &InputKeyEvent<'_>,
    queue: &mut SpellQueue,
    class: Option<CharacterClass>,
    enabled: bool,
) {
    if !enabled || event.action != KeyAction::Press || event.modifiers != 0 {
        return;
    }
    if let Some(slot) = pressed_slot(event.key, event.layout_key)
        && host.playing()
    {
        queue.enqueue(slot, class);
    }
}

/// Sends the next click that is due. Opening a screen drops the ones left.
pub fn tick(host: &mut dyn ClientHost, queue: &mut SpellQueue) {
    if !host.playing() {
        queue.clear();
        return;
    }
    // Refused only for an unknown mapping or outside a world, and `playing` rules that out.
    match queue.tick() {
        Some(Click::Left) => {
            let _ = host.click_mapping("key.attack");
        }
        Some(Click::Right) => {
            let _ = host.click_mapping("key.use");
        }
        None => {}
    }
}

/// The spell of a key, by the name its layout gives it, else by its physical name: a keypad digit
/// can have the layout name of the ordinary digit.
fn pressed_slot(key: &str, layout_key: Option<&str>) -> Option<SpellSlot> {
    layout_key.and_then(slot_of).or_else(|| slot_of(key))
}

fn slot_of(key: &str) -> Option<SpellSlot> {
    Some(match key {
        "key.keyboard.keypad.1" | "key.keyboard.f6" => SpellSlot::First,
        "key.keyboard.keypad.2" | "key.keyboard.f7" => SpellSlot::Second,
        "key.keyboard.keypad.3" | "key.keyboard.f8" => SpellSlot::Third,
        "key.keyboard.keypad.4" | "key.keyboard.f9" => SpellSlot::Fourth,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_keys() {
        let slots = [
            SpellSlot::First,
            SpellSlot::Second,
            SpellSlot::Third,
            SpellSlot::Fourth,
        ];
        for (index, slot) in slots.into_iter().enumerate() {
            let keypad = format!("key.keyboard.keypad.{}", index + 1);
            let function = format!("key.keyboard.f{}", index + 6);
            let digit = format!("key.keyboard.{}", index + 1);
            for key in [&keypad, &function] {
                assert_eq!(pressed_slot(key, None), Some(slot));
                assert_eq!(pressed_slot(key, Some(key)), Some(slot));
            }
            assert_eq!(pressed_slot(&keypad, Some(&digit)), Some(slot));
            assert_eq!(pressed_slot(&digit, Some(&digit)), None);
        }
        assert_eq!(pressed_slot("key.keyboard.f5", None), None);
    }
}
