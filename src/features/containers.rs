//! Item slots: rarity colours, badges, locks and search results.

use mod_api::{ClientHost, DrawContext, Flow, ItemIconDrawEvent, KeyMappingPreEvent, Text};

use crate::core::config::Config;
use crate::core::items::{self, ItemKind, WynnItem};
use crate::core::search::SearchQuery;

/// A slot's icon is this many GUI pixels square.
const SLOT: f32 = 16.0;
const BADGE_SCALE: f32 = 0.75;
const LOCK_SIZE: f32 = 4.0;

const BADGE_TEXT: u32 = 0xFFFF_FFFF;
const LOCK: u32 = 0xEEFF_D700;
const MATCH_BORDER: u32 = 0xCCFF_FF00;
const MISMATCH_DIM: u32 = 0x9900_0000;

/// Draws what the mod knows about the item of a slot, before the game draws its icon.
pub fn draw_slot_overlay(
    host: &dyn ClientHost,
    event: &mut ItemIconDrawEvent<'_>,
    config: &Config,
    search: &SearchQuery,
) {
    if event.carried {
        return;
    }
    // Reading the item copies its texts, and this runs for every slot of every frame.
    let texts = (config.rarity_highlights || !search.is_empty()).then(|| {
        let name = event.stack.display_name_plain(host).unwrap_or_default();
        let lore = event.stack.lore(host);
        let lore: Vec<String> = lore.iter().map(|line| line.plain()).collect();
        (name, lore)
    });
    if config.rarity_highlights
        && let Some((name, lore)) = &texts
        && let Some(item) = items::parse(name, lore)
    {
        draw_item(event.draw, event.at, &item);
    }
    if is_locked(config, event.slot) {
        draw_lock(event.draw, event.at);
    }
    if !search.is_empty()
        && let Some((name, lore)) = &texts
    {
        draw_search(event.draw, event.at, search.matches(name, lore));
    }
}

/// Cancels the drop key when the selected hotbar slot is locked, and says so in the chat.
pub fn check_drop_lock(
    host: &mut dyn ClientHost,
    event: &KeyMappingPreEvent<'_>,
    config: &Config,
) -> Flow {
    if event.mapping != "key.drop" || !event.pressed {
        return Flow::Continue;
    }
    let Some(slot) = host
        .local_selected_slot()
        .filter(|&slot| config.is_slot_locked(slot))
    else {
        return Flow::Continue;
    };
    // Refused only for text over the size or nesting limits, which this never reaches.
    let _ = host.chat_line(Text::literal(format!(
        "[Wynntils] Slot {slot} is locked (/wynn lock to unlock)"
    )));
    Flow::Cancel
}

/// `slot` is negative for an icon that isn't in a slot of the open screen.
fn is_locked(config: &Config, slot: i32) -> bool {
    u8::try_from(slot).is_ok_and(|slot| config.is_slot_locked(slot))
}

fn draw_item(draw: &mut dyn DrawContext, at: [f32; 2], item: &WynnItem) {
    let [x, y] = at;
    // Fully transparent for `Normal`.
    if item.rarity.highlight_argb() != 0 {
        draw.fill([x, y, SLOT, SLOT], item.rarity.highlight_argb());
        draw_border(draw, at, item.rarity.border_argb());
    }
    match item.kind {
        ItemKind::Unidentified => {
            let width = draw.text_width("?") * BADGE_SCALE;
            draw_badge(draw, "?", [x + SLOT - 1.0 - width, y + 1.0]);
        }
        ItemKind::Powder { tier, .. } | ItemKind::EmeraldPouch { tier } => {
            draw_badge(draw, &tier.to_string(), [x + 1.0, y + 1.0]);
        }
        _ => {}
    }
}

fn draw_badge(draw: &mut dyn DrawContext, text: &str, at: [f32; 2]) {
    draw.text_scaled(text, at, BADGE_TEXT, true, BADGE_SCALE);
}

fn draw_lock(draw: &mut dyn DrawContext, [x, y]: [f32; 2]) {
    draw.fill([x, y + SLOT - LOCK_SIZE, LOCK_SIZE, LOCK_SIZE], LOCK);
}

fn draw_search(draw: &mut dyn DrawContext, at: [f32; 2], matches: bool) {
    if matches {
        draw_border(draw, at, MATCH_BORDER);
    } else {
        draw.fill([at[0], at[1], SLOT, SLOT], MISMATCH_DIM);
    }
}

/// A border inside the slot, 1 pixel wide. Its sides don't overlap: they are translucent.
fn draw_border(draw: &mut dyn DrawContext, [x, y]: [f32; 2], argb: u32) {
    let far = SLOT - 1.0;
    draw.fill([x, y, SLOT, 1.0], argb);
    draw.fill([x, y + far, SLOT, 1.0], argb);
    draw.fill([x, y + 1.0, 1.0, SLOT - 2.0], argb);
    draw.fill([x + far, y + 1.0, 1.0, SLOT - 2.0], argb);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        fn text_scaled(&mut self, text: &str, at: [f32; 2], _: u32, _: bool, _: f32) {
            self.texts.push((text.to_owned(), at));
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    fn drawn(name: &str, lore: &[&str]) -> Recorder {
        let mut recorder = Recorder::default();
        draw_item(&mut recorder, AT, &items::parse(name, lore).unwrap());
        recorder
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
        let recorder = drawn("§5Warp", &["§5Mythic Wand"]);
        assert!(recorder.texts.is_empty());
        for (index, colors) in pixels(&recorder.fills).iter().enumerate() {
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
        let powder = drawn("Earth Powder VI", &[]);
        assert!(powder.fills.is_empty());
        assert_eq!(powder.texts, [("6".to_owned(), [11.0, 21.0])]);
        let pouch = drawn("Emerald Pouch [Tier VII]", &[]);
        assert_eq!(pouch.texts, [("7".to_owned(), [11.0, 21.0])]);
        let sealed = drawn("Unidentified Bow", &["- Tier: Mythic"]);
        assert_eq!(sealed.texts, [("?".to_owned(), [20.5, 21.0])]);
        assert!(!sealed.fills.is_empty());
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
}
