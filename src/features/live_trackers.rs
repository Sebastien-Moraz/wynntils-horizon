//! Feeds what happens in game into the trackers: chests and Mythics, combat, the last death and
//! the profile of the character's class.
//!
//! Every `now_ms` is from one monotonic origin, as [`CombatTracker`] requires.

// Nothing calls this module until `lib.rs` wires it in.
#![allow(dead_code)]

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::chest_tracker::{ChestStats, ChestTier};
use crate::core::combat::CombatTracker;
use crate::core::containers::ContainerKind;
use crate::core::profiles::{ProfileStore, WynnClass as CharacterClass};
use crate::core::styled_text::StyledText;
use crate::core::text_strip::{clean, strip_codes};
use crate::core::waypoints::{Waypoint, WaypointKind};
use crate::features::config_store;

const CHEST_FILE: &str = "chest_stats.toml";

/// The title of the lootrun reward chest, drawn by the resource pack.
const LOOTRUN_REWARD_TITLE: &str = "\u{CFFF2}\u{E00A}";

/// A chest seen again within this time of the last sight of it is still the same opening.
const SAME_CHEST_MS: u64 = 1_500;

/// One event reported by two sources within this time is counted once.
const SAME_EVENT_MS: u64 = 1_000;

/// The same Mythic announced again within this time is one find.
const SAME_MYTHIC_MS: u64 = 5_000;

/// The chat line and the vitals of one death are at most this far apart.
const SAME_DEATH_MS: u64 = 10_000;

/// The colour of a star that a loot chest's tier doesn't reach.
const UNLIT_STAR_COLOR: u32 = 0x55_5555;

/// What a chat line meant for the trackers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatTrackerEffect {
    pub died: bool,
    /// Where the player died, unless the vitals have already reported this death.
    pub death_waypoint: Option<Waypoint>,
    /// The Mythic that was recorded.
    pub mythic: Option<String>,
    pub kill: bool,
    pub damage: Option<u64>,
    pub healing: Option<u64>,
    /// Why a find couldn't be saved.
    pub save_error: Option<String>,
}

/// Which of two sources reported an event, to count it once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    First,
    Second,
}

/// The last event counted that the other source may report too.
#[derive(Clone, Copy, Debug)]
struct Unpaired {
    source: Source,
    amount: u64,
    time_ms: u64,
}

/// Whether this report is the other source's echo of an event already counted.
fn is_echo(last: &mut Option<Unpaired>, source: Source, amount: u64, now_ms: u64) -> bool {
    let echo = last.is_some_and(|last| {
        last.source != source
            && last.amount == amount
            && now_ms.saturating_sub(last.time_ms) < SAME_EVENT_MS
    });
    *last = (!echo).then_some(Unpaired {
        source,
        amount,
        time_ms: now_ms,
    });
    echo
}

#[derive(Debug)]
pub struct LiveTrackers {
    pub chests: ChestStats,
    pub combat: CombatTracker,
    chests_path: PathBuf,
    /// Set when the saved file exists but can't be read, so that it isn't overwritten.
    unreadable: bool,
    /// The chest on screen and when it was last seen.
    open_chest: Option<(ChestTier, u64)>,
    last_mythic: Option<(String, u64)>,
    /// From the chat's two kill lines: "You killed" and the XP gained.
    last_kill: Option<Unpaired>,
    /// From the chat and the vitals.
    last_heal: Option<Unpaired>,
    health: Option<(u32, u32)>,
    /// Where the player last was while alive.
    alive_pos: Option<[f64; 3]>,
    last_death_ms: Option<u64>,
}

impl LiveTrackers {
    /// The trackers, with the chests saved in the mod's directory.
    pub fn load() -> Self {
        Self::load_from(config_store::data_dir().join(CHEST_FILE))
    }

    fn load_from(chests_path: PathBuf) -> Self {
        let (chests, unreadable) = match std::fs::read_to_string(&chests_path) {
            Ok(toml) => (ChestStats::from_toml(&toml), false),
            Err(error) => (
                ChestStats::default(),
                error.kind() != io::ErrorKind::NotFound,
            ),
        };
        Self {
            chests,
            combat: CombatTracker::default(),
            chests_path,
            unreadable,
            open_chest: None,
            last_mythic: None,
            last_kill: None,
            last_heal: None,
            health: None,
            alive_pos: None,
            last_death_ms: None,
        }
    }

