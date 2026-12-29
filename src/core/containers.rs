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

/// Titles of the guild logs, after `<guild>'s `.
const GUILD_LOGS: [&str; 6] = [
    "General",
    "Objectives",
    "Wars",
    "Economy",
    "Public Bank",
    "HR Bank",
];
/// Where the second name starts in the title of a trade between players.
const TRADE_PARTNER_AT: usize = 21;

/// The kinds of screen the mod treats differently, after the containers of Wynntils'
/// `ContainerModel`.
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
    /// A guild's bank.
    GuildBank,
    /// A guild's management, members, territories, diplomacy, badges or logs.
    GuildMenu,
    /// The list of servers.
    Lobby,
    /// Choosing a character, or creating one.
    CharacterSelection,
    /// The character menu, which the compass opens.
    Compass,
    /// A trade between two players.
    Trade,
    /// The blacksmith's selling and repairing.
    Blacksmith,
    /// The item identifier, for identifications or augments.
    Identifier,
    /// Any reward chest but a loot chest: raids, lootruns, bombs, events, dailies.
    RewardChest,
    /// The leaderboard's and the rating's rewards.
    RankingRewards,
    /// A match the party finder found.
    PartyFinder,
    /// The gambits and players before a raid.
    RaidStart,
    /// The ability tree, or its reset.
    AbilityTree,
    Aspects,
    MasteryTomes,
    CraftingStation,
    ScrapMenu,
    EmeraldPouch,
    IngredientPouch,
    MountFeeder,
    /// The cosmetics one owns, or their preview.
    Cosmetic,
    /// The store and its pages.
    Store,
    /// A jukebox or its song selection.
    Jukebox,
    /// The list of housing islands.
    HousingList,
    Seaskipper,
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
            return Some(Self::TradeMarket);
        }
        Self::from_glyphs(title)
            .or_else(|| Self::from_name(title))
            .or_else(|| Self::from_guild_title(title))
            .or_else(|| {
                if is_loot_chest(title) {
                    Some(Self::LootChest)
                } else if title.strip_suffix(" Pouch").is_some_and(is_owner) {
                    Some(Self::IngredientPouch)
                } else if is_player_trade(title) {
                    Some(Self::Trade)
                } else {
                    None
                }
            })
    }

    /// Menus drawn by the resource pack: a spacer, a glyph, and for some more of both.
    fn from_glyphs(title: &str) -> Option<Self> {
        let mut chars = title.chars();
        let spacer = chars.next()?;
        let glyph = chars.next()?;
        let rest = chars.as_str();
        if rest.is_empty() {
            return match (spacer, glyph) {
                ('\u{CFFEA}', '\u{E000}' | '\u{E001}' | '\u{E057}') => Some(Self::AbilityTree),
                ('\u{CFFEA}', '\u{E002}') => Some(Self::Aspects),
                ('\u{CFFEA}', '\u{E00E}') | ('\u{CFFF2}', '\u{E00A}') => Some(Self::RewardChest),
                ('\u{CFFEE}', '\u{E004}') => Some(Self::ContentBook),
                ('\u{CFFDC}', '\u{E003}') => Some(Self::Compass),
                ('\u{CFFDB}', '\u{E005}') => Some(Self::MasteryTomes),
                ('\u{CFFD0}', '\u{E025}') | ('\u{CFFD5}', '\u{E01F}') => {
                    Some(Self::CharacterSelection)
                }
                ('\u{CFFE1}', '\u{E00C}') => Some(Self::RaidStart),
                ('\u{CFFE0}', '\u{E041}'..='\u{E051}') => Some(Self::PartyFinder),
                ('\u{CFFED}', '\u{E058}') => Some(Self::MountFeeder),
                ('\u{CFFF8}', '\u{E016}' | '\u{E017}') => Some(Self::Blacksmith),
                ('\u{CFFF8}', '\u{E018}' | '\u{E019}') => Some(Self::Identifier),
                _ => None,
            };
        }
        match (spacer, glyph) {
            // The raid's glyph, whichever it is, ends the preview's title.
            ('\u{CFFEA}', '\u{E00D}') => rest
                .strip_prefix('\u{CFF6F}')
                .is_some_and(|raid| raid.chars().count() == 1)
                .then_some(Self::RewardChest),
            ('\u{CFFE8}', '\u{E037}') => {
                (rest == "\u{CFF42}\u{F024}\u{CFF5B}\u{F030}").then_some(Self::ScrapMenu)
            }
            ('\u{CFFF8}', '\u{E030}'..='\u{E033}') => {
                is_cosmetic_type(rest.strip_prefix('\u{CFF80}')?).then_some(Self::Cosmetic)
            }
            ('\u{CFFF8}', '\u{E053}') => matches!(
                single_char(rest.strip_prefix('\u{CFF80}')?),
                Some('\u{F041}'..='\u{F048}')
            )
            .then_some(Self::CraftingStation),
            ('\u{CFFF4}', '\u{E02C}') => is_store_front(rest).then_some(Self::Store),
            ('\u{CFFF4}', '\u{E02D}') => rest
                .strip_prefix('\u{CFF7C}')
                .is_some_and(is_store_page)
                .then_some(Self::Store),
            _ => None,
        }
    }

    /// Menus titled in plain words.
    fn from_name(title: &str) -> Option<Self> {
        match title {
            "Wynncraft Servers" => Some(Self::Lobby),
            "Challenge Rewards"
            | "Daily Rewards"
            | "Event Rewards"
            | "Flying Chest Rewards"
            | "Ingredient Bomb Rewards"
            | "Item Bomb Rewards"
            | "Objective Rewards" => Some(Self::RewardChest),
            "Leaderboard Rewards" | "Rating Rewards" => Some(Self::RankingRewards),
            "Player's Jukebox" | "Select Songs" | "Select a Song" => Some(Self::Jukebox),
            "Available Islands" => Some(Self::HousingList),
            "V.S.S. Seaskipper" => Some(Self::Seaskipper),
            // The pack draws the gaps of this one with `À`.
            "EmeraldÀÀÀÀPouchÀ" => Some(Self::EmeraldPouch),
            _ => None,
        }
    }

    /// `<guild>: <menu>`, or `<guild>'s Log: <log>`.
    fn from_guild_title(title: &str) -> Option<Self> {
        let named = |suffix| {
            title
                .strip_suffix(suffix)
                .is_some_and(|guild: &str| !guild.is_empty())
        };
        // Wynntils takes only letters and spaces for the name before these two.
        let lettered = |suffix| {
            title.strip_suffix(suffix).is_some_and(|guild: &str| {
                !guild.is_empty()
                    && guild
                        .chars()
                        .all(|c| c.is_ascii_alphabetic() || c.is_ascii_whitespace())
            })
        };
        let is_bank = title
            .strip_suffix(')')
            .and_then(|rest| rest.rsplit_once(": Bank ("))
            .is_some_and(|(guild, tab)| !guild.is_empty() && !tab.is_empty());
        let is_log = title
            .rsplit_once(" Log: ")
            .is_some_and(|(owner, log)| is_owner(owner) && GUILD_LOGS.contains(&log));
        if is_bank {
            Some(Self::GuildBank)
        } else if is_log
            || named(": Members")
            || named(": Territories")
            || named(": Badges")
            || lettered(": Manage")
            || lettered(": Diplomacy")
        {
            Some(Self::GuildMenu)
        } else {
            None
        }
    }

    /// Whether a screen of this kind shows slots, the player's own inventory included.
    pub fn has_slots(&self) -> bool {
        *self != Self::NonContainer
    }

    /// Whether the search bar is of use: where there are items or a list to look through, as
    /// opposed to a menu of buttons. These are Wynntils' searchable containers, and besides them
    /// the trade market, reward chests and containers not recognized.
    pub fn supports_search(&self) -> bool {
        matches!(
            self,
            Self::AccountBank
                | Self::CharacterBank
                | Self::BlockBank
                | Self::Bookshelf
                | Self::MiscBucket
                | Self::GuildBank
                | Self::GuildMenu
                | Self::TradeMarket
                | Self::LootChest
                | Self::RewardChest
                | Self::ContentBook
                | Self::Cosmetic
                | Self::Jukebox
                | Self::HousingList
                | Self::GenericContainer
        )
    }

    /// Whether this is a bank: of the account, the character, blocks or a guild.
    pub fn is_bank(&self) -> bool {
        matches!(
            self,
            Self::AccountBank | Self::CharacterBank | Self::BlockBank | Self::GuildBank
        )
    }

    /// Whether items are kept here: a bank, the bookshelf, the misc bucket or a pouch.
    pub fn is_storage(&self) -> bool {
        self.is_bank()
            || matches!(
                self,
                Self::Bookshelf | Self::MiscBucket | Self::EmeraldPouch | Self::IngredientPouch
            )
    }

    /// Whether this is a recognized menu of the server's, as opposed to a storage, a chest of
    /// loot or rewards, the player's inventory or a container not recognized.
    pub fn is_menu(&self) -> bool {
        !self.is_storage()
            && !matches!(
                self,
                Self::LootChest
                    | Self::RewardChest
                    | Self::PlayerInventory
                    | Self::GenericContainer
                    | Self::NonContainer
            )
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

fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// The glyph naming a kind of cosmetic, or their preview.
fn is_cosmetic_type(glyph: &str) -> bool {
    matches!(
        single_char(glyph),
        Some('\u{F010}'..='\u{F017}' | '\u{F01A}' | '\u{F01D}' | '\u{F020}' | '\u{F021}')
            | Some('\u{F023}' | '\u{F029}')
    )
}

/// The store's front page, after its first glyph. The two `.` of Wynntils' pattern are any
/// character.
fn is_store_front(rest: &str) -> bool {
    let Some(rest) = rest.strip_prefix("\u{CFF7C}\u{F027}\u{CFF52}\u{D003D}") else {
        return false;
    };
    let mut chars = rest.chars();
    chars.next().is_some()
        && chars
            .as_str()
            .strip_prefix("\u{CFF22}\u{D0040}")
            .and_then(|rest| rest.strip_suffix("\u{CFF2F}"))
            .is_some_and(|any| any.chars().count() == 1)
}

/// A store page, from the glyph naming it.
fn is_store_page(page: &str) -> bool {
    matches!(
        page.chars().next(),
        Some(
            '\u{F00F}'
                | '\u{F012}'
                | '\u{F015}'
                | '\u{F018}'
                | '\u{F019}'
                | '\u{F01B}'
                | '\u{F01E}'
        )
    )
}

/// `<name>'s`, or `<name>'` for a name ending in s.
fn is_owner(owner: &str) -> bool {
    owner
        .strip_suffix("'s")
        .or_else(|| owner.strip_suffix('\''))
        .is_some_and(|name| !name.is_empty())
}

/// The two traders' names, spaces putting the second at a fixed column.
fn is_player_trade(title: &str) -> bool {
    let is_name = |name: &str, shortest: usize| {
        (shortest..=16).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    title
        .split_at_checked(TRADE_PARTNER_AT)
        .is_some_and(|(own, partner)| {
            own.ends_with(' ') && is_name(own.trim_end_matches(' '), 3) && is_name(partner, 1)
        })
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
        for title in [page(0xE011, "x"), page(0xE015, ""), page(0xE016, "")] {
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

    /// A spacer and a glyph, as UTF-16 writes the spacer.
    fn menu(spacer: u16, glyph: u16) -> String {
        utf16(&[0xDAFF, spacer, glyph])
    }

    fn assert_all(kind: ContainerKind, titles: &[String]) {
        for title in titles {
            assert_eq!(classify(title), kind, "{title:?}");
        }
    }

    fn assert_generic(titles: &[&str]) {
        for title in titles {
            let kind = classify(title);
            assert_eq!(kind, ContainerKind::GenericContainer, "{title:?}");
        }
    }

    fn owned(titles: &[&str]) -> Vec<String> {
        titles.iter().map(|&title| title.to_owned()).collect()
    }

    #[test]
    fn glyph_menus() {
        use ContainerKind as Kind;
        for (spacer, glyph, kind) in [
            (0xDFEA, 0xE000, Kind::AbilityTree),
            (0xDFEA, 0xE057, Kind::AbilityTree),
            (0xDFEA, 0xE001, Kind::AbilityTree),
            (0xDFEA, 0xE002, Kind::Aspects),
            (0xDFEA, 0xE00E, Kind::RewardChest),
            (0xDFF2, 0xE00A, Kind::RewardChest),
            (0xDFDC, 0xE003, Kind::Compass),
            (0xDFDB, 0xE005, Kind::MasteryTomes),
            (0xDFD0, 0xE025, Kind::CharacterSelection),
            (0xDFD5, 0xE01F, Kind::CharacterSelection),
            (0xDFE1, 0xE00C, Kind::RaidStart),
            (0xDFE0, 0xE041, Kind::PartyFinder),
            (0xDFE0, 0xE051, Kind::PartyFinder),
            (0xDFED, 0xE058, Kind::MountFeeder),
            (0xDFF8, 0xE016, Kind::Blacksmith),
            (0xDFF8, 0xE017, Kind::Blacksmith),
            (0xDFF8, 0xE018, Kind::Identifier),
            (0xDFF8, 0xE019, Kind::Identifier),
        ] {
            let title = menu(spacer, glyph);
            assert_eq!(classify(&title), kind, "{spacer:X} {glyph:X}");
            assert_generic(&[&format!("{title}x")]);
        }
        assert_generic(&[&menu(0xDFE0, 0xE052), &menu(0xDFEA, 0xE003)]);
    }

    #[test]
    fn raid_reward_preview() {
        let preview = menu(0xDFEA, 0xE00D) + &utf16(&[0xDAFF, 0xDF6F]);
        assert_all(ContainerKind::RewardChest, &[format!("{preview}\u{F00A}")]);
        assert_generic(&[&preview, &format!("{preview}ab")]);
    }

    #[test]
    fn scrap_menu() {
        let title = utf16(&[
            0xDAFF, 0xDFE8, 0xE037, 0xDAFF, 0xDF42, 0xF024, 0xDAFF, 0xDF5B, 0xF030,
        ]);
        assert_all(ContainerKind::ScrapMenu, std::slice::from_ref(&title));
        assert_generic(&[&menu(0xDFE8, 0xE037), &format!("{title}x")]);
    }

    #[test]
    fn cosmetics() {
        let title = |colour: u16, kind: u16| menu(0xDFF8, colour) + &menu(0xDF80, kind);
        for kind in [
            0xF010, 0xF011, 0xF012, 0xF013, 0xF014, 0xF015, 0xF016, 0xF017, 0xF01A, 0xF01D, 0xF020,
            0xF021, 0xF023, 0xF029,
        ] {
            assert_all(ContainerKind::Cosmetic, &[title(0xE030, kind)]);
        }
        assert_all(ContainerKind::Cosmetic, &[title(0xE033, 0xF011)]);
        assert_generic(&[&title(0xE034, 0xF011), &title(0xE030, 0xF022)]);
    }

    #[test]
    fn crafting_stations() {
        let title = |profession: u16| menu(0xDFF8, 0xE053) + &menu(0xDF80, profession);
        for profession in 0xF041..=0xF048 {
            assert_all(ContainerKind::CraftingStation, &[title(profession)]);
        }
        assert_generic(&[&title(0xF040), &title(0xF049), &menu(0xDFF8, 0xE053)]);
    }

    #[test]
    fn store_and_its_pages() {
        let front = utf16(&[
            0xDAFF, 0xDFF4, 0xE02C, 0xDAFF, 0xDF7C, 0xF027, 0xDAFF, 0xDF52, 0xDB00, 0xDC3D, 0x61,
            0xDAFF, 0xDF22, 0xDB00, 0xDC40, 0x62, 0xDAFF, 0xDF2F,
        ]);
        let page = |glyph: u16| menu(0xDFF4, 0xE02D) + &menu(0xDF7C, glyph);
        assert_all(ContainerKind::Store, std::slice::from_ref(&front));
        for glyph in [0xF018, 0xF012, 0xF01E, 0xF00F, 0xF015, 0xF01B, 0xF019] {
            assert_all(ContainerKind::Store, &[page(glyph), page(glyph) + "more"]);
        }
        assert_generic(&[&format!("{front}x"), &page(0xF010), &menu(0xDFF4, 0xE02C)]);
    }

    #[test]
    fn menus_named_in_words() {
        use ContainerKind as Kind;
        for (kind, titles) in [
            (Kind::Lobby, &["Wynncraft Servers"][..]),
            (
                Kind::RewardChest,
                &[
                    "Challenge Rewards",
                    "Daily Rewards",
                    "Event Rewards",
                    "Flying Chest Rewards",
                    "Ingredient Bomb Rewards",
                    "Item Bomb Rewards",
                    "Objective Rewards",
                ],
            ),
            (
                Kind::RankingRewards,
                &["Leaderboard Rewards", "Rating Rewards"],
            ),
            (
                Kind::Jukebox,
                &["Player's Jukebox", "Select Songs", "Select a Song"],
            ),
            (Kind::HousingList, &["Available Islands"]),
            (Kind::Seaskipper, &["V.S.S. Seaskipper"]),
            (
                Kind::EmeraldPouch,
                &["EmeraldÀÀÀÀPouchÀ", "§0EmeraldÀÀÀÀPouchÀ"],
            ),
            (Kind::IngredientPouch, &["Salted's Pouch", "Ross' Pouch"]),
        ] {
            assert_all(kind, &owned(titles));
        }
        assert_generic(&[
            "Wynncraft Servers 2",
            "Rewards",
            "Pouch",
            "'s Pouch",
            "A Pouch",
        ]);
    }

    #[test]
    fn guild_bank() {
        let titles = ["Idiot Co: Bank (Everyone)", "A: Bank (High Ranked)"];
        assert_all(ContainerKind::GuildBank, &owned(&titles));
        assert_generic(&["Bank (Everyone)", ": Bank (x)", "A: Bank ()", "A: Bank"]);
    }

    #[test]
    fn guild_menus() {
        let mut titles = owned(&[
            "Idiot Co: Manage",
            "Idiot Co: Members",
            "Idiot Co: Territories",
            "Idiot Co: Diplomacy",
            "Idiot Co: Badges",
            "Titans' Log: Wars",
        ]);
        titles.extend(GUILD_LOGS.map(|log| format!("Idiot Co's Log: {log}")));
        assert_all(ContainerKind::GuildMenu, &titles);
        assert_generic(&[
            ": Members",
            "Co2: Manage",
            "Co2: Diplomacy",
            "A Log: Wars",
            "A's Log: Other",
        ]);
    }

    #[test]
    fn player_trades() {
        // Wynntils' own examples.
        let titles = [
            "ShadowCat118         ShadowCat11",
            "ShadowCat117         ShadowCat11",
            "ShadowCat117         Wanytails",
            "Wanytails            ShadowCat11",
        ];
        assert_all(ContainerKind::Trade, &owned(&titles));
        assert_generic(&[
            "AUsernameLongerThan21ShadowCat",
            "NameWithUnicode\u{E007}   ShadowCat",
            "TooFewSpaces ShadowCat",
            "Ab                   ShadowCat",
            "ShadowCat117         ",
        ]);
    }

    #[test]
    fn helpers_of_every_kind() {
        use ContainerKind as Kind;
        // Search, bank, storage, menu. A new variant doesn't compile until it has its own.
        let expected = |kind| match kind {
            Kind::AccountBank | Kind::CharacterBank | Kind::BlockBank | Kind::GuildBank => {
                [true, true, true, false]
            }
            Kind::Bookshelf | Kind::MiscBucket => [true, false, true, false],
            Kind::EmeraldPouch | Kind::IngredientPouch => [false, false, true, false],
            Kind::LootChest | Kind::RewardChest | Kind::GenericContainer => {
                [true, false, false, false]
            }
            Kind::TradeMarket
            | Kind::ContentBook
            | Kind::GuildMenu
            | Kind::Cosmetic
            | Kind::Jukebox
            | Kind::HousingList => [true, false, false, true],
            Kind::Lobby
            | Kind::CharacterSelection
            | Kind::Compass
            | Kind::Trade
            | Kind::Blacksmith
            | Kind::Identifier
            | Kind::RankingRewards
            | Kind::PartyFinder
            | Kind::RaidStart
            | Kind::AbilityTree
            | Kind::Aspects
            | Kind::MasteryTomes
            | Kind::CraftingStation
            | Kind::ScrapMenu
            | Kind::MountFeeder
            | Kind::Store
            | Kind::Seaskipper => [false, false, false, true],
            Kind::PlayerInventory | Kind::NonContainer => [false; 4],
        };
        for kind in [
            Kind::AccountBank,
            Kind::CharacterBank,
            Kind::BlockBank,
            Kind::Bookshelf,
            Kind::MiscBucket,
            Kind::TradeMarket,
            Kind::LootChest,
            Kind::ContentBook,
            Kind::GuildBank,
            Kind::GuildMenu,
            Kind::Lobby,
            Kind::CharacterSelection,
            Kind::Compass,
            Kind::Trade,
            Kind::Blacksmith,
            Kind::Identifier,
            Kind::RewardChest,
            Kind::RankingRewards,
            Kind::PartyFinder,
            Kind::RaidStart,
            Kind::AbilityTree,
            Kind::Aspects,
            Kind::MasteryTomes,
            Kind::CraftingStation,
            Kind::ScrapMenu,
            Kind::EmeraldPouch,
            Kind::IngredientPouch,
            Kind::MountFeeder,
            Kind::Cosmetic,
            Kind::Store,
            Kind::Jukebox,
            Kind::HousingList,
            Kind::Seaskipper,
            Kind::PlayerInventory,
            Kind::GenericContainer,
            Kind::NonContainer,
        ] {
            let found = [
                kind.supports_search(),
                kind.is_bank(),
                kind.is_storage(),
                kind.is_menu(),
            ];
            assert_eq!(found, expected(kind), "{kind:?}");
            assert_eq!(kind.has_slots(), kind != Kind::NonContainer, "{kind:?}");
        }
    }
}
