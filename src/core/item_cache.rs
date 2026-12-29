//! Parsed items by what they were parsed from, as the same slots are drawn every frame.

use std::collections::{HashMap, VecDeque};

use super::items::{self, WynnItem};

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
    const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01B3;

    let texts = [id, name].into_iter().chain(lore.iter().map(AsRef::as_ref));
    texts
        // 0xFF is in no UTF-8 text, so it keeps `ab`, `c` apart from `a`, `bc`.
        .flat_map(|text| text.bytes().chain([0xFF]))
        .fold(OFFSET_BASIS, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(PRIME)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