    pub fn save_chests(&self) -> io::Result<()> {
        if self.unreadable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the saved chest statistics can't be read, so they are left as they are",
            ));
        }
        write_replacing(&self.chests_path, &self.chests.to_toml())
    }

    /// Counts a loot or lootrun reward chest once per opening, and saves. Call it while a
    /// container is open, and with any other kind when it closes.
    ///
    /// A loot chest's tier is in the colours of its stars: `title_plain` must keep its `§` codes,
    /// or every chest reads as the number of stars written. With a styled title at hand, use
    /// [`Self::on_styled_container_open`].
    pub fn on_container_open(
        &mut self,
        title_plain: &str,
        kind: ContainerKind,
        now_ms: u64,
    ) -> Option<String> {
        self.on_styled_container_open(&StyledText::from_legacy(title_plain), kind, now_ms)
    }

    pub fn on_styled_container_open(
        &mut self,
        title: &StyledText,
        kind: ContainerKind,
        now_ms: u64,
    ) -> Option<String> {
        let Some(tier) = chest_tier(title, kind) else {
            self.open_chest = None;
            return None;
        };
        let same = self.open_chest.is_some_and(|(open, seen_ms)| {
            open == tier && now_ms.saturating_sub(seen_ms) < SAME_CHEST_MS
        });
        self.open_chest = Some((tier, now_ms));
        if same {
            return None;
        }
        self.chests.record_chest(tier);
        Some(match self.save_chests() {
            Ok(()) => format!(
                "Chest #{}, {} since the last Mythic",
                self.chests.total_chests(),
                self.chests.dry_streak()
            ),
            Err(error) => format!("Chest counted but not saved: {error}"),
        })
    }

    /// Reads a line of chat for Mythic finds, kills, damage, healing and deaths.
    pub fn on_chat_line(&mut self, plain: &str, now_ms: u64) -> ChatTrackerEffect {
        let mut effect = ChatTrackerEffect::default();
        let line = clean(plain);
        // Only the start of a line is matched: a player's message starts with their name.
        let lower = line.to_ascii_lowercase();
        let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| lower.starts_with(prefix));

        if starts(&["you have died", "you died"]) {
            effect.died = true;
            effect.death_waypoint = self.death(self.alive_pos, now_ms);
        } else if let Some(name) = mythic_name(&line) {
            let repeated = self.last_mythic.as_ref().is_some_and(|(last, time_ms)| {
                *last == name && now_ms.saturating_sub(*time_ms) < SAME_MYTHIC_MS
            });
            self.last_mythic = Some((name.clone(), now_ms));
            if !repeated {
                let timestamp_s = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs());
                self.chests.record_mythic(&name, timestamp_s);
                effect.save_error = self.save_chests().err().map(|error| error.to_string());
                effect.mythic = Some(name);
            }
        } else if starts(&["you killed ", "you have slain "]) {
            effect.kill = self.kill(Source::First, now_ms);
        } else if is_combat_xp(&lower) {
            effect.kill = self.kill(Source::Second, now_ms);
        } else if let Some(amount) = damage_dealt(&lower) {
            self.combat.record_damage(amount, now_ms);
            effect.damage = Some(amount);
        } else if let Some(amount) = health_gained(&lower)
            && !is_echo(&mut self.last_heal, Source::First, amount, now_ms)
        {
            self.combat.record_healing(amount, now_ms);
            effect.healing = Some(amount);
        }
        effect
    }

    /// Takes the current and maximum health and the position. Health gained counts as healing,
    /// and reaching zero returns the death's waypoint.
    pub fn on_tick_vitals(
        &mut self,
        health: Option<(u32, u32)>,
        pos: Option<[f64; 3]>,
        now_ms: u64,
    ) -> Option<Waypoint> {
        let pos = pos.filter(|pos| pos.iter().all(|c| c.is_finite()));
        let previous = self.health;
        if let Some(health) = health {
            self.health = Some(health);
        }
        let dead = self.health.is_some_and(|(current, _)| current == 0);
        if !dead && pos.is_some() {
            self.alive_pos = pos;
        }

        let (Some((before, max_before)), Some((current, max))) = (previous, health) else {
            return None;
        };
        if before == 0 {
            return None;
        }
        if current == 0 {
            return self.death(self.alive_pos.or(pos), now_ms);
        }
        // A new maximum (gear, level, character) moves the health without any healing.
        if current > before && max == max_before {
            let amount = u64::from(current - before);
            if !is_echo(&mut self.last_heal, Source::Second, amount, now_ms) {
                self.combat.record_healing(amount, now_ms);
            }
        }
        None
    }

    /// The saved profile named after the class, if it isn't the active one already.
    pub fn matching_profile_for_class(
        profiles: &ProfileStore,
        class: Option<CharacterClass>,
        current_profile: Option<&str>,
    ) -> Option<String> {
        profiles
            .auto_select(None, class)
            .filter(|&name| Some(name) != current_profile)
            .map(str::to_owned)
    }

    fn kill(&mut self, source: Source, now_ms: u64) -> bool {
        let counted = !is_echo(&mut self.last_kill, source, 1, now_ms);
        if counted {
            self.combat.record_kill(now_ms);
        }
        counted
    }

    /// The waypoint of a death at `pos`, unless it has one already.
    fn death(&mut self, pos: Option<[f64; 3]>, now_ms: u64) -> Option<Waypoint> {
        if self
            .last_death_ms
            .is_some_and(|last| now_ms.saturating_sub(last) < SAME_DEATH_MS)
        {
            return None;
        }
        let [x, y, z] = pos?.map(|c| c.floor() as i32);
        self.last_death_ms = Some(now_ms);
        Some(Waypoint::new("Last Death", x, y, z, WaypointKind::Death))
    }
}

