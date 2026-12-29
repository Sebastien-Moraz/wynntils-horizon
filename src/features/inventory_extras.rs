//! Inventory and bank extras: the Emerald Pouch's fill bar, the durability and charges overlay,
//! custom names for bank pages, and finding the page buttons of paginated containers.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use mod_api::DrawContext;

use crate::core::containers::ContainerKind;
use crate::core::emeralds::{self, EmeraldAmount};
use crate::core::text_strip::clean;
use crate::features::config_store;

/// A slot's icon is this many GUI pixels square.
const SLOT: f32 = 16.0;
const BAR_HEIGHT: f32 = 2.0;
const BAR_TRACK: u32 = 0xC000_0000;

const BANNER_HEIGHT: f32 = 12.0;
const BANNER_BACKGROUND: u32 = 0xD010_1010;
const BANNER_TEXT: u32 = 0xFFFF_FFFF;
/// Between the banner and the panel above it.
const BANNER_MARGIN: f32 = 2.0;

const BANK_PAGES_FILE: &str = "bank_pages.toml";

/// What a pouch of `tier` holds at most, in emeralds; 0 outside tiers 1 to 10.
pub fn pouch_capacity(tier: u8) -> u64 {
    emeralds::pouch_capacity(tier).map_or(0, |EmeraldAmount(capacity)| capacity)
}

/// How full a pouch of `tier` is, from 0 to 1; 0 for an unknown tier.
pub fn pouch_fill_ratio(tier: u8, emeralds: u64) -> f32 {
    match pouch_capacity(tier) {
        0 => 0.0,
        capacity => (emeralds as f64 / capacity as f64).min(1.0) as f32,
    }
}

/// The filled part of a slot's bar, in whole pixels. Anything above nothing shows.
fn bar_width(ratio: f32) -> f32 {
    if ratio > 0.0 {
        (SLOT * ratio.min(1.0)).round().max(1.0)
    } else {
        0.0
    }
}

/// A bar along the bottom of the slot at `(slot_x, slot_y)`, filled to `ratio`.
pub fn draw_slot_bar(g: &mut dyn DrawContext, slot_x: i32, slot_y: i32, ratio: f32, color: u32) {
    let (x, y) = (slot_x as f32, slot_y as f32 + SLOT - BAR_HEIGHT);
    g.fill([x, y, SLOT, BAR_HEIGHT], BAR_TRACK);
    let width = bar_width(ratio);
    if width > 0.0 {
        g.fill([x, y, width, BAR_HEIGHT], color);
    }
}

/// The current and maximum durability or charges of the first lore line that gives them:
/// `Durability 163/194`, `[174/190 Durability]` or `2/3 Charges`.
pub fn parse_durability_or_charges(lore_lines: &[String]) -> Option<(u32, u32)> {
    lore_lines.iter().find_map(|line| parse_gauge(&clean(line)))
}

fn parse_gauge(line: &str) -> Option<(u32, u32)> {
    let fraction = line.strip_prefix("Durability ").or_else(|| {
        let line = line.strip_suffix(']').unwrap_or(line);
        let before = line
            .strip_suffix(" Durability")
            .or_else(|| line.strip_suffix(" Charges"))?;
        before.rsplit([' ', '[']).next()
    })?;
    let (current, max) = fraction.split_once('/')?;
    let max = max.parse().ok().filter(|&max| max > 0)?;
    Some((current.parse().ok()?, max))
}

/// Opaque red when empty, through yellow at half, to green when full.
pub fn durability_color(ratio: f32) -> u32 {
    let ratio = if ratio.is_nan() {
        0.0
    } else {
        ratio.clamp(0.0, 1.0)
    };
    let channel = |part: f32| (part.min(1.0) * 255.0).round() as u32;
    let red = channel(2.0 * (1.0 - ratio));
    let green = channel(2.0 * ratio);
    0xFF00_0000 | red << 16 | green << 8
}

/// The personal storages whose pages can be named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BankKind {
    Account,
    Character,
    Block,
    Bookshelf,
    Misc,
}

impl BankKind {
    const ALL: [Self; 5] = [
        Self::Account,
        Self::Character,
        Self::Block,
        Self::Bookshelf,
        Self::Misc,
    ];

    /// The storage a container shows, if its pages can be named.
    pub fn of(container: ContainerKind) -> Option<Self> {
        Some(match container {
            ContainerKind::AccountBank => Self::Account,
            ContainerKind::CharacterBank => Self::Character,
            ContainerKind::BlockBank => Self::Block,
            ContainerKind::Bookshelf => Self::Bookshelf,
            ContainerKind::MiscBucket => Self::Misc,
            _ => return None,
        })
    }

