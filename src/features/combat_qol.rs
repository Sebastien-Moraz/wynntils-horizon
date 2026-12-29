//! Combat quality of life: low-health and spell-cast vignettes, the health potion blocker, item
//! favorites with the valuables protection of reward chests, and a stopwatch.
//!
//! Times are milliseconds of a monotonic clock of the caller's choosing.

use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use mod_api::DrawContext;

use crate::core::items::{Rarity, WynnItem};
use crate::core::state::WynnState;
use crate::core::text_strip;
use crate::features::config_store;

pub const DEFAULT_LOW_HP_THRESHOLD: f32 = 0.25;
pub const DEFAULT_POTION_THRESHOLD: f32 = 0.95;

const PULSE_PERIOD_MS: u64 = 1_200;
const LOW_HP_MIN_ALPHA: f32 = 40.0;
const LOW_HP_MAX_ALPHA: f32 = 120.0;
const FLASH_MS: u64 = 350;
const FLASH_ALPHA: f32 = 90.0;

const LOW_HP_RGB: u32 = 0x00D0_1818;
const FLASH_OUTER_RGB: u32 = 0x00FF_C840;
const FLASH_INNER_RGB: u32 = 0x0040_E0FF;

/// The layers of an edge band; each one inward is fainter, which softens its edge.
const BANDS: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VignetteState {
    pub enabled: bool,
    /// The health ratio under which the red vignette shows.
    pub low_hp_threshold: f32,
    spell_flash_at: Option<u64>,
}

impl Default for VignetteState {
    fn default() -> Self {
        Self {
            enabled: true,
            low_hp_threshold: DEFAULT_LOW_HP_THRESHOLD,
            spell_flash_at: None,
        }
    }
}

impl VignetteState {
    pub fn trigger_spell_flash(&mut self, now_ms: u64) {
        self.spell_flash_at = Some(now_ms);
    }

    /// The flash's alpha, fading to nothing over [`FLASH_MS`]. Forgets a flash that is over.
    fn flash_alpha(&mut self, now_ms: u64) -> Option<f32> {
        let age = now_ms.saturating_sub(self.spell_flash_at?);
        if age >= FLASH_MS {
            self.spell_flash_at = None;
            return None;
        }
        Some(FLASH_ALPHA * (1.0 - age as f32 / FLASH_MS as f32))
    }
}

/// The low-health vignette's alpha, which goes smoothly from its minimum to its maximum and back.
fn pulse_alpha(now_ms: u64) -> f32 {
    let phase = (now_ms % PULSE_PERIOD_MS) as f32 / PULSE_PERIOD_MS as f32;
    let wave = 0.5 - 0.5 * (phase * TAU).cos();
    LOW_HP_MIN_ALPHA + (LOW_HP_MAX_ALPHA - LOW_HP_MIN_ALPHA) * wave
}

fn health_ratio(state: &WynnState) -> Option<f32> {
    let (current, max) = state.health()?;
    (max > 0).then_some(current as f32 / max as f32)
}

/// Draws the vignettes that are due over a screen of `width` by `height` GUI pixels.
pub fn draw_vignettes(
    g: &mut dyn DrawContext,
    width: i32,
    height: i32,
    state: &WynnState,
    now_ms: u64,
    vignette: &mut VignetteState,
) {
    let flash = vignette.flash_alpha(now_ms);
    if !vignette.enabled || width <= 0 || height <= 0 {
        return;
    }
    let size = [width as f32, height as f32];
    if health_ratio(state).is_some_and(|ratio| ratio < vignette.low_hp_threshold) {
        draw_edges(g, size, pulse_alpha(now_ms), [LOW_HP_RGB; 2]);
    }
    if let Some(alpha) = flash {
        draw_edges(g, size, alpha, [FLASH_OUTER_RGB, FLASH_INNER_RGB]);
    }
}

