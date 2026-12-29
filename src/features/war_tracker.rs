//! Guild war tower stats and the 3D range visualizer.
//!
//! The war state is fed by the tower's boss bar ([`WarTracker::observe_bossbar`]) and by chat or
//! subtitle lines ([`WarTracker::observe_chat`]). Every time is in milliseconds on the caller's
//! clock. Nothing here is sent to the server.

// Not wired into the hooks yet.
#![allow(dead_code)]

use std::f64::consts::TAU;

use mod_api::{WorldDepth, WorldDrawContext, WorldLine};

use crate::core::text_strip::clean;

/// How long a tower's aura or volley takes to go off once announced.
const EFFECT_MS: u64 = 3_200;
/// A war whose tower bar hasn't been seen for this long is over.
const BAR_TIMEOUT_MS: u64 = 5_000;
const AURA_TITLE: &str = "[!] Tower Aura";
const VOLLEY_TITLE: &str = "[!] Tower Volley";

const RING_SEGMENTS: usize = 64;
const RING_WIDTH: f32 = 2.5;
/// Keeps a ring from z-fighting with the ground under the player.
const RING_LIFT: f64 = 0.1;
const MAX_RADIUS: f64 = 128.0;

/// The tower as one reading of its boss bar shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TowerStats {
    pub guild: String,
    pub territory: String,
    pub health: u64,
    /// In percent.
    pub defense: f64,
    pub damage_min: u64,
    pub damage_max: u64,
    /// Attacks per second.
    pub attack_speed: f64,
}

impl TowerStats {
    /// Reads `[TAG] Territory Tower - ❤ 300000 (10.0%) - ☠ 1000-1500 (0.5x)`, with or without
    /// formatting codes and the word `Tower`.
    pub fn parse(line: &str) -> Option<Self> {
        let line = clean(line);
        let (guild, rest) = line.strip_prefix('[')?.split_once("] ")?;
        let (name, rest) = rest.split_once('❤')?;
        let (health, rest) = rest.split_once('(')?;
        let (defense, rest) = rest.split_once("%)")?;
        let (_, rest) = rest.split_once('☠')?;
        let (damage, rest) = rest.split_once('(')?;
        let (attack_speed, _) = rest.split_once("x)")?;
        let (damage_min, damage_max) = damage.trim().split_once('-')?;

        let name = name.trim_end().strip_suffix('-')?.trim_end();
        let territory = name.strip_suffix(" Tower").unwrap_or(name);
        if guild.is_empty() || territory.is_empty() {
            return None;
        }
        Some(Self {
            guild: guild.to_owned(),
            territory: territory.to_owned(),
            health: health.trim().parse().ok()?,
            defense: percent(defense)?,
            damage_min: damage_min.parse().ok()?,
            damage_max: damage_max.parse().ok()?,
            attack_speed: positive(attack_speed)?,
        })
    }

    /// The damage it takes to destroy the tower through its defense.
    pub fn effective_health(&self) -> f64 {
        self.health as f64 / (1.0 - self.defense / 100.0)
    }
}

/// A defense percentage, below 100 so that effective health stays finite.
fn percent(text: &str) -> Option<f64> {
    let value: f64 = text.trim().parse().ok()?;
    (0.0..100.0).contains(&value).then_some(value)
}