    /// The name of its table in the file.
    fn key(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Character => "character",
            Self::Block => "block",
            Self::Bookshelf => "bookshelf",
            Self::Misc => "misc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Account => "Account",
            Self::Character => "Character",
            Self::Block => "Block",
            Self::Bookshelf => "Bookshelf",
            Self::Misc => "Misc",
        }
    }
}

/// The player's names for their bank pages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BankPageStore {
    names: BTreeMap<(BankKind, u16), String>,
}

impl BankPageStore {
    /// The file of the user's configuration directory that keeps the names.
    pub fn path() -> PathBuf {
        config_store::data_dir().join(BANK_PAGES_FILE)
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::path())
    }

    /// The saved names, or none if there is no file or it can't be read.
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map_or_else(|_| Self::default(), |toml| Self::from_toml(&toml))
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_toml())
    }

    /// Names a page, without the surrounding whitespace. A blank name removes the page's.
    pub fn set_name(&mut self, kind: BankKind, page: u16, name: &str) {
        match name.trim() {
            "" => {
                self.names.remove(&(kind, page));
            }
            name => {
                self.names.insert((kind, page), name.to_owned());
            }
        }
    }

    pub fn get_name(&self, kind: BankKind, page: u16) -> Option<&str> {
        self.names.get(&(kind, page)).map(String::as_str)
    }

    /// Returns the name the page had.
    pub fn remove_name(&mut self, kind: BankKind, page: u16) -> Option<String> {
        self.names.remove(&(kind, page))
    }

    /// One line per named page, by storage then page.
    pub fn format_list(&self) -> Vec<String> {
        self.names
            .iter()
            .map(|(&(kind, page), name)| format!("{} page {page}: {name}", kind.label()))
            .collect()
    }

    fn to_toml(&self) -> String {
        let mut out = String::new();
        let mut table = None;
        for (&(kind, page), name) in &self.names {
            // Writing to a `String` can't fail.
            if table != Some(kind) {
                table = Some(kind);
                let _ = writeln!(out, "[{}]", kind.key());
            }
            let _ = writeln!(out, "{page} = {}", quote(name));
        }
        out
    }

    /// Reads what [`Self::to_toml`] writes; unknown or malformed lines are skipped.
    fn from_toml(input: &str) -> Self {
        let mut store = Self::default();
        let mut table = None;
        for line in input.trim_start_matches('\u{FEFF}').lines().map(str::trim) {
            if let Some(header) = line.strip_prefix('[') {
                let key = header.split(']').next();
                table = BankKind::ALL
                    .into_iter()
                    .find(|kind| key == Some(kind.key()));
                continue;
            }
            let (Some(kind), Some((page, value))) = (table, line.split_once('=')) else {
                continue;
            };
            if let (Ok(page), Some(name)) = (page.trim().parse(), unquote(value.trim())) {
                store.set_name(kind, page, &name);
            }
        }
        store
    }
}

/// A TOML basic string.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Reads a string written by [`quote`], possibly followed by a comment.
fn unquote(value: &str) -> Option<String> {
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => out.push(match chars.next()? {
                c @ ('"' | '\\') => c,
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                }
                _ => return None,
            }),
            c => out.push(c),
        }
    }
    let rest = chars.as_str().trim_start();
    (rest.is_empty() || rest.starts_with('#')).then_some(out)
}

fn banner_label(page: u16, custom_name: Option<&str>) -> String {
    match custom_name {
        Some(name) => format!("{name} (Page {page})"),
        None => format!("Page {page}"),
    }
}

/// Where the banner of a container goes, as `[x, y, width]`: under its panel, as the search bar is
/// above it, or over the panel's bottom edge in a window too low for both.
pub fn banner_place([x, y, width, height]: [f32; 4], window: [f32; 2]) -> [i32; 3] {
    let top = (y + height + BANNER_MARGIN).min(window[1] - BANNER_HEIGHT);
    [x as i32, top.max(0.0) as i32, width as i32]
}