/// Fills concentric frames along the screen's borders, none overlapping another. The outer half
/// takes the first colour, the inner half the second.
fn draw_edges(g: &mut dyn DrawContext, [width, height]: [f32; 2], alpha: f32, rgb: [u32; 2]) {
    let step = (width.min(height) / 32.0).floor().max(1.0);
    for band in 0..BANDS {
        let inset = f32::from(band) * step;
        let [inner_width, inner_height] = [width - 2.0 * inset, height - 2.0 * inset];
        if inner_width <= 2.0 * step || inner_height <= 2.0 * step {
            break;
        }
        let strength = f32::from(BANDS - band) / f32::from(BANDS);
        let color = rgb[usize::from(band >= BANDS / 2)];
        let argb = (((alpha * strength).round() as u32) << 24) | color;
        let side_height = inner_height - 2.0 * step;
        g.fill([inset, inset, inner_width, step], argb);
        g.fill([inset, height - inset - step, inner_width, step], argb);
        g.fill([inset, inset + step, step, side_height], argb);
        g.fill(
            [width - inset - step, inset + step, step, side_height],
            argb,
        );
    }
}

/// An item name as it is compared and stored: without codes or glyphs, in lower case.
fn normalize(name: &str) -> String {
    text_strip::clean(name).to_lowercase()
}

/// Whether drinking `item_name` should be refused because health is at `threshold` or above. A
/// threshold of zero or less turns the blocker off; unknown health blocks nothing.
pub fn should_block_health_potion(item_name: &str, state: &WynnState, threshold: f32) -> bool {
    let name = normalize(item_name);
    // A stack of several uses is named `[+N ❤] Potions of Healing [2/3]`.
    let heals = name.contains("potion of healing") || name.contains("potions of healing");
    threshold > 0.0 && heals && health_ratio(state).is_some_and(|ratio| ratio >= threshold)
}

/// The player's favorite items, by normalized name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FavoritesStore {
    names: BTreeSet<String>,
}

impl FavoritesStore {
    /// Returns whether the name is a new favorite; an empty one never is.
    pub fn add(&mut self, name: &str) -> bool {
        let name = normalize(name);
        !name.is_empty() && self.names.insert(name)
    }

    /// Returns whether the name was a favorite.
    pub fn remove(&mut self, name: &str) -> bool {
        self.names.remove(&normalize(name))
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(&normalize(name))
    }

    /// The lines `/wynn fav list` answers with.
    pub fn format_favorites(&self) -> Vec<String> {
        if self.names.is_empty() {
            return vec!["No favorite items. Add one with /wynn fav add <name>.".into()];
        }
        std::iter::once(format!("Favorite items ({}):", self.names.len()))
            .chain(self.names.iter().map(|name| format!("- {name}")))
            .collect()
    }

    pub fn path() -> PathBuf {
        config_store::data_dir().join("favorites.toml")
    }

    /// The saved favorites, or none if there is no file or it can't be read.
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::path())
    }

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

    fn to_toml(&self) -> String {
        let mut out = String::from("# Wynntils Horizon favorite items\nfavorites = [\n");
        for name in &self.names {
            out.push_str("    \"");
            for c in name.chars() {
                match c {
                    '"' | '\\' => out.extend(['\\', c]),
                    c if c.is_control() => {
                        // Writing to a String can't fail.
                        let _ = write!(out, "\\u{:04X}", u32::from(c));
                    }
                    c => out.push(c),
                }
            }
            out.push_str("\",\n");
        }
        out.push_str("]\n");
        out
    }

    /// Reads the strings of the `favorites` array, and never fails: it stops at what it doesn't
    /// understand, keeping what it read before.
    fn from_toml(input: &str) -> Self {
        let mut store = Self::default();
        let mut lines = input.split_inclusive('\n');
        let mut offset = 0;
        let array = lines.find_map(|line| {
            let start = offset;
            offset += line.len();
            let value = line.trim_start().strip_prefix("favorites")?;
            value.trim_start().strip_prefix('=')?;
            input[start..]
                .split_once('=')?
                .1
                .trim_start()
                .strip_prefix('[')
        });
        let Some(array) = array else {
            return store;
        };
        let mut chars = array.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' | '\'' => match read_string(&mut chars, c) {
                    Some(name) => {
                        store.add(&name);
                    }
                    None => break,
                },
                '#' => {
                    chars.find(|&c| c == '\n');
                }
                c if c == ',' || c.is_whitespace() => {}
                _ => break,
            }
        }
        store
    }
}

