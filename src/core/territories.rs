//! Guild territories and wars: which territory a position is in, and the state of the wars the
//! chat and the tower's bossbar report.
//!
//! The message formats come from Wynntils' `WarTowerBar` and `GuildAttackTimerModel`.

use std::collections::HashMap;

use crate::core::text_strip::clean;

/// A territory and the guild holding it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Territory {
    pub name: String,
    pub guild_name: String,
    pub guild_prefix: String,
    /// The guild's colour, as `0xRRGGBB`.
    pub color_rgb: u32,
    /// One corner of the rectangle. It need not be the lower one.
    pub start_x: i32,
    pub start_z: i32,
    /// The opposite corner.
    pub end_x: i32,
    pub end_z: i32,
    /// When the guild took it, as the ISO 8601 text of the API.
    pub acquired_iso: String,
}

impl Territory {
    /// Whether the block is in the rectangle, borders included.
    pub fn contains(&self, x: i32, z: i32) -> bool {
        let (min_x, max_x, min_z, max_z) = self.bounds();
        (min_x..=max_x).contains(&x) && (min_z..=max_z).contains(&z)
    }

    /// `(min_x, max_x, min_z, max_z)`.
    fn bounds(&self) -> (i32, i32, i32, i32) {
        (
            self.start_x.min(self.end_x),
            self.start_x.max(self.end_x),
            self.start_z.min(self.end_z),
            self.start_z.max(self.end_z),
        )
    }

    /// The number of blocks covered, saturating.
    fn area(&self) -> u64 {
        let (min_x, max_x, min_z, max_z) = self.bounds();
        (u64::from(max_x.abs_diff(min_x)) + 1).saturating_mul(u64::from(max_z.abs_diff(min_z)) + 1)
    }
}

/// Side of a grid cell of the index, in blocks.
const CELL: i32 = 128;
/// A territory over more cells than this is checked on every lookup instead of being put in each.
const MAX_CELLS: i64 = 1024;

/// The territories, bucketed in a grid so that a lookup only checks those nearby.
#[derive(Clone, Debug, Default)]
pub struct TerritoryIndex {
    /// Smallest first, so that the first match is the most precise one.
    territories: Vec<Territory>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    large: Vec<usize>,
}

