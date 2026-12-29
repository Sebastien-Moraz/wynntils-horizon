//! Parsed items by what they were parsed from, as the same slots are drawn every frame.

use std::collections::{HashMap, VecDeque};

use super::items::{self, WynnItem};
use super::styled_text::StyledText;

/// Several full banks' worth.
const CAPACITY: usize = 512;

/// The last items parsed, including those that turned out not to be Wynncraft's. An entry never
/// goes stale, since its key is everything the item is parsed from.
#[derive(Debug, Default)]
pub struct ItemCache {
    items: HashMap<u64, Option<WynnItem>>,
    /// The keys of `items`, oldest first.
    order: VecDeque<u64>,
}

impl ItemCache {
    /// What [`items::parse`] reads from `name` and `lore`, parsed only if it isn't known yet.
    pub fn get_or_parse<S: AsRef<str>>(
        &mut self,
        id: &str,
        name: &str,
        lore: &[S],
    ) -> Option<&WynnItem> {
        self.get_or_insert_with(fingerprint(id, name, lore), || items::parse(name, lore))
    }

    /// Like [`Self::get_or_parse`], with [`items::parse_styled`].
    pub fn get_or_parse_styled(
        &mut self,
        id: &str,
        name: &StyledText,
        lore: &[StyledText],
    ) -> Option<&WynnItem> {
        self.get_or_insert_with(fingerprint_styled(id, name, lore), || {
            items::parse_styled(name, lore)
        })
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn get_or_insert_with(
        &mut self,
        key: u64,
        parse: impl FnOnce() -> Option<WynnItem>,
    ) -> Option<&WynnItem> {
        if !self.items.contains_key(&key) {
            if self.order.len() >= CAPACITY
                && let Some(oldest) = self.order.pop_front()
            {
                self.items.remove(&oldest);
            }
            self.order.push_back(key);
        }
        self.items.entry(key).or_insert_with(parse).as_ref()
    }
}

/// 64-bit FNV-1a of an item's id and texts.
pub fn fingerprint<S: AsRef<str>>(id: &str, name: &str, lore: &[S]) -> u64 {
    let mut hash = Fnv1a::default();
    for text in [id, name].into_iter().chain(lore.iter().map(AsRef::as_ref)) {
        hash.text(text);
    }
    hash.0
}

/// 64-bit FNV-1a of an item's id and texts with their colours and fonts, the only styles that
/// [`items::parse_styled`] reads. Never hashes the same bytes as [`fingerprint`], as the two
/// parsers may read one item differently.
fn fingerprint_styled(id: &str, name: &StyledText, lore: &[StyledText]) -> u64 {
    /// Neither in UTF-8 nor the end of a text, so it can't be mistaken for a run.
    const LINE: u8 = 0xFE;

    let mut hash = Fnv1a::default();
    hash.bytes(&[LINE]);
    hash.text(id);
    for line in std::iter::once(name).chain(lore) {
        for part in line.parts() {
            hash.text(&part.text);
            match part.style.color {
                Some(rgb) => {
                    hash.bytes(&[1]);
                    hash.bytes(&rgb.to_le_bytes());
                }
                None => hash.bytes(&[0]),
            }
            match &part.style.font {
                Some(font) => {
                    hash.bytes(&[1]);
                    hash.text(font);
                }
                None => hash.bytes(&[0]),
            }
        }
        hash.bytes(&[LINE]);
    }
    hash.0
}

struct Fnv1a(u64);

impl Default for Fnv1a {
    fn default() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }
}