fn positive(text: &str) -> Option<f64> {
    let value: f64 = text.trim().parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

/// The war being fought.
#[derive(Clone, Debug, PartialEq)]
pub struct War {
    pub initial: TowerStats,
    pub current: TowerStats,
    pub start_ms: u64,
    pub last_ms: u64,
}

impl War {
    /// The team's effective damage per second since the first reading.
    pub fn dps(&self) -> Option<f64> {
        let elapsed = self.last_ms.saturating_sub(self.start_ms);
        let dealt = self.initial.effective_health() - self.current.effective_health();
        (elapsed > 0 && dealt > 0.0).then_some(dealt * 1000.0 / elapsed as f64)
    }

    /// Seconds left to destroy the tower at the rate of [`War::dps`].
    pub fn eta_secs(&self) -> Option<u64> {
        let dps = self.dps()?;
        Some((self.current.effective_health() / dps).ceil() as u64)
    }
}

#[derive(Clone, Debug, Default)]
pub struct WarTracker {
    war: Option<War>,
    aura_ms: Option<u64>,
    volley_ms: Option<u64>,
}

impl WarTracker {
    /// Takes a boss bar's name. `false` when it isn't a war tower's.
    ///
    /// A war starts at the first reading, and starts over when the territory or its owner
    /// changes, or when the bar has been gone for too long.
    pub fn observe_bossbar(&mut self, line: &str, now_ms: u64) -> bool {
        let Some(stats) = TowerStats::parse(line) else {
            return false;
        };
        match &mut self.war {
            Some(war)
                if war.current.territory == stats.territory
                    && war.current.guild == stats.guild
                    && now_ms.saturating_sub(war.last_ms) <= BAR_TIMEOUT_MS =>
            {
                war.current = stats;
                war.last_ms = now_ms;
            }
            _ => {
                self.war = Some(War {
                    initial: stats.clone(),
                    current: stats,
                    start_ms: now_ms,
                    last_ms: now_ms,
                });
            }
        }
        true
    }

    /// Takes a chat or subtitle line: a tower's aura or volley warning, or its stats. `false`
    /// when it is neither.
    pub fn observe_chat(&mut self, line: &str, now_ms: u64) -> bool {
        match clean(line).as_str() {
            AURA_TITLE => self.aura_ms = Some(now_ms),
            VOLLEY_TITLE => self.volley_ms = Some(now_ms),
            _ => return self.observe_bossbar(line, now_ms),
        }
        true
    }

    /// Forgets the war, as on a world change.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The war last seen, which may be over: see [`WarTracker::is_in_war`].
    pub fn war(&self) -> Option<&War> {
        self.war.as_ref()
    }

    pub fn is_in_war(&self, now_ms: u64) -> bool {
        self.war
            .as_ref()
            .is_some_and(|war| now_ms.saturating_sub(war.last_ms) <= BAR_TIMEOUT_MS)
    }

    /// Milliseconds until the announced aura goes off.
    pub fn aura_remaining_ms(&self, now_ms: u64) -> Option<u64> {
        remaining(self.aura_ms, now_ms)
    }

    /// Milliseconds until the announced volley goes off.
    pub fn volley_remaining_ms(&self, now_ms: u64) -> Option<u64> {
        remaining(self.volley_ms, now_ms)
    }

    /// The lines of the war overlay: none outside of a war, save for a running effect countdown.
    pub fn hud_lines(&self, now_ms: u64) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(war) = self.war.as_ref().filter(|_| self.is_in_war(now_ms)) {
            let tower = &war.current;
            lines.push(format!("War: {} [{}]", tower.territory, tower.guild));
            lines.push(format!(
                "Tower: {} HP ({:.1}%) - {}-{} ({}x)",
                short(tower.health as f64),
                tower.defense,
                tower.damage_min,
                tower.damage_max,
                tower.attack_speed
            ));
            let elapsed = now_ms.saturating_sub(war.start_ms) / 1000;
            lines.push(format!(
                "Time: {} - DPS: {} - ETA: {}",
                duration(elapsed),
                war.dps().map_or_else(|| "?".to_owned(), short),
                war.eta_secs().map_or_else(|| "?".to_owned(), duration)
            ));
        }
        for (name, left) in [
            ("Aura", self.aura_remaining_ms(now_ms)),
            ("Volley", self.volley_remaining_ms(now_ms)),
        ] {
            if let Some(left) = left {
                lines.push(format!("{name}: {:.1}s", left as f64 / 1000.0));
            }
        }
        lines
    }

    /// The tower's stats at the start of the war and now, for a command's answer.
    pub fn format_war_status(&self, now_ms: u64) -> Vec<String> {
        let Some(war) = &self.war else {
            return vec!["No guild war seen".to_owned()];
        };
        let state = if self.is_in_war(now_ms) {
            "ongoing"
        } else {
            "ended"
        };
        let end = if state == "ongoing" {
            now_ms
        } else {
            war.last_ms
        };
        let tower = &war.current;
        vec![
            format!(
                "War for {} [{}]: {state}, {}",
                tower.territory,
                tower.guild,
                duration(end.saturating_sub(war.start_ms) / 1000)
            ),
            format!("Initial: {}", stats_line(&war.initial)),
            format!("Current: {}", stats_line(tower)),
            format!(
                "Team DPS: {} - ETA: {}",
                war.dps().map_or_else(|| "?".to_owned(), short),
                war.eta_secs().map_or_else(|| "?".to_owned(), duration)
            ),
        ]
    }
}