impl TerritoryIndex {
    pub fn new(mut territories: Vec<Territory>) -> Self {
        territories.sort_by(|a, b| a.area().cmp(&b.area()).then_with(|| a.name.cmp(&b.name)));
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let mut large = Vec::new();
        for (i, territory) in territories.iter().enumerate() {
            let (min_x, max_x, min_z, max_z) = territory.bounds();
            let (xs, zs) = (
                min_x.div_euclid(CELL)..=max_x.div_euclid(CELL),
                min_z.div_euclid(CELL)..=max_z.div_euclid(CELL),
            );
            let width = i64::from(*xs.end()) - i64::from(*xs.start()) + 1;
            let depth = i64::from(*zs.end()) - i64::from(*zs.start()) + 1;
            if width.saturating_mul(depth) > MAX_CELLS {
                large.push(i);
                continue;
            }
            for cx in xs {
                for cz in zs.clone() {
                    cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        Self {
            territories,
            cells,
            large,
        }
    }

    /// All territories, smallest first.
    pub fn territories(&self) -> &[Territory] {
        &self.territories
    }

    /// The territory at the block. Where several overlap, the smallest, then the first by name.
    pub fn find_at(&self, x: i32, z: i32) -> Option<&Territory> {
        let cell = (x.div_euclid(CELL), z.div_euclid(CELL));
        let near = self.cells.get(&cell).map_or(&[][..], Vec::as_slice);
        near.iter()
            .chain(&self.large)
            .copied()
            .filter(|&i| self.territories[i].contains(x, z))
            .min()
            .map(|i| &self.territories[i])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerritoryEvent {
    /// The territory left, as it was when last seen.
    Left(Territory),
    Entered(Territory),
}

/// Follows the player from one territory to the next.
#[derive(Clone, Debug, Default)]
pub struct TerritoryChangeDetector {
    current: Option<Territory>,
}

impl TerritoryChangeDetector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn current(&self) -> Option<&Territory> {
        self.current.as_ref()
    }

    /// Forgets the current territory without an event, as on a world change.
    pub fn reset(&mut self) {
        self.current = None;
    }

    /// The events of being at the block: `Left` before `Entered` when both happen. A territory is
    /// identified by its name, so a change of owner is not an event, but updates `current`.
    pub fn update(&mut self, index: &TerritoryIndex, x: i32, z: i32) -> Vec<TerritoryEvent> {
        let found = index.find_at(x, z);
        if self.current.as_ref() == found {
            return Vec::new();
        }
        let same = self.current.as_ref().map(|t| &t.name) == found.map(|t| &t.name);
        let old = std::mem::replace(&mut self.current, found.cloned());
        if same {
            return Vec::new();
        }
        old.map(TerritoryEvent::Left)
            .into_iter()
            .chain(found.cloned().map(TerritoryEvent::Entered))
            .collect()
    }
}

/// One reading of the tower's bossbar.
#[derive(Clone, Debug, PartialEq)]
pub struct TowerStats {
    pub health: u64,
    /// In percent, from 0 and under 100.
    pub defense_percent: f64,
    pub damage_min: u32,
    pub damage_max: u32,
    /// Attacks per second.
    pub attack_speed: f64,
}

impl TowerStats {
    /// The damage it takes to destroy the tower, its defense included.
    pub fn effective_health(&self) -> f64 {
        (self.health as f64 / (1.0 - self.defense_percent / 100.0)).floor()
    }

    /// The lowest and highest damage per second of the tower. The highest is doubled, as
    /// Wynntils does.
    pub fn damage_per_second(&self) -> (f64, f64) {
        (
            f64::from(self.damage_min) * self.attack_speed,
            f64::from(self.damage_max) * self.attack_speed * 2.0,
        )
    }
}

/// Reads `[TAG] Territory Tower - ❤ 300000 (10.0%) - ☠☠ 1000-1500 (0.5x)`, with or without
/// formatting codes, as `(guild tag, territory, stats)`.
pub fn parse_tower_bar(title: &str) -> Option<(String, String, TowerStats)> {
    let title = clean(title);
    let (guild, rest) = title.strip_prefix('[')?.split_once("] ")?;
    let (territory, rest) = rest.split_once(" Tower - ")?;
    let (health, rest) = rest.split_once(" (")?;
    let (defense, rest) = rest.split_once("%) - ")?;
    let (damage, speed) = rest.strip_suffix("x)")?.split_once(" (")?;

    // The health and the damage each follow an icon.
    let (damage_min, damage_max) = last_word(damage).split_once('-')?;
    let stats = TowerStats {
        health: last_word(health).parse().ok()?,
        defense_percent: defense.parse().ok()?,
        damage_min: damage_min.parse().ok()?,
        damage_max: damage_max.parse().ok()?,
        attack_speed: speed.parse().ok()?,
    };
    let valid = (0.0..100.0).contains(&stats.defense_percent)
        && stats.attack_speed.is_finite()
        && stats.attack_speed >= 0.0
        && !guild.is_empty()
        && !territory.is_empty();
    valid.then(|| (guild.to_owned(), territory.to_owned(), stats))
}

fn last_word(text: &str) -> &str {
    text.rsplit(' ').next().unwrap_or(text)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarMessage {
    /// A war is queued and starts in this many seconds.
    Starting { territory: String, secs: u32 },
    /// A guild, named by its tag, took the territory.
    Captured { guild: String, territory: String },
}

/// Reads a war announcement. The whole message must be one, so that a player quoting it in chat
/// isn't taken for the server. A message wrapped on several lines is read too.
pub fn parse_war_message(message: &str) -> Option<WarMessage> {
    let message = clean(message);
    let body = message.strip_suffix('.')?;

    if let Some(rest) = body.strip_prefix("The war for ") {
        let (territory, duration) = rest.rsplit_once(" will start in ")?;
        return (!territory.is_empty()).then_some(WarMessage::Starting {
            territory: territory.to_owned(),
            secs: parse_countdown(duration)?,
        });
    }

    let (guild, rest) = body.strip_prefix('[')?.split_once("] ")?;
    let rest = rest.strip_prefix("has ").unwrap_or(rest);
    let territory = rest.strip_prefix("captured the territory ")?;
    (!guild.is_empty() && !territory.is_empty()).then(|| WarMessage::Captured {
        guild: guild.to_owned(),
        territory: territory.to_owned(),
    })
}

/// Seconds in `2 minutes`, `1 second` or `1 minute and 30 seconds`.
fn parse_countdown(text: &str) -> Option<u32> {
    let mut total: u32 = 0;
    let mut previous_scale = u32::MAX;
    for part in text.split(" and ") {
        let (number, unit) = part.split_once(' ')?;
        let scale = match unit {
            "minute" | "minutes" => 60,
            "second" | "seconds" => 1,
            _ => return None,
        };
        // Minutes come before seconds, and neither comes twice.
        if scale >= previous_scale {
            return None;
        }
        previous_scale = scale;
        total = total.checked_add(number.parse::<u32>().ok()?.checked_mul(scale)?)?;
    }
    Some(total)
}

/// A queued war and the time before it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct WarCountdown {
    pub territory: String,
    pub remaining_secs: f64,
}

/// The war whose tower is on the bossbar.
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveWar {
    pub territory: String,
    /// The tag of the guild defending.
    pub guild: String,
    pub initial: TowerStats,
    pub current: TowerStats,
    started_at_secs: f64,
    updated_at_secs: f64,
}

impl ActiveWar {
    /// The effective health removed per second since the first reading, once there is some.
    pub fn damage_dealt_per_second(&self) -> Option<f64> {
        let elapsed = self.updated_at_secs - self.started_at_secs;
        let dealt = self.initial.effective_health() - self.current.effective_health();
        (elapsed > 0.0 && dealt > 0.0).then_some(dealt / elapsed)
    }

    /// The seconds left to destroy the tower at the average rate so far.
    pub fn estimated_time_to_kill_secs(&self) -> Option<f64> {
        if self.current.health == 0 {
            return Some(0.0);
        }
        self.damage_dealt_per_second()
            .map(|dps| self.current.effective_health() / dps)
    }
}

/// The queued wars and the one being fought.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WarState {
    countdowns: Vec<WarCountdown>,
    active: Option<ActiveWar>,
}

impl WarState {
    pub fn new() -> Self {
        Self::default()
    }

    /// The queued wars, in the order they were announced.
    pub fn countdowns(&self) -> &[WarCountdown] {
        &self.countdowns
    }

    pub fn active(&self) -> Option<&ActiveWar> {
        self.active.as_ref()
    }

    /// Applies a chat message, and tells whether it was a war announcement.
    pub fn apply_chat(&mut self, message: &str) -> bool {
        match parse_war_message(message) {
            Some(WarMessage::Starting { territory, secs }) => {
                let remaining_secs = f64::from(secs);
                match self
                    .countdowns
                    .iter_mut()
                    .find(|c| c.territory == territory)
                {
                    Some(countdown) => countdown.remaining_secs = remaining_secs,
                    None => self.countdowns.push(WarCountdown {
                        territory,
                        remaining_secs,
                    }),
                }
                true
            }
            Some(WarMessage::Captured { territory, .. }) => {
                self.countdowns.retain(|c| c.territory != territory);
                if self
                    .active
                    .as_ref()
                    .is_some_and(|w| w.territory == territory)
                {
                    self.active = None;
                }
                true
            }
            None => false,
        }
    }

    /// Applies a bossbar title read at `now_secs`, on any clock that only goes forward, and tells
    /// whether it was a tower's.
    pub fn apply_bossbar(&mut self, title: &str, now_secs: f64) -> bool {
        let Some((guild, territory, stats)) = parse_tower_bar(title) else {
            return false;
        };
        self.countdowns.retain(|c| c.territory != territory);
        match &mut self.active {
            Some(war) if war.territory == territory && war.guild == guild => {
                // The same reading again doesn't count as time without damage.
                if war.current != stats {
                    war.current = stats;
                    war.updated_at_secs = now_secs;
                }
            }
            _ => {
                self.active = Some(ActiveWar {
                    territory,
                    guild,
                    initial: stats.clone(),
                    current: stats,
                    started_at_secs: now_secs,
                    updated_at_secs: now_secs,
                });
            }
        }
        true
    }

    /// Counts the queued wars down by `dt_secs` and drops those due. A negative or non-finite
    /// time is ignored.
    pub fn tick(&mut self, dt_secs: f64) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        for countdown in &mut self.countdowns {
            countdown.remaining_secs -= dt_secs;
        }
        self.countdowns.retain(|c| c.remaining_secs > 0.0);
    }

    /// Ends the fought war, as when its bossbar is removed.
    pub fn end_battle(&mut self) {
        self.active = None;
    }

    /// Forgets all wars, as on a world change.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn territory(name: &str, start: (i32, i32), end: (i32, i32)) -> Territory {
        Territory {
            name: name.to_owned(),
            guild_name: "Guild".to_owned(),
            guild_prefix: "GLD".to_owned(),
            color_rgb: 0x00ff_8800,
            start_x: start.0,
            start_z: start.1,
            end_x: end.0,
            end_z: end.1,
            acquired_iso: "2026-12-29T00:00:00Z".to_owned(),
        }
    }

    fn name_at(index: &TerritoryIndex, x: i32, z: i32) -> Option<&str> {
        index.find_at(x, z).map(|t| t.name.as_str())
    }

    fn bar(health: u64) -> String {
        format!(
            "§3[GLD] §bDetlas Tower§7 - §4❤ {health}§7 (§650.0%§7) - §c☠☠ 1000-1500§7 (§b0.5x§7)"
        )
    }

    #[test]
    fn finds_territories_across_cells_and_negative_coordinates() {
        let index = TerritoryIndex::new(vec![
            territory("West", (-10, 300), (-400, -300)),
            territory("East", (0, -300), (400, 300)),
        ]);
        assert_eq!(name_at(&index, -400, -300), Some("West"));
        assert_eq!(name_at(&index, -10, 300), Some("West"));
        assert_eq!(name_at(&index, -200, 0), Some("West"));
        assert_eq!(name_at(&index, 400, 300), Some("East"));
        assert_eq!(name_at(&index, -5, 0), None);
        assert_eq!(name_at(&index, 401, 0), None);
    }

    #[test]
    fn prefers_the_smallest_overlap_even_against_a_huge_one() {
        let index = TerritoryIndex::new(vec![
            territory("World", (i32::MIN, i32::MIN), (i32::MAX, i32::MAX)),
            territory("Town", (0, 0), (10, 10)),
        ]);
        assert_eq!(name_at(&index, 5, 5), Some("Town"));
        assert_eq!(name_at(&index, i32::MIN, i32::MAX), Some("World"));
        assert_eq!(TerritoryIndex::default().find_at(0, 0), None);
    }

    #[test]
    fn detects_entering_and_leaving() {
        let a = territory("A", (0, 0), (10, 10));
        let b = territory("B", (11, 0), (20, 10));
        let index = TerritoryIndex::new(vec![a.clone(), b.clone()]);
        let mut detector = TerritoryChangeDetector::new();

        let entered = detector.update(&index, 5, 5);
        assert_eq!(entered, [TerritoryEvent::Entered(a.clone())]);
        assert!(detector.update(&index, 6, 5).is_empty());
        assert_eq!(
            detector.update(&index, 15, 5),
            [TerritoryEvent::Left(a), TerritoryEvent::Entered(b.clone())]
        );

        let mut taken = b;
        taken.guild_prefix = "NEW".to_owned();
        let index = TerritoryIndex::new(vec![taken.clone()]);
        assert!(detector.update(&index, 15, 5).is_empty());
        assert_eq!(detector.current(), Some(&taken));
        assert_eq!(
            detector.update(&index, 50, 5),
            [TerritoryEvent::Left(taken)]
        );
    }

    #[test]
    fn parses_the_tower_bar() {
        let (guild, territory, stats) = parse_tower_bar(&bar(300_000)).expect("a tower bar");
        assert_eq!((guild.as_str(), territory.as_str()), ("GLD", "Detlas"));
        assert_eq!(stats.health, 300_000);
        assert_eq!((stats.damage_min, stats.damage_max), (1000, 1500));
        assert_eq!(stats.effective_health(), 600_000.0);
        assert_eq!(stats.damage_per_second(), (500.0, 1500.0));
    }

    #[test]
    fn rejects_other_bossbars() {
        assert_eq!(parse_tower_bar("Grootslang - ❤ 100"), None);
        assert_eq!(parse_tower_bar(&bar(1).replace("50.0%", "100%")), None);
        assert_eq!(parse_tower_bar(&bar(1).replace("0.5x", "NaNx")), None);
        assert_eq!(parse_tower_bar(&bar(1).replace("1000-1500", "?")), None);
    }

    #[test]
    fn parses_war_messages() {
        let wrapped = "§c\u{E006}\u{E002} The war for Detlas Suburbs will start in 1 minute\n§c\u{E001} and 30 seconds.";
        assert_eq!(
            parse_war_message(wrapped),
            Some(WarMessage::Starting {
                territory: "Detlas Suburbs".to_owned(),
                secs: 90,
            })
        );
        assert_eq!(
            parse_war_message("§c\u{E001} [GLD] has captured the territory Detlas."),
            Some(WarMessage::Captured {
                guild: "GLD".to_owned(),
                territory: "Detlas".to_owned(),
            })
        );
        for other in [
            "Steve: The war for Detlas will start in 1 minute.",
            "The war for Detlas will start in soon.",
            "The war for Detlas will start in 1 second and 1 minute.",
            "The war for Detlas will start in 4294967295 minutes.",
        ] {
            assert_eq!(parse_war_message(other), None, "{other}");
        }
    }

    #[test]
    fn counts_down_and_replaces_queued_wars() {
        let mut wars = WarState::new();
        assert!(wars.apply_chat("The war for Detlas will start in 2 minutes."));
        assert!(wars.apply_chat("The war for Detlas will start in 10 seconds."));
        wars.tick(f64::NAN);
        wars.tick(4.0);
        assert_eq!(wars.countdowns().len(), 1);
        assert_eq!(wars.countdowns()[0].remaining_secs, 6.0);
        wars.tick(6.0);
        assert!(wars.countdowns().is_empty());
    }

    #[test]
    fn estimates_the_time_to_kill_until_the_war_ends() {
        let mut wars = WarState::new();
        wars.apply_chat("The war for Detlas will start in 10 seconds.");
        assert!(wars.apply_bossbar(&bar(300_000), 100.0));
        assert!(wars.countdowns().is_empty());
        let war = wars.active().expect("a war");
        assert_eq!(war.estimated_time_to_kill_secs(), None);

        // 200,000 effective health in 10 s, 400,000 left.
        wars.apply_bossbar(&bar(200_000), 110.0);
        wars.apply_bossbar(&bar(200_000), 500.0);
        let war = wars.active().expect("a war");
        assert_eq!(war.damage_dealt_per_second(), Some(20_000.0));
        assert_eq!(war.estimated_time_to_kill_secs(), Some(20.0));

        assert!(wars.apply_chat("[NEW] captured the territory Detlas."));
        assert_eq!(wars.active(), None);
    }
}