impl Fnv1a {
    const PRIME: u64 = 0x0000_0100_0000_01B3;

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(Self::PRIME);
        }
    }

    /// 0xFF is in no UTF-8 text, so it keeps `ab`, `c` apart from `a`, `bc`.
    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
        self.bytes(&[0xFF]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::styled_text::PartStyle;

    const LORE: [&str; 2] = ["§a+195% §7Walk Speed", "§5Mythic Wand"];

    #[test]
    fn gives_what_the_parser_does() {
        let mut cache = ItemCache::default();
        assert!(cache.is_empty());
        for _ in 0..2 {
            let item = cache.get_or_parse("minecraft:stick", "§5Warp", &LORE);
            assert_eq!(item, items::parse("§5Warp", &LORE).as_ref());
            assert!(item.is_some());
            let none = cache.get_or_parse("minecraft:stick", "Stick", &[""; 0]);
            assert_eq!(none, None);
        }
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn parses_once_even_without_a_result() {
        let mut cache = ItemCache::default();
        let mut parses = 0;
        for _ in 0..3 {
            let item = cache.get_or_insert_with(7, || {
                parses += 1;
                None
            });
            assert!(item.is_none());
        }
        assert_eq!(parses, 1);
    }

    #[test]
    fn drops_the_oldest_when_full() {
        let mut cache = ItemCache::default();
        for key in 0..CAPACITY as u64 + 3 {
            cache.get_or_insert_with(key, || None);
            assert!(cache.len() <= CAPACITY);
        }
        assert_eq!(cache.len(), CAPACITY);
        assert_eq!(cache.order.len(), CAPACITY);
        assert!(!cache.items.contains_key(&2));
        assert!(cache.items.contains_key(&3));
    }

    #[test]
    fn fingerprints_tell_every_text_apart() {
        // The offset basis and one step of the reference algorithm.
        assert_eq!(fingerprint("", "", &[""; 0]), {
            let step = |hash: u64| (hash ^ 0xFF).wrapping_mul(0x0000_0100_0000_01B3);
            step(step(0xCBF2_9CE4_8422_2325))
        });
        let prints = [
            fingerprint("a", "b", &["c", "d"]),
            fingerprint("b", "a", &["c", "d"]),
            fingerprint("a", "b", &["d", "c"]),
            fingerprint("a", "b", &["cd"]),
            fingerprint("a", "b", &["c", "d", ""]),
            fingerprint("ab", "", &["c", "d"]),
        ];
        for (index, print) in prints.iter().enumerate() {
            assert!(!prints[index + 1..].contains(print));
        }
    }

    fn run(text: &str, color: Option<u32>, font: Option<&str>) -> StyledText {
        let mut out = StyledText::default();
        out.push(
            text,
            &PartStyle {
                color,
                font: font.map(str::to_owned),
                ..PartStyle::default()
            },
        );
        out
    }

    #[test]
    fn gives_what_the_styled_parser_does() {
        let mut cache = ItemCache::default();
        let name = StyledText::from_legacy("§5Warp");
        let mut lore = LORE.map(StyledText::from_legacy).to_vec();
        lore.insert(1, run("\u{E000}", None, Some("minecraft:tooltip/divider")));
        for _ in 0..2 {
            let item = cache.get_or_parse_styled("minecraft:stick", &name, &lore);
            assert_eq!(item, items::parse_styled(&name, &lore).as_ref());
            // Only the font tells the sections.
            assert!(!item.unwrap().sections.is_empty());
            let none = cache.get_or_parse_styled("minecraft:stick", &run("Stick", None, None), &[]);
            assert_eq!(none, None);
        }
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn styled_and_plain_items_are_kept_apart() {
        let mut cache = ItemCache::default();
        assert!(cache.get_or_parse("a", "Warp", &LORE).is_some());
        let name = StyledText::from_plain("Warp");
        let lore = LORE.map(StyledText::from_plain);
        cache.get_or_parse_styled("a", &name, &lore);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn styled_fingerprints_tell_colors_fonts_and_runs_apart() {
        let print = |lore: &[StyledText]| fingerprint_styled("id", &run("Name", None, None), lore);
        let mut two_runs = run("a", Some(1), None);
        two_runs.push("b", &PartStyle::default());
        let mut other_split = run("a", Some(1), None);
        other_split.push(
            "b",
            &PartStyle {
                color: Some(2),
                ..PartStyle::default()
            },
        );
        let prints = [
            print(&[]),
            print(&[StyledText::default()]),
            print(&[run("ab", None, None)]),
            print(&[run("ab", Some(0), None)]),
            print(&[run("ab", Some(1), None)]),
            print(&[run("ab", None, Some("minecraft:hud"))]),
            print(&[run("ab", Some(1), Some("minecraft:hud"))]),
            print(&[two_runs]),
            print(&[other_split]),
            print(&[run("a", Some(1), None), run("b", None, None)]),
        ];
        for (index, print) in prints.iter().enumerate() {
            assert!(!prints[index + 1..].contains(print), "{index}");
        }
        assert_eq!(prints[4], print(&[run("ab", Some(1), None)]));
    }
}