/// Writes through a temporary file, so that a crash doesn't leave half of the history.
fn write_replacing(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("toml.tmp");
    std::fs::write(&temporary, contents)?;
    std::fs::rename(temporary, path)
}

/// The tier of the chest this container is, if it is one that counts.
fn chest_tier(title: &StyledText, kind: ContainerKind) -> Option<ChestTier> {
    let plain = strip_codes(&title.plain());
    match kind {
        ContainerKind::LootChest => {
            let lit = title
                .parts()
                .iter()
                .filter(|part| part.style.color != Some(UNLIT_STAR_COLOR))
                .map(|part| part.text.matches('✫').count())
                .sum::<usize>();
            match lit {
                1 => Some(ChestTier::Tier1),
                2 => Some(ChestTier::Tier2),
                3 => Some(ChestTier::Tier3),
                4 => Some(ChestTier::Tier4),
                _ => None,
            }
        }
        ContainerKind::RewardChest => (plain == LOOTRUN_REWARD_TITLE
            || plain.contains("Lootrun Reward"))
        .then_some(ChestTier::RewardChest),
        _ => None,
    }
}

/// The name in a line announcing a Mythic of the player's own.
fn mythic_name(line: &str) -> Option<String> {
    const PREFIXES: [&str; 6] = [
        "you found a mythic",
        "you have found a mythic",
        "mythic item discovered",
        "mythic item found",
        "mythic found",
        "mythic drop",
    ];
    let rest = PREFIXES.iter().find_map(|prefix| {
        let head = line.get(..prefix.len())?;
        let rest = &line[prefix.len()..];
        (head.eq_ignore_ascii_case(prefix) && !rest.starts_with(char::is_alphanumeric))
            .then_some(rest)
    })?;
    let name = rest.trim_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '!' | '.' | '-'));
    Some(if name.is_empty() {
        "Unknown Mythic".to_owned()
    } else {
        name.to_owned()
    })
}

/// A number at the start of `text`, with or without thousands separators, and what follows it.
fn leading_amount(text: &str) -> Option<(u64, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit() && c != ',')
        .unwrap_or(text.len());
    let amount = text[..end].replace(',', "").parse().ok()?;
    Some((amount, &text[end..]))
}

/// The amount of a `+N` or `[+N` line, and what follows it.
fn gain(line: &str) -> Option<(u64, &str)> {
    let line = line.strip_prefix('[').unwrap_or(line);
    leading_amount(line.strip_prefix('+')?)
}