/// The rest of a TOML string opened by `quote`, or `None` if it is malformed. Literal (`'`)
/// strings have no escapes.
fn read_string(chars: &mut std::str::Chars<'_>, quote: char) -> Option<String> {
    let mut out = String::new();
    loop {
        match chars.next()? {
            c if c == quote => return Some(out),
            '\n' => return None,
            '\\' if quote == '"' => out.push(match chars.next()? {
                c @ ('"' | '\\') => c,
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                }
                _ => return None,
            }),
            c => out.push(c),
        }
    }
}

/// Whether an item is worth protecting: Mythic, Fabled or a favorite.
pub fn is_valuable(item: &WynnItem, favorites: &FavoritesStore) -> bool {
    matches!(item.rarity, Rarity::Mythic | Rarity::Fabled) || favorites.contains(&item.name)
}

/// The names of the valuables still in an open reward chest, to warn before it closes.
pub fn chest_has_valuables(items: &[&WynnItem], favorites: &FavoritesStore) -> Vec<String> {
    items
        .iter()
        .filter(|item| is_valuable(item, favorites))
        .map(|item| item.name.clone())
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stopwatch {
    /// Time of the runs that were stopped.
    banked_ms: u64,
    started_at: Option<u64>,
}

impl Stopwatch {
    pub fn is_running(&self) -> bool {
        self.started_at.is_some()
    }

    /// Starts or resumes; a running stopwatch keeps going.
    pub fn start(&mut self, now_ms: u64) {
        self.started_at.get_or_insert(now_ms);
    }

    /// Pauses, keeping the elapsed time.
    pub fn stop(&mut self, now_ms: u64) {
        self.banked_ms = self.elapsed_ms(now_ms);
        self.started_at = None;
    }

    pub fn toggle(&mut self, now_ms: u64) {
        if self.is_running() {
            self.stop(now_ms);
        } else {
            self.start(now_ms);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn elapsed_ms(&self, now_ms: u64) -> u64 {
        let running = self.started_at.map_or(0, |at| now_ms.saturating_sub(at));
        self.banked_ms.saturating_add(running)
    }

    /// The elapsed time as `01:23.4`, or `1:01:23.4` from an hour on.
    pub fn format_elapsed(&self, now_ms: u64) -> String {
        let tenths = self.elapsed_ms(now_ms) / 100;
        let (seconds, tenth) = (tenths / 10, tenths % 10);
        let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}.{tenth}")
        } else {
            format!("{minutes:02}:{seconds:02}.{tenth}")
        }
    }
}

#[cfg(test)]
mod tests {
    use mod_api::GuiClipRefusal;

    use super::*;
    use crate::core::items;
    use crate::core::state::Connection;

    /// Keeps the fills.
    #[derive(Default)]
    struct Recorder(Vec<([f32; 4], u32)>);

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            [480.0, 270.0]
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.0.push((rect, argb));
        }
        fn text_scaled(&mut self, _: &str, _: [f32; 2], _: u32, _: bool, _: f32) {}
        fn text_width(&self, _: &str) -> f32 {
            0.0
        }
        fn push_clip(&mut self, _: [f32; 4]) -> Result<(), GuiClipRefusal> {
            Ok(())
        }
        fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
            Ok(())
        }
    }

    fn with_health(current: u32, max: u32) -> WynnState {
        let mut state = WynnState::default();
        state.set_connection(Connection::Wynncraft("play.wynncraft.com".into()));
        state.update_action_bar(Some(&format!("❤ {current}/{max}")));
        assert_eq!(state.health(), Some((current, max)));
        state
    }

    fn drawn(state: &WynnState, now_ms: u64, vignette: &mut VignetteState) -> Recorder {
        let mut recorder = Recorder::default();
        draw_vignettes(&mut recorder, 480, 270, state, now_ms, vignette);
        recorder
    }

    fn item(name: &str, rarity: Rarity) -> WynnItem {
        let lore = [format!("{} Wand", rarity.name()), "Combat Level 99".into()];
        let item = items::parse(name, &lore).unwrap();
        assert_eq!(item.rarity, rarity);
        item
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_favorites_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn pulse_goes_smoothly_between_its_bounds() {
        assert_eq!(pulse_alpha(0), LOW_HP_MIN_ALPHA);
        assert_eq!(pulse_alpha(PULSE_PERIOD_MS / 2), LOW_HP_MAX_ALPHA);
        assert_eq!(pulse_alpha(PULSE_PERIOD_MS), LOW_HP_MIN_ALPHA);
        assert!((pulse_alpha(PULSE_PERIOD_MS / 4) - 80.0).abs() < 0.01);
        for now in (0..PULSE_PERIOD_MS).step_by(10) {
            assert!((pulse_alpha(now + 10) - pulse_alpha(now)).abs() < 3.0);
        }
    }

    #[test]
    fn low_health_vignette_shows_only_under_the_threshold() {
        let mut vignette = VignetteState::default();
        assert!(drawn(&with_health(25, 100), 0, &mut vignette).0.is_empty());
        assert!(drawn(&WynnState::default(), 0, &mut vignette).0.is_empty());

        let low = with_health(24, 100);
        let fills = drawn(&low, 600, &mut vignette).0;
        assert_eq!(fills.len(), 16);
        assert_eq!(fills[0].1, 0x78D0_1818);
        for (i, &([x, y, w, h], _)) in fills.iter().enumerate() {
            assert!(x >= 0.0 && y >= 0.0 && x + w <= 480.0 && y + h <= 270.0);
            for &([ox, oy, ow, oh], _) in &fills[i + 1..] {
                assert!(x + w <= ox || ox + ow <= x || y + h <= oy || oy + oh <= y);
            }
        }

        vignette.enabled = false;
        assert!(drawn(&low, 600, &mut vignette).0.is_empty());
    }

    #[test]
    fn spell_flash_fades_out() {
        let state = with_health(100, 100);
        let mut vignette = VignetteState::default();
        vignette.trigger_spell_flash(1_000);
        let first = drawn(&state, 1_000, &mut vignette).0;
        assert_eq!(first[0].1, 0x5AFF_C840);
        assert_eq!(first[first.len() - 1].1 & 0x00FF_FFFF, FLASH_INNER_RGB);
        let later = drawn(&state, 1_300, &mut vignette).0;
        assert!(later[0].1 >> 24 < first[0].1 >> 24);
        assert!(drawn(&state, 1_350, &mut vignette).0.is_empty());
        assert_eq!(vignette.spell_flash_at, None);
    }

    #[test]
    fn healing_potions_are_blocked_near_full_health() {
        let name = "§cPotion of Healing §7[2/3]";
        let block = |current, threshold| {
            should_block_health_potion(name, &with_health(current, 100), threshold)
        };
        assert!(block(100, DEFAULT_POTION_THRESHOLD));
        assert!(block(95, DEFAULT_POTION_THRESHOLD));
        assert!(!block(94, DEFAULT_POTION_THRESHOLD));
        assert!(!block(100, 0.0));
        assert!(should_block_health_potion(
            "§c[+75 ❤] §dPotions of Healing §4[2/3]",
            &with_health(100, 100),
            DEFAULT_POTION_THRESHOLD
        ));
        assert!(!should_block_health_potion(
            "Potion of Mana",
            &with_health(100, 100),
            DEFAULT_POTION_THRESHOLD
        ));
        assert!(!should_block_health_potion(
            name,
            &WynnState::default(),
            DEFAULT_POTION_THRESHOLD
        ));
    }

    #[test]
    fn favorites_ignore_case_and_codes() {
        let mut favorites = FavoritesStore::default();
        assert!(favorites.add("§5Warp"));
        assert!(!favorites.add("  WARP "));
        assert!(!favorites.add("§c"));
        assert!(favorites.contains("warp"));
        assert_eq!(
            favorites.format_favorites(),
            ["Favorite items (1):", "- warp"]
        );
        assert!(favorites.remove("Warp"));
        assert!(!favorites.remove("Warp"));
        assert_eq!(favorites.format_favorites().len(), 1);
    }

    #[test]
    fn favorites_round_trip_through_their_file() {
        let dir = test_dir("round_trip");
        let path = dir.join("nested").join("favorites.toml");
        assert_eq!(FavoritesStore::load_from(&path), FavoritesStore::default());

        let mut favorites = FavoritesStore::default();
        for name in [
            "Warp",
            "A \"quoted\" \\ name, [x] # not a comment",
            "Épée\u{1}",
        ] {
            assert!(favorites.add(name));
        }
        favorites.save_to(&path).unwrap();
        assert_eq!(FavoritesStore::load_from(&path), favorites);

        FavoritesStore::default().save_to(&path).unwrap();
        assert_eq!(FavoritesStore::load_from(&path), FavoritesStore::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hand_written_favorites_are_read() {
        let read =
            FavoritesStore::from_toml("# mine\r\nfavorites = ['Warp', # \"no\"\r\n  \"Idol\"]\r\n");
        assert_eq!(read.names.iter().collect::<Vec<_>>(), ["idol", "warp"]);
        for bad in ["", "favorites = 3", "favorites = [\"open", "[x]\ny = ['a']"] {
            assert_eq!(FavoritesStore::from_toml(bad), FavoritesStore::default());
        }
    }

    #[test]
    fn chest_valuables_are_mythics_fableds_and_favorites() {
        let mythic = item("§5Warp", Rarity::Mythic);
        let fabled = item("§cIdol", Rarity::Fabled);
        let rare = item("§dTwig", Rarity::Rare);
        let kept = item("§bKeeper", Rarity::Legendary);
        let mut favorites = FavoritesStore::default();
        favorites.add("keeper");

        assert!(!is_valuable(&rare, &favorites));
        assert_eq!(
            chest_has_valuables(&[&mythic, &rare, &fabled, &kept], &favorites),
            ["Warp", "Idol", "Keeper"]
        );
        assert!(chest_has_valuables(&[&rare], &favorites).is_empty());
    }

    #[test]
    fn stopwatch_starts_pauses_resumes_and_resets() {
        let mut watch = Stopwatch::default();
        assert_eq!(watch.elapsed_ms(5_000), 0);
        watch.start(1_000);
        watch.start(2_000);
        assert_eq!(watch.elapsed_ms(3_000), 2_000);
        watch.stop(3_000);
        watch.stop(4_000);
        assert_eq!(watch.elapsed_ms(9_000), 2_000);
        watch.toggle(10_000);
        assert!(watch.is_running());
        assert_eq!(watch.elapsed_ms(11_500), 3_500);
        watch.toggle(11_500);
        assert!(!watch.is_running());
        assert_eq!(watch.elapsed_ms(20_000), 3_500);
        watch.reset();
        assert_eq!(watch, Stopwatch::default());
    }

    #[test]
    fn stopwatch_formats_tenths_minutes_and_hours() {
        let at = |ms| {
            let mut watch = Stopwatch::default();
            watch.start(0);
            watch.format_elapsed(ms)
        };
        assert_eq!(at(0), "00:00.0");
        assert_eq!(at(83_499), "01:23.4");
        assert_eq!(at(3_683_400), "1:01:23.4");
    }
}
