//! What an open container is. Wynncraft draws its menus as a glyph of the title, placed by a
//! spacer, so the title's codepoints tell them apart.

use super::styled_text::StyledText;
use super::text_strip::strip_codes;

/// The id of every container's screen, and of the player's own inventory.
const INVENTORY_SCREEN: &str = "inventory";

/// Slots of the player's own inventory: main, armour, offhand and crafting grid.
const PLAYER_SLOTS: usize = 46;

/// What the titles of all personal storages start with; the next glyph names the storage.
const STORAGE_TITLE: &str = "\u{CFFF0}\u{E00F}\u{CFF68}";
/// The same for the trade market's pages.
const MARKET_TITLE: &str = "\u{CFFE8}";
const MARKET_REVEAL_TITLE: &str = "What would you like to reveal?";
const CONTENT_BOOK_TITLE: &str = "\u{CFFEE}\u{E004}";

/// The kinds of screen the mod treats differently.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    AccountBank,
    CharacterBank,
    /// The personal block bank or an island's.
    BlockBank,
    Bookshelf,
    MiscBucket,
    /// Any page of the trade market.
    TradeMarket,
    LootChest,
    ContentBook,
    /// The player's own inventory, with no container open.
    PlayerInventory,
    /// Any other container.
    GenericContainer,
    /// Not a screen with a container, or none at all.
    #[default]
    NonContainer,
}

impl ContainerKind {
    /// `title` is `None` on a screen the server didn't open, and `slot_count` includes the
    /// player's own slots.
    pub fn classify(
        screen_id: &str,
        title: Option<&StyledText>,
        slot_count: Option<usize>,
    ) -> Self {
        // The creative screen is left out: it has a search of its own.
        if screen_id != INVENTORY_SCREEN {
            return Self::NonContainer;
        }
        match title {
            Some(title) => {
                Self::from_title(&strip_codes(&title.plain())).unwrap_or(Self::GenericContainer)
            }
            None if slot_count.is_some_and(|count| count > PLAYER_SLOTS) => Self::GenericContainer,
            None => Self::PlayerInventory,
        }
    }

    fn from_title(title: &str) -> Option<Self> {
        if let Some(storage) = title.strip_prefix(STORAGE_TITLE) {
            return match storage {
                "\u{F000}" => Some(Self::AccountBank),
                "\u{F001}" => Some(Self::CharacterBank),
                "\u{F002}" | "\u{F003}" => Some(Self::BlockBank),
                "\u{F004}" => Some(Self::MiscBucket),
                "\u{F005}" => Some(Self::Bookshelf),
                _ => None,
            };
        }
        let is_market = title == MARKET_REVEAL_TITLE
            || title.strip_prefix(MARKET_TITLE).is_some_and(is_market_page);
        if is_market {
            Some(Self::TradeMarket)
        } else if title == CONTENT_BOOK_TITLE {
            Some(Self::ContentBook)
        } else if is_loot_chest(title) {
            Some(Self::LootChest)
        } else {
            None
        }
    }

    /// Whether a screen of this kind shows slots, the player's own inventory included.
    pub fn has_slots(&self) -> bool {
        *self != Self::NonContainer
    }

    /// Whether the search bar is of use: in every container, but not in the player's inventory.
    pub fn supports_search(&self) -> bool {
        !matches!(self, Self::PlayerInventory | Self::NonContainer)
    }
}

/// Reads a trade market title after its spacer. Other menus share the spacer.
fn is_market_page(page: &str) -> bool {
    let mut chars = page.chars();
    let glyph = chars.next();
    let item = chars.as_str();
    match glyph {
        // Filters, search, order and trades.
        Some('\u{E010}'..='\u{E013}') => item.is_empty(),
        // Selling, with an item or before one is chosen.
        Some('\u{E014}') => true,
        // Buying an item.
        Some('\u{E015}') => !item.is_empty(),
        _ => false,
    }
}