/// `[+1234 Combat XP]`.
fn is_combat_xp(lower: &str) -> bool {
    gain(lower).is_some_and(|(_, rest)| rest.starts_with(" combat xp"))
}

/// `You dealt 500 damage`, or `+250 damage`.
fn damage_dealt(lower: &str) -> Option<u64> {
    let (amount, rest) = match lower.strip_prefix("you dealt ") {
        Some(dealt) => leading_amount(dealt)?,
        None => gain(lower)?,
    };
    (rest.starts_with(" damage") || rest.starts_with(" dmg")).then_some(amount)
}

/// `[+100 ❤]`.
fn health_gained(lower: &str) -> Option<u64> {
    gain(lower)
        .filter(|(_, rest)| rest.trim_start().starts_with('❤'))
        .map(|(amount, _)| amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trackers saving to a directory of this test's own, empty to begin with.
    fn trackers(name: &str) -> LiveTrackers {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_live_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        LiveTrackers::load_from(dir.join(CHEST_FILE))
    }

    fn remove(trackers: &LiveTrackers) {
        let _ = std::fs::remove_dir_all(trackers.chests_path.parent().unwrap());
    }

    #[test]
    fn tiers_are_read_from_the_stars_colours() {
        for (title, tier) in [
            ("Loot Chest §7[§f✫§8✫✫✫§7]", ChestTier::Tier1),
            ("Loot Chest §e[§6✫✫§8✫✫§e]", ChestTier::Tier2),
            ("Loot Chest §5[§d✫✫✫§8✫§5]", ChestTier::Tier3),
            ("Loot Chest §3[§b✫✫✫✫§3]", ChestTier::Tier4),
        ] {
            let title = StyledText::from_legacy(title);
            assert_eq!(chest_tier(&title, ContainerKind::LootChest), Some(tier));
        }
        let lootrun = StyledText::from_plain(LOOTRUN_REWARD_TITLE);
        assert_eq!(
            chest_tier(&lootrun, ContainerKind::RewardChest),
            Some(ChestTier::RewardChest)
        );
        let daily = StyledText::from_plain("Daily Rewards");
        assert_eq!(chest_tier(&daily, ContainerKind::RewardChest), None);
    }

    #[test]
    fn an_open_chest_counts_once_and_is_persisted() {
        let mut live = trackers("chests");
        let title = "Loot Chest §5[§d✫✫✫§8✫§5]";
        let kind = ContainerKind::LootChest;
        assert!(live.on_container_open(title, kind, 0).is_some());
        for now_ms in [50, 1_000, 2_000, 3_000] {
            assert_eq!(live.on_container_open(title, kind, now_ms), None);
        }
        assert_eq!(live.chests.count(ChestTier::Tier3), 1);

        // Closed, then another one.
        live.on_container_open("", ContainerKind::NonContainer, 3_050);
        assert!(live.on_container_open(title, kind, 3_100).is_some());
        // Or another one long after, with no call in between.
        assert!(live.on_container_open(title, kind, 9_000).is_some());

        let reloaded = LiveTrackers::load_from(live.chests_path.clone());
        assert_eq!(reloaded.chests, live.chests);
        assert_eq!(reloaded.chests.total_chests(), 3);
        remove(&live);
    }

    #[test]
    fn an_unreadable_file_is_not_overwritten() {
        let live = trackers("unreadable");
        std::fs::create_dir_all(live.chests_path.parent().unwrap()).unwrap();
        std::fs::write(&live.chests_path, b"\xFF").unwrap();
        let live = LiveTrackers::load_from(live.chests_path.clone());
        assert!(live.save_chests().is_err());
        assert_eq!(std::fs::read(&live.chests_path).unwrap(), b"\xFF");
        remove(&live);
    }

    #[test]
    fn mythics_of_ones_own_are_recorded_once() {
        let mut live = trackers("mythics");
        live.chests.record_chest(ChestTier::Tier4);
        let line = "§5You have found a Mythic Warp!";
        assert_eq!(live.on_chat_line(line, 0).mythic.as_deref(), Some("Warp"));
        assert_eq!(live.on_chat_line(line, 100).mythic, None);
        for other in [
            "Bob has found a Mythic Wand",
            "Bob: you found a mythic lol",
            "mythic drops are rare",
        ] {
            assert_eq!(live.on_chat_line(other, 200).mythic, None, "{other}");
        }
        assert_eq!(live.chests.mythics().len(), 1);
        assert_eq!(live.chests.dry_streak(), 0);
        let reloaded = LiveTrackers::load_from(live.chests_path.clone());
        assert_eq!(reloaded.chests, live.chests);
        remove(&live);
    }

    #[test]
    fn kills_damage_and_healing_are_tracked() {
        let mut live = trackers("combat");
        assert!(live.on_chat_line("§7[+1,234 Combat XP]", 0).kill);
        // The same kill's other line.
        assert!(!live.on_chat_line("You killed a Zombie", 10).kill);
        // Two kills in a row, reported the same way.
        assert!(live.on_chat_line("[+10 Combat XP]", 20).kill);
        assert!(live.on_chat_line("[+10 Combat XP]", 30).kill);
        assert_eq!(live.combat.kills(), 3);
        assert!(!live.on_chat_line("[+10 Guild XP]", 2_000).kill);

        live.on_chat_line("You dealt 500 damage", 3_000);
        live.on_chat_line("+250 damage", 3_100);
        live.on_chat_line("+20% damage", 3_200);
        live.on_chat_line("You took 90 damage", 3_300);
        assert_eq!(live.combat.total_damage(), 750);

        live.on_tick_vitals(Some((100, 1_000)), None, 4_000);
        live.on_tick_vitals(Some((300, 1_000)), None, 4_100);
        // The chat echoes the vitals.
        assert_eq!(live.on_chat_line("§c[+200 ❤]", 4_150).healing, None);
        assert_eq!(live.on_chat_line("[+50 ❤]", 6_000).healing, Some(50));
        // A new maximum is not healing.
        live.on_tick_vitals(Some((900, 2_000)), None, 7_000);
        assert_eq!(live.combat.total_healing(), 250);
        remove(&live);
    }

    #[test]
    fn a_death_leaves_one_waypoint_where_the_player_last_lived() {
        let mut live = trackers("death");
        let alive = Some([10.5, 64.0, -3.5]);
        assert_eq!(live.on_tick_vitals(Some((0, 100)), alive, 0), None);
        live.on_tick_vitals(Some((100, 100)), alive, 100);
        live.on_tick_vitals(None, alive, 150);

        let respawn = Some([0.0, 0.0, 0.0]);
        let waypoint = live.on_tick_vitals(Some((0, 100)), respawn, 200).unwrap();
        assert_eq!(
            waypoint,
            Waypoint::new("Last Death", 10, 64, -4, WaypointKind::Death)
        );
        assert_eq!(live.on_tick_vitals(Some((0, 100)), respawn, 250), None);
        let effect = live.on_chat_line("You have died...", 300);
        assert!(effect.died);
        assert_eq!(effect.death_waypoint, None);
        // Respawning is not healing.
        live.on_tick_vitals(Some((100, 100)), respawn, 400);
        assert_eq!(live.combat.total_healing(), 0);

        // The chat alone, when the health never shows zero.
        let effect = live.on_chat_line("You died", 60_000);
        assert_eq!(effect.death_waypoint.map(|wp| wp.x), Some(0));
        remove(&live);
    }

    #[test]
    fn the_profile_of_the_class_is_chosen() {
        let mut profiles = ProfileStore::default();
        for name in ["warrior", "Mage", "archer", "ASSASSIN", "Shaman"] {
            profiles.insert(name, Default::default());
        }
        let matching = LiveTrackers::matching_profile_for_class;
        for (class, name) in [
            (CharacterClass::Warrior, "warrior"),
            (CharacterClass::Mage, "Mage"),
            (CharacterClass::Archer, "archer"),
            (CharacterClass::Assassin, "ASSASSIN"),
            (CharacterClass::Shaman, "Shaman"),
        ] {
            assert_eq!(
                matching(&profiles, Some(class), None).as_deref(),
                Some(name)
            );
            assert_eq!(matching(&profiles, Some(class), Some(name)), None);
        }
        assert_eq!(matching(&profiles, None, None), None);
        let empty = ProfileStore::default();
        assert_eq!(
            matching(&empty, Some(CharacterClass::Mage), Some("Mage")),
            None
        );
    }
}