/// A strip `width` pixels wide with the page's number and name in its middle.
pub fn draw_page_banner(
    g: &mut dyn DrawContext,
    x: i32,
    y: i32,
    width: i32,
    page: u16,
    custom_name: Option<&str>,
) {
    let (x, y, width) = (x as f32, y as f32, width as f32);
    g.fill([x, y, width, BANNER_HEIGHT], BANNER_BACKGROUND);
    let label = banner_label(page, custom_name);
    let left = x + ((width - g.text_width(&label)) / 2.0).max(0.0).floor();
    g.text(&label, [left, y + 2.0], BANNER_TEXT, true);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNavDirection {
    Previous,
    Next,
}

/// The slot of the page button for `dir`, among `(slot, item name)` pairs.
pub fn detect_page_button_slot(slots: &[(usize, &str)], dir: PageNavDirection) -> Option<usize> {
    slots
        .iter()
        .find(|(_, name)| is_page_button(&clean(name), dir))
        .map(|&(slot, _)| slot)
}

/// The page a personal storage shows, from its `Page 2 >>>>>` buttons, which name the pages next to
/// it. `None` without such a button.
pub fn shown_page(slots: &[(usize, &str)]) -> Option<u16> {
    let target = |dir| {
        let slot = detect_page_button_slot(slots, dir)?;
        let (_, name) = slots.iter().find(|&&(at, _)| at == slot)?;
        let name = clean(name);
        let (number, _) = name.strip_prefix("Page ")?.split_once(' ')?;
        number.parse::<u16>().ok()
    };
    target(PageNavDirection::Next)
        .and_then(|next| next.checked_sub(1))
        .or_else(|| target(PageNavDirection::Previous)?.checked_add(1))
        .filter(|&page| page > 0)
}

/// Whether a cleaned item name is a page button's: `Next Page` on the trade market and guild bank,
/// `Scroll Down` in the content book, and `Page 2 >>>>>` in personal storages (`<` going back).
fn is_page_button(name: &str, dir: PageNavDirection) -> bool {
    let (page, scroll, arrow) = match dir {
        PageNavDirection::Previous => ("Previous Page", "Scroll Up", '<'),
        PageNavDirection::Next => ("Next Page", "Scroll Down", '>'),
    };
    if name == page || name == scroll {
        return true;
    }
    name.strip_prefix("Page ")
        .and_then(|rest| rest.split_once(' '))
        .is_some_and(|(number, arrows)| {
            number.parse::<u16>().is_ok()
                && !arrows.is_empty()
                && arrows.chars().all(|c| c == arrow)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_buttons_tell_the_page_shown() {
        let next = (52, "§f§lPage 4§a >§2>§a>§2>§a>");
        let previous = (51, "§f§lPage 2§a <§2<§a<§2<§a<");
        assert_eq!(shown_page(&[(0, "Warp"), previous, next]), Some(3));
        assert_eq!(shown_page(&[previous]), Some(3));
        assert_eq!(shown_page(&[next]), Some(3));
        // Neither a page before the first, nor buttons without a number.
        assert_eq!(shown_page(&[(52, "Page 1 >>>>>")]), None);
        assert_eq!(shown_page(&[(52, "Next Page")]), None);
        assert_eq!(shown_page(&[]), None);
    }

    #[test]
    fn the_banner_stays_in_the_window() {
        let roomy = banner_place([132.0, 60.0, 176.0, 166.0], [440.0, 300.0]);
        assert_eq!(roomy, [132, 228, 176]);
        let low = banner_place([125.0, 9.0, 176.0, 222.0], [426.0, 240.0]);
        assert_eq!(low, [125, 228, 176]);
    }

    #[test]
    fn only_personal_storages_have_named_pages() {
        assert_eq!(
            BankKind::of(ContainerKind::MiscBucket),
            Some(BankKind::Misc)
        );
        assert_eq!(BankKind::of(ContainerKind::GuildBank), None);
    }

    fn gauge(line: &str) -> Option<(u32, u32)> {
        parse_durability_or_charges(&[line.to_owned()])
    }

    #[test]
    fn pouch_capacities_follow_the_tiers() {
        let expected = [
            576, 1_728, 3_456, 36_864, 110_592, 221_184, 262_144, 524_288, 786_432, 1_048_576,
        ];
        assert_eq!(
            std::array::from_fn::<_, 10, _>(|i| pouch_capacity(i as u8 + 1)),
            expected
        );
        assert_eq!(pouch_capacity(0), 0);
        assert_eq!(pouch_capacity(11), 0);
    }

    #[test]
    fn pouch_fill_ratio_is_clamped() {
        assert_eq!(pouch_fill_ratio(1, 0), 0.0);
        assert_eq!(pouch_fill_ratio(1, 288), 0.5);
        assert_eq!(pouch_fill_ratio(1, u64::MAX), 1.0);
        assert_eq!(pouch_fill_ratio(0, 100), 0.0);
    }

    #[test]
    fn a_bar_shows_anything_above_empty() {
        assert_eq!(bar_width(0.0), 0.0);
        assert_eq!(bar_width(0.001), 1.0);
        assert_eq!(bar_width(0.5), 8.0);
        assert_eq!(bar_width(2.0), SLOT);
        assert_eq!(bar_width(f32::NAN), 0.0);
    }

    #[test]
    fn durability_and_charges_are_read_from_lore() {
        let live = "§8\u{E023}\u{CFFF7}§#aed4d4ff\u{E01B}§7 Durability 163/194";
        assert_eq!(gauge(live), Some((163, 194)));
        assert_eq!(
            gauge("§3Crafted Spear§8 [174/190 Durability]"),
            Some((174, 190))
        );
        assert_eq!(gauge("§73/3 Charges"), Some((3, 3)));
        assert_eq!(gauge("§8[1/10 Charges]"), Some((1, 10)));

        for line in [
            "§7Durability is low",
            "3 Charges",
            "0/0 Charges",
            "[0/2] Powder Slots",
        ] {
            assert_eq!(gauge(line), None, "{line}");
        }
        let lore = ["§7Teleport Scroll".to_owned(), "§72/3 Charges".to_owned()];
        assert_eq!(parse_durability_or_charges(&lore), Some((2, 3)));
    }

    #[test]
    fn durability_goes_from_red_to_green() {
        assert_eq!(durability_color(0.0), 0xFFFF_0000);
        assert_eq!(durability_color(0.5), 0xFFFF_FF00);
        assert_eq!(durability_color(1.0), 0xFF00_FF00);
        assert_eq!(durability_color(-1.0), durability_color(0.0));
        assert_eq!(durability_color(f32::NAN), durability_color(0.0));
    }

    #[test]
    fn bank_page_names_are_set_listed_and_removed() {
        let mut store = BankPageStore::default();
        store.set_name(BankKind::Misc, 1, "Junk");
        store.set_name(BankKind::Account, 2, "  Gear  ");
        assert_eq!(store.get_name(BankKind::Account, 2), Some("Gear"));
        assert_eq!(store.get_name(BankKind::Character, 2), None);
        assert_eq!(
            store.format_list(),
            ["Account page 2: Gear", "Misc page 1: Junk"]
        );
        assert_eq!(
            store.remove_name(BankKind::Misc, 1),
            Some("Junk".to_owned())
        );
        store.set_name(BankKind::Account, 2, " ");
        assert_eq!(store, BankPageStore::default());
        assert_eq!(banner_label(2, Some("Gear")), "Gear (Page 2)");
        assert_eq!(banner_label(2, None), "Page 2");
    }

    #[test]
    fn bank_page_names_round_trip_through_the_file() {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_bank_pages_{}",
            std::process::id()
        ));
        let path = dir.join("nested").join(BANK_PAGES_FILE);
        assert_eq!(BankPageStore::load_from(&path), BankPageStore::default());

        let mut store = BankPageStore::default();
        for (page, kind) in (1..).zip(BankKind::ALL) {
            store.set_name(kind, page, "a \"b\" \\ # = [c]\té");
        }
        store.set_name(BankKind::Account, u16::MAX, "last");
        store.save_to(&path).unwrap();
        assert_eq!(BankPageStore::load_from(&path), store);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let store = BankPageStore::from_toml(
            "1 = \"no table\"\n[other]\n1 = \"x\"\n[account] # mine\nx = \"y\"\n2 = bare\n3 = \"ok\" # note\n",
        );
        assert_eq!(store.format_list(), ["Account page 3: ok"]);
    }

    #[test]
    fn page_buttons_are_found_by_name() {
        use PageNavDirection::{Next, Previous};

        for (previous, next) in [
            ("§7Previous Page", "§7Next Page"),
            ("§a§lPrevious Page", "§a§lNext Page"),
            ("Scroll Up", "Scroll Down"),
            ("§f§lPage 1§a <§2<§a<§2<§a<", "§f§lPage 3§a >§2>§a>§2>§a>"),
        ] {
            let slots = [(4, "§fPage of Legends"), (51, previous), (52, next)];
            assert_eq!(detect_page_button_slot(&slots, Previous), Some(51));
            assert_eq!(detect_page_button_slot(&slots, Next), Some(52));
        }
        assert_eq!(detect_page_button_slot(&[(0, "Page 2")], Next), None);
        assert_eq!(detect_page_button_slot(&[], Previous), None);
    }
}