/// `Loot Chest [✫✫✫✫]`, its tier in the stars' colours.
fn is_loot_chest(title: &str) -> bool {
    title
        .strip_prefix("Loot Chest [")
        .and_then(|rest| rest.strip_suffix(']'))
        .is_some_and(|stars| !stars.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A title as Wynntils' patterns match it, which are written in UTF-16.
    fn utf16(units: &[u16]) -> String {
        String::from_utf16(units).unwrap()
    }

    fn classify(title: &str) -> ContainerKind {
        let title = StyledText::from_legacy(title);
        ContainerKind::classify("inventory", Some(&title), Some(90))
    }

    #[test]
    fn personal_storages() {
        for (glyph, kind) in [
            (0xF000, ContainerKind::AccountBank),
            (0xF001, ContainerKind::CharacterBank),
            (0xF002, ContainerKind::BlockBank),
            (0xF003, ContainerKind::BlockBank),
            (0xF004, ContainerKind::MiscBucket),
            (0xF005, ContainerKind::Bookshelf),
            (0xF006, ContainerKind::GenericContainer),
        ] {
            let title = utf16(&[0xDAFF, 0xDFF0, 0xE00F, 0xDAFF, 0xDF68, glyph]);
            assert_eq!(classify(&title), kind, "{glyph:X}");
            assert_eq!(classify(&format!("§f{title}")), kind);
            let longer = classify(&format!("{title}x"));
            assert_eq!(longer, ContainerKind::GenericContainer);
        }
    }

    #[test]
    fn trade_market_pages() {
        let page = |glyph: u16, item: &str| utf16(&[0xDAFF, 0xDFE8, glyph]) + item;
        for title in [
            page(0xE010, ""),
            page(0xE011, ""),
            page(0xE012, ""),
            page(0xE013, ""),
            page(0xE014, ""),
            page(0xE014, "Warp"),
            page(0xE015, "Warp"),
            "What would you like to reveal?".to_owned(),
        ] {
            assert_eq!(classify(&title), ContainerKind::TradeMarket, "{title:?}");
        }
        // The last is the scrap menu.
        let scrap = utf16(&[
            0xDAFF, 0xDFE8, 0xE037, 0xDAFF, 0xDF42, 0xF024, 0xDAFF, 0xDF5B, 0xF030,
        ]);
        for title in [page(0xE011, "x"), page(0xE015, ""), page(0xE016, ""), scrap] {
            let kind = classify(&title);
            assert_eq!(kind, ContainerKind::GenericContainer, "{title:?}");
        }
    }

    #[test]
    fn loot_chests_of_every_tier() {
        for title in [
            "Loot Chest §7[§f✫§8✫✫✫§7]",
            "Loot Chest §e[§6✫✫§8✫✫§e]",
            "Loot Chest §5[§d✫✫✫§8✫§5]",
            "Loot Chest §3[§b✫✫✫✫§3]",
            "Loot Chest [✫✫✫✫]",
        ] {
            assert_eq!(classify(title), ContainerKind::LootChest, "{title}");
            let unread = StyledText::from_plain(title);
            let kind = ContainerKind::classify("inventory", Some(&unread), None);
            assert_eq!(kind, ContainerKind::LootChest);
        }
        for title in ["Loot Chest", "Loot Chest []", "Chest", "My Loot Chest [x]"] {
            assert_eq!(classify(title), ContainerKind::GenericContainer, "{title}");
        }
    }

    #[test]
    fn content_book() {
        let title = utf16(&[0xDAFF, 0xDFEE, 0xE004]);
        assert_eq!(classify(&title), ContainerKind::ContentBook);
        // The glyph alone, or after another spacer, is another menu.
        for title in ["\u{E004}".to_owned(), utf16(&[0xDAFF, 0xDFDC, 0xE004])] {
            assert_eq!(classify(&title), ContainerKind::GenericContainer);
        }
    }

    #[test]
    fn screens_without_a_title() {
        let classify = |id, slots| ContainerKind::classify(id, None, slots);
        assert_eq!(
            classify("inventory", Some(46)),
            ContainerKind::PlayerInventory
        );
        assert_eq!(classify("inventory", None), ContainerKind::PlayerInventory);
        assert_eq!(
            classify("inventory", Some(63)),
            ContainerKind::GenericContainer
        );
        assert_eq!(classify("creative", Some(46)), ContainerKind::NonContainer);
        assert_eq!(classify("", None), ContainerKind::NonContainer);
        // Whatever the title says.
        let bank = StyledText::from_plain("\u{CFFF0}\u{E00F}\u{CFF68}\u{F000}");
        let kind = ContainerKind::classify("book_view", Some(&bank), Some(90));
        assert_eq!(kind, ContainerKind::NonContainer);
        assert_eq!(super::ContainerKind::default(), kind);
    }

    #[test]
    fn search_is_for_containers() {
        for kind in [
            ContainerKind::AccountBank,
            ContainerKind::CharacterBank,
            ContainerKind::BlockBank,
            ContainerKind::Bookshelf,
            ContainerKind::MiscBucket,
            ContainerKind::TradeMarket,
            ContainerKind::LootChest,
            ContainerKind::ContentBook,
            ContainerKind::GenericContainer,
        ] {
            assert!(kind.supports_search() && kind.has_slots(), "{kind:?}");
        }
        assert!(!ContainerKind::PlayerInventory.supports_search());
        assert!(ContainerKind::PlayerInventory.has_slots());
        assert!(!ContainerKind::NonContainer.supports_search());
        assert!(!ContainerKind::NonContainer.has_slots());
    }
}