fn remaining(announced_ms: Option<u64>, now_ms: u64) -> Option<u64> {
    let elapsed = now_ms.checked_sub(announced_ms?)?;
    EFFECT_MS.checked_sub(elapsed).filter(|&left| left > 0)
}

fn stats_line(tower: &TowerStats) -> String {
    format!(
        "{} HP, {:.1}% defense, {}-{} damage, {}x speed",
        tower.health, tower.defense, tower.damage_min, tower.damage_max, tower.attack_speed
    )
}

/// `950`, `12.5k`, `3.2M`.
fn short(value: f64) -> String {
    if value >= 1_000_000.0 {
        format!("{:.1}M", value / 1_000_000.0)
    } else if value >= 1_000.0 {
        format!("{:.1}k", value / 1_000.0)
    } else {
        format!("{value:.0}")
    }
}

fn duration(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

/// A circle on the ground around the player.
#[derive(Clone, Debug, PartialEq)]
pub struct RangeRing {
    /// In blocks.
    pub radius: f64,
    /// ARGB.
    pub color: u32,
    pub label: String,
}

impl RangeRing {
    pub fn new(radius: f64, color: u32, label: impl Into<String>) -> Self {
        Self {
            radius,
            color,
            label: label.into(),
        }
    }

    pub fn totem() -> Self {
        Self::new(12.0, 0xFF55_FF55, "Totem")
    }

    pub fn aura() -> Self {
        Self::new(18.0, 0xFFFF_AA00, "Aura")
    }
}

/// The rings the user turned on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeVisualizer {
    pub rings: Vec<RangeRing>,
}

/// The sides of a flat polygon of `segments` sides inscribed in the circle, each as its two ends.
/// Empty for fewer than three sides or a radius that isn't positive and finite.
pub fn circle_segments(
    center: [f64; 3],
    radius: f64,
    segments: usize,
) -> Vec<([f64; 3], [f64; 3])> {
    if segments < 3 || !radius.is_finite() || radius <= 0.0 {
        return Vec::new();
    }
    // The last side ends on the very point the first one starts from.
    let point = |i: usize| {
        let angle = TAU * (i % segments) as f64 / segments as f64;
        [
            center[0] + radius * angle.cos(),
            center[1],
            center[2] + radius * angle.sin(),
        ]
    };
    (0..segments).map(|i| (point(i), point(i + 1))).collect()
}

/// Draws every ring of `vis` around the feet of the player at `player_pos`. What the view refuses
/// over its capacity is left out of that frame.
pub fn draw_rings(ctx: &mut dyn WorldDrawContext, player_pos: [f64; 3], vis: &RangeVisualizer) {
    let [x, y, z] = player_pos;
    let lines: Vec<WorldLine> = vis
        .rings
        .iter()
        .flat_map(|ring| {
            circle_segments([x, y + RING_LIFT, z], ring.radius, RING_SEGMENTS)
                .into_iter()
                .map(|(from, to)| {
                    WorldLine::new(from, to, ring.color, RING_WIDTH, WorldDepth::Tested)
                })
        })
        .collect();
    if !lines.is_empty() {
        let _ = ctx.lines(&lines);
    }
}

/// Reads the argument of `/wynn range <radius|off>`: `Ok(None)` turns the ring off.
pub fn parse_range_arg(arg: &str) -> Result<Option<f64>, String> {
    let arg = arg.trim();
    if arg.eq_ignore_ascii_case("off") {
        return Ok(None);
    }
    match arg.parse::<f64>() {
        Ok(radius) if radius > 0.0 && radius <= MAX_RADIUS => Ok(Some(radius)),
        _ => Err(format!(
            "Usage: /wynn range <radius|off>, with a radius above 0 and up to {MAX_RADIUS} blocks"
        )),
    }
}

#[cfg(test)]
mod tests {
    use mod_api::{DrawError, WorldBeam, WorldText};

    use super::*;

    const BAR: &str = "§3[ABC] §bNemract Plains Tower§7 - §4❤ 300000§7 (§610.0%§7) - \
                       §c☠ 1000-1500§7 (§b0.5x§7)";

    fn bar(health: u64) -> String {
        format!("[ABC] Detlas - ❤ {health} (10.0%) - ☠ 1000-1500 (0.5x)")
    }

    #[test]
    fn a_styled_tower_bar_is_parsed() {
        assert_eq!(
            TowerStats::parse(BAR),
            Some(TowerStats {
                guild: "ABC".into(),
                territory: "Nemract Plains".into(),
                health: 300_000,
                defense: 10.0,
                damage_min: 1000,
                damage_max: 1500,
                attack_speed: 0.5,
            })
        );
        assert_eq!(TowerStats::parse(&bar(5)).unwrap().territory, "Detlas");
    }

    #[test]
    fn other_lines_are_not_a_tower() {
        for line in [
            "World Event",
            "[ABC] Detlas - ❤ lots (10.0%) - ☠ 1000-1500 (0.5x)",
            "[ABC] Detlas - ❤ 100 (100%) - ☠ 1000-1500 (0.5x)",
            "[ABC] Detlas - ❤ 100 (10.0%)",
        ] {
            assert_eq!(TowerStats::parse(line), None, "{line}");
        }
    }

    #[test]
    fn dps_and_eta_count_effective_health() {
        let mut tracker = WarTracker::default();
        assert!(tracker.observe_bossbar(&bar(900_000), 1_000));
        assert_eq!(tracker.war().unwrap().dps(), None);
        assert_eq!(tracker.war().unwrap().eta_secs(), None);

        assert!(tracker.observe_bossbar(&bar(720_000), 5_000));
        assert!(tracker.observe_bossbar(&bar(630_000), 10_000));
        assert!(tracker.observe_bossbar(&bar(450_000), 11_000));
        let war = tracker.war().unwrap();
        assert_eq!(war.initial.health, 900_000);
        assert_eq!(war.current.health, 450_000);
        assert_eq!(war.start_ms, 1_000);
        // 500k effective damage in 10 s, and 500k left.
        assert!((war.dps().unwrap() - 50_000.0).abs() < 1e-6);
        assert_eq!(war.eta_secs(), Some(10));
        assert_eq!(
            tracker.hud_lines(11_000),
            [
                "War: Detlas [ABC]",
                "Tower: 450.0k HP (10.0%) - 1000-1500 (0.5x)",
                "Time: 10s - DPS: 50.0k - ETA: 10s",
            ]
        );
    }

    #[test]
    fn a_war_ends_without_its_bar_and_the_next_starts_over() {
        let mut tracker = WarTracker::default();
        assert_eq!(tracker.format_war_status(0), ["No guild war seen"]);
        tracker.observe_bossbar(&bar(900_000), 0);
        assert!(tracker.is_in_war(5_000));
        assert!(!tracker.is_in_war(5_001));
        assert!(tracker.hud_lines(5_001).is_empty());
        assert_eq!(
            tracker.format_war_status(9_000)[0],
            "War for Detlas [ABC]: ended, 0s"
        );

        tracker.observe_bossbar(&bar(800_000), 60_000);
        assert_eq!(tracker.war().unwrap().initial.health, 800_000);
        tracker.observe_bossbar(BAR, 61_000);
        assert_eq!(tracker.war().unwrap().start_ms, 61_000);

        tracker.reset();
        assert!(!tracker.is_in_war(61_000));
    }

    #[test]
    fn aura_and_volley_count_down() {
        let mut tracker = WarTracker::default();
        assert!(tracker.observe_chat("§4§n[!]§7 Tower §6Aura", 1_000));
        assert!(tracker.observe_chat("§4§n[!]§7 Tower §dVolley", 2_000));
        assert!(!tracker.observe_chat("hello", 2_000));
        assert!(!tracker.observe_chat("Bob: [!] Tower Aura", 2_000));
        assert_eq!(tracker.aura_remaining_ms(2_000), Some(2_200));
        assert_eq!(tracker.volley_remaining_ms(2_000), Some(3_200));
        assert_eq!(tracker.hud_lines(2_000), ["Aura: 2.2s", "Volley: 3.2s"]);
        assert_eq!(tracker.aura_remaining_ms(4_200), None);
        assert_eq!(tracker.hud_lines(4_200), ["Volley: 1.0s"]);
    }

    #[test]
    fn circle_segments_close_a_flat_circle() {
        let center = [10.0, 64.0, -5.0];
        let sides = circle_segments(center, 12.0, 4);
        assert_eq!(sides.len(), 4);
        assert_eq!(sides[0].0, [22.0, 64.0, -5.0]);
        assert_eq!(sides[3].1, sides[0].0);
        for (i, (from, to)) in sides.iter().enumerate() {
            assert_eq!(*to, sides[(i + 1) % 4].0);
            assert_eq!(from[1], 64.0);
            let distance = (from[0] - center[0]).hypot(from[2] - center[2]);
            assert!((distance - 12.0).abs() < 1e-9);
        }
        assert!(circle_segments(center, 12.0, 2).is_empty());
        assert!(circle_segments(center, 0.0, 8).is_empty());
        assert!(circle_segments(center, f64::NAN, 8).is_empty());
    }

    #[derive(Default)]
    struct Recorder {
        lines: Vec<WorldLine>,
    }

    impl WorldDrawContext for Recorder {
        fn lines(&mut self, lines: &[WorldLine]) -> Result<(), DrawError> {
            self.lines.extend_from_slice(lines);
            Ok(())
        }

        fn beam(&mut self, _: &WorldBeam) -> Result<(), DrawError> {
            Ok(())
        }

        fn text(&mut self, _: &WorldText) -> Result<(), DrawError> {
            Ok(())
        }
    }

    #[test]
    fn every_ring_is_drawn_at_the_feet() {
        let mut draw = Recorder::default();
        draw_rings(&mut draw, [0.0, 64.0, 0.0], &RangeVisualizer::default());
        assert!(draw.lines.is_empty());

        let vis = RangeVisualizer {
            rings: vec![RangeRing::totem(), RangeRing::aura()],
        };
        draw_rings(&mut draw, [0.0, 64.0, 0.0], &vis);
        assert_eq!(draw.lines.len(), 2 * RING_SEGMENTS);
        assert_eq!(
            draw.lines[0],
            WorldLine::new(
                [12.0, 64.1, 0.0],
                circle_segments([0.0, 64.1, 0.0], 12.0, RING_SEGMENTS)[0].1,
                0xFF55_FF55,
                RING_WIDTH,
                WorldDepth::Tested
            )
        );
    }

    #[test]
    fn range_arguments_are_parsed() {
        assert_eq!(parse_range_arg(" 12 "), Ok(Some(12.0)));
        assert_eq!(parse_range_arg("7.5"), Ok(Some(7.5)));
        assert_eq!(parse_range_arg("OFF"), Ok(None));
        for arg in ["", "far", "0", "-3", "129", "inf", "NaN"] {
            assert!(parse_range_arg(arg).is_err(), "{arg}");
        }
    }
}
