//! The tracked quest's waypoint, the compass line towards a waypoint, and the discoveries kept
//! from one session to the next.

use std::io;
use std::path::{Path, PathBuf};

use crate::core::quests::{Discovery, DiscoveryKind, DiscoveryTracker};
use crate::core::state::WynnState;
use crate::core::text_strip::clean;
use crate::core::waypoints::{Waypoint, WaypointStore};
use crate::features::config_store;

const FILE_NAME: &str = "discoveries.toml";

/// The height of a quest waypoint whose objective names none.
const DEFAULT_HEIGHT: i32 = 64;

/// Where a target is, seen from the player.
#[derive(Clone, Debug, PartialEq)]
pub struct CompassReading {
    pub target_name: String,
    /// In blocks, ignoring height.
    pub distance: f64,
    /// One of the eight points of the compass, from the player to the target.
    pub cardinal: &'static str,
    /// Where the target is relative to where the player looks: `▲` ahead, `▶` right...
    pub relative_arrow: &'static str,
    /// Degrees clockwise from north, from 0 up to but excluding 360.
    pub bearing_deg: f32,
}

/// Reads the compass from `player_pos` (x, y, z) and Minecraft's yaw: 0 is south (+Z), 90 west,
/// 180 north and -90 east. The yaw is not limited to one turn.
pub fn compute_compass(
    player_pos: [f64; 3],
    player_yaw_deg: f32,
    target: &Waypoint,
) -> CompassReading {
    const CARDINALS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    // Clockwise from straight ahead.
    const ARROWS: [&str; 8] = ["▲", "◥", "▶", "◢", "▼", "◣", "◀", "◤"];

    let [x, _, z] = player_pos;
    let (dx, dz) = (f64::from(target.x) - x, f64::from(target.z) - z);
    // The yaw a player looking at the target would have.
    let target_yaw = (-dx).atan2(dz).to_degrees();
    let bearing = (target_yaw + 180.0).rem_euclid(360.0);
    let turn = (target_yaw - f64::from(player_yaw_deg)).rem_euclid(360.0);
    let octant = |degrees: f64| ((degrees + 22.5) / 45.0) as usize % 8;

    CompassReading {
        target_name: target.name.clone(),
        distance: target.horizontal_distance_to(x, z),
        cardinal: CARDINALS[octant(bearing)],
        relative_arrow: ARROWS[octant(turn)],
        bearing_deg: bearing as f32,
    }
}

/// `▶ Quest Name (142m SE)`.
pub fn format_compass_line(reading: &CompassReading) -> String {
    format!(
        "{} {} ({} {})",
        reading.relative_arrow,
        reading.target_name,
        Waypoint::format_distance(reading.distance),
        reading.cardinal
    )
}

/// What the compass points to: the quest's waypoint, or else the nearest of the player's own.
pub fn compass_target(waypoints: &WaypointStore, [x, _, z]: [f64; 3]) -> Option<&Waypoint> {
    let quest = waypoints.quest.as_ref().filter(|quest| quest.enabled);
    quest.or_else(|| {
        let own = waypoints.custom.iter().filter(|wp| wp.enabled);
        own.min_by(|a, b| {
            let [a, b] = [a, b].map(|wp| wp.horizontal_distance_to(x, z));
            a.total_cmp(&b)
        })
    })
}

/// The quest waypoint's keeper and the discoveries found so far.
#[derive(Debug, Default)]
pub struct QuestCompass {
    discoveries: DiscoveryTracker,
    /// The file the discoveries are kept in; None keeps them in memory only.
    path: Option<PathBuf>,
    save_error: Option<String>,
    /// Whether the store's quest waypoint was set from here.
    owns_waypoint: bool,
}

impl QuestCompass {
    /// Keeps nothing on disk.
    #[cfg(test)]
    fn new() -> Self {
        Self::default()
    }

    /// The discoveries of the user's configuration directory.
    pub fn load() -> Self {
        Self::open(config_store::data_dir().join(FILE_NAME))
    }

    /// The discoveries of the file at `path`, which new ones are saved to. A file that can't be
    /// read is left as it is.
    pub fn open(path: PathBuf) -> Self {
        match load_from(&path) {
            Ok(discoveries) => Self {
                discoveries,
                path: Some(path),
                ..Self::default()
            },
            Err(error) => Self {
                save_error: Some(error.to_string()),
                ..Self::default()
            },
        }
    }

    /// Puts the quest waypoint where the tracked objective says, and removes the one set here
    /// once no position is named. Returns whether `waypoints` changed.
    pub fn sync_quest_waypoint(
        &mut self,
        state: &WynnState,
        waypoints: &mut WaypointStore,
    ) -> bool {
        let target = state
            .tracked_quest()
            .and_then(|quest| Some((quest.coords?, &quest.name)));
        let Some((at, name)) = target else {
            let remove = self.owns_waypoint && waypoints.quest.is_some();
            if remove {
                waypoints.clear_quest();
            }
            self.owns_waypoint = false;
            return remove;
        };
        let y = at.y.unwrap_or(DEFAULT_HEIGHT);
        self.owns_waypoint = true;
        let same = waypoints
            .quest
            .as_ref()
            .is_some_and(|old| old.name == *name && (old.x, old.y, old.z) == (at.x, y, at.z));
        if !same {
            waypoints.set_quest(name.clone(), at.x, y, at.z);
        }
        !same
    }

    /// Records the discovery a chat line announces, if it is a new one. Lines said by players
    /// must not open with their text, as [`DiscoveryTracker::observe_chat`] expects.
    pub fn on_chat(&mut self, line: &str) -> Option<Discovery> {
        let found = self.discoveries.observe_chat(&canonical(line));
        self.persist(found)
    }

    /// Records the discovery a title announces, if it is a new one.
    pub fn on_title(&mut self, title: &str, subtitle: &str) -> Option<Discovery> {
        let found = self
            .discoveries
            .observe_title(&canonical(title), &canonical(subtitle));
        self.persist(found)
    }

    /// The discoveries found so far.
    pub fn discoveries(&self) -> &DiscoveryTracker {
        &self.discoveries
    }

    /// The lines of `/wynn quests`.
    pub fn format_quests(&self, state: &WynnState) -> Vec<String> {
        let Some(quest) = state.tracked_quest() else {
            return vec!["No tracked quest".to_owned()];
        };
        let mut lines = vec![format!("Tracked: {}", quest.name)];
        if !quest.objective.is_empty() {
            lines.push(format!("Objective: {}", quest.objective));
        }
        if let Some(at) = quest.coords {
            lines.push(match at.y {
                Some(y) => format!("Location: {}, {y}, {}", at.x, at.z),
                None => format!("Location: {}, {}", at.x, at.z),
            });
        }
        lines
    }

    /// The lines of `/wynn discoveries`.
    pub fn format_discoveries(&self) -> Vec<String> {
        let tracker = &self.discoveries;
        let mut lines = if tracker.count() == 0 {
            vec!["No discoveries yet".to_owned()]
        } else {
            vec![format!(
                "Discoveries: {} ({} territory, {} world, {} secret)",
                tracker.count(),
                tracker.count_of(DiscoveryKind::Territory),
                tracker.count_of(DiscoveryKind::World),
                tracker.count_of(DiscoveryKind::Secret),
            )]
        };
        lines.extend(
            tracker
                .discoveries()
                .iter()
                .map(|found| format!("[{}] {}", kind_label(found.kind), found.name)),
        );
        if let Some(error) = &self.save_error {
            lines.push(format!("Discoveries are not being saved: {error}"));
        }
        lines
    }

    fn persist(&mut self, found: Option<Discovery>) -> Option<Discovery> {
        if found.is_some()
            && let Some(path) = &self.path
        {
            self.save_error = save_to(path, &self.discoveries)
                .err()
                .map(|error| error.to_string());
        }
        found
    }
}

/// Rewrites the headings [`DiscoveryTracker`] doesn't know into one it does:
/// `[New Discovery] Name`, `New Discovery: Name` and `Territory Discovery`.
fn canonical(line: &str) -> String {
    const ALIASES: [&str; 2] = ["new discovery", "territory discovery"];
    const HEADING: &str = "Territory Discovered";

    let line = clean(line);
    let is_alias = |heading: &str| {
        let heading = heading.trim_matches(|c: char| !c.is_alphanumeric());
        ALIASES
            .iter()
            .any(|alias| heading.eq_ignore_ascii_case(alias))
    };
    // A heading alone, as a title shows it.
    if is_alias(&line) {
        return HEADING.to_owned();
    }
    let split = line.split_once(':').or_else(|| {
        line.trim_start()
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
    });
    match split {
        Some((heading, name)) if is_alias(heading) => {
            format!("{HEADING}: {}", name.trim_start_matches([':', ' ']))
        }
        _ => line,
    }
}

fn kind_id(kind: DiscoveryKind) -> &'static str {
    match kind {
        DiscoveryKind::Territory => "territory",
        DiscoveryKind::World => "world",
        DiscoveryKind::Secret => "secret",
    }
}

fn kind_label(kind: DiscoveryKind) -> &'static str {
    match kind {
        DiscoveryKind::Territory => "Territory",
        DiscoveryKind::World => "World",
        DiscoveryKind::Secret => "Secret",
    }
}

/// The discoveries saved at `path`, none if there is no file. Entries that make no sense are
/// skipped.
pub fn load_from(path: &Path) -> io::Result<DiscoveryTracker> {
    match std::fs::read_to_string(path) {
        Ok(toml) => Ok(from_toml(&toml)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(DiscoveryTracker::new()),
        Err(error) => Err(error),
    }
}

/// Saves the discoveries at `path`, creating its directory.
pub fn save_to(path: &Path, tracker: &DiscoveryTracker) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Written aside first, so that a crash doesn't leave half a history.
    let partial = path.with_extension("toml.tmp");
    std::fs::write(&partial, to_toml(tracker))?;
    std::fs::rename(partial, path)
}

/// One `[[discovery]]` table per entry. Names are free of control characters, having been
/// cleaned, so only quotes and backslashes are escaped.
fn to_toml(tracker: &DiscoveryTracker) -> String {
    tracker
        .discoveries()
        .iter()
        .map(|found| {
            let name = found.name.replace('\\', "\\\\").replace('"', "\\\"");
            format!(
                "[[discovery]]\nkind = \"{}\"\nname = \"{name}\"\n\n",
                kind_id(found.kind)
            )
        })
        .collect()
}

/// Reads what [`to_toml`] writes.
fn from_toml(toml: &str) -> DiscoveryTracker {
    let mut tracker = DiscoveryTracker::new();
    let mut kind = None;
    for line in toml.lines().map(str::trim) {
        if line == "[[discovery]]" {
            kind = None;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value
            .trim()
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'));
        let Some(value) = value else {
            continue;
        };
        match key.trim() {
            "kind" => {
                kind = [
                    DiscoveryKind::Territory,
                    DiscoveryKind::World,
                    DiscoveryKind::Secret,
                ]
                .into_iter()
                .find(|&kind| kind_id(kind) == value);
            }
            // The tracker only records announcements, so one is made of the entry.
            "name" => {
                if let Some(kind) = kind.take() {
                    let heading = format!("{} Discovered", kind_label(kind));
                    tracker.observe_title(&heading, &unescape(value));
                }
            }
            _ => {}
        }
    }
    tracker
}

fn unescape(value: &str) -> String {
    let mut chars = value.chars();
    std::iter::from_fn(|| match chars.next()? {
        '\\' => chars.next(),
        c => Some(c),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::sidebar::{self, Sidebar};
    use crate::core::state::Connection;
    use crate::core::waypoints::WaypointKind;

    fn on_wynn() -> WynnState {
        let mut state = WynnState::default();
        state.set_connection(Connection::from_address(Some("play.wynncraft.com")));
        state
    }

    fn track(state: &mut WynnState, name: &str, task: &str) {
        state.update_sidebar(sidebar::parse(&["Tracked Quest:", name, task]));
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_quest_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn at(x: i32, z: i32) -> Waypoint {
        Waypoint::new("Goal", x, 64, z, WaypointKind::Quest)
    }

    #[test]
    fn quest_waypoint_follows_the_objective() {
        let (mut compass, mut store) = (QuestCompass::new(), WaypointStore::default());
        let mut state = on_wynn();
        assert!(!compass.sync_quest_waypoint(&state, &mut store));

        track(&mut state, "Envoy", "Go to [1, 2, 3]");
        assert!(compass.sync_quest_waypoint(&state, &mut store));
        assert_eq!(
            store.quest,
            Some(Waypoint::new("Envoy", 1, 2, 3, WaypointKind::Quest))
        );
        // The same objective changes nothing, not even a waypoint the player disabled.
        store.quest.as_mut().unwrap().enabled = false;
        assert!(!compass.sync_quest_waypoint(&state, &mut store));
        assert!(!store.quest.as_ref().unwrap().enabled);

        track(&mut state, "Envoy", "Meet them at 10, -20");
        assert!(compass.sync_quest_waypoint(&state, &mut store));
        let quest = store.quest.as_ref().unwrap();
        assert_eq!((quest.x, quest.y, quest.z), (10, DEFAULT_HEIGHT, -20));

        track(&mut state, "Envoy", "Talk to the king");
        assert!(compass.sync_quest_waypoint(&state, &mut store));
        assert_eq!(store.quest, None);
        assert!(!compass.sync_quest_waypoint(&state, &mut store));
    }

    #[test]
    fn quest_waypoint_is_set_with_the_hud_off_and_other_lines_around() {
        let (mut compass, mut store) = (QuestCompass::new(), WaypointStore::default());
        let mut state = on_wynn();
        state.set_hud_enabled(false);
        state.update_action_bar(Some("❤ 10/20 5 N -6 ✺ 5/10"));
        track(&mut state, "Envoy", "Go to [1, 2, 3]");
        assert!(state.hud().is_none());
        assert!(compass.sync_quest_waypoint(&state, &mut store));
        assert_eq!(store.quest.as_ref().unwrap().name, "Envoy");

        state.update_sidebar(Sidebar::default());
        assert!(compass.sync_quest_waypoint(&state, &mut store));
        assert_eq!(store.quest, None);
    }

    #[test]
    fn a_quest_waypoint_set_elsewhere_is_kept() {
        let mut store = WaypointStore::default();
        store.set_quest("Other".to_owned(), 0, 0, 0);
        assert!(!QuestCompass::new().sync_quest_waypoint(&on_wynn(), &mut store));
        assert!(store.quest.is_some());
    }

    #[test]
    fn cardinals_follow_minecraft_axes() {
        for (x, z, cardinal, bearing) in [
            (0, 10, "S", 180.0),
            (-10, 0, "W", 270.0),
            (0, -10, "N", 0.0),
            (10, 0, "E", 90.0),
            (10, 10, "SE", 135.0),
            (-10, -10, "NW", 315.0),
        ] {
            let reading = compute_compass([0.0, 0.0, 0.0], 0.0, &at(x, z));
            assert_eq!(reading.cardinal, cardinal);
            assert!((reading.bearing_deg - bearing).abs() < 0.01, "{cardinal}");
        }
    }

    #[test]
    fn arrows_are_relative_to_the_yaw() {
        // The target is south of the player.
        for (yaw, arrow) in [
            (0.0, "▲"),
            (90.0, "◀"),
            (180.0, "▼"),
            (-180.0, "▼"),
            (-90.0, "▶"),
            (270.0, "▶"),
            (360.0 * 3.0, "▲"),
            (-45.0, "◥"),
            (-22.0, "▲"),
            (-23.0, "◥"),
        ] {
            let reading = compute_compass([0.0, 0.0, 0.0], yaw, &at(0, 10));
            assert_eq!(reading.relative_arrow, arrow, "{yaw}");
        }
    }

    #[test]
    fn the_compass_points_to_the_quest_or_the_nearest_own_waypoint() {
        let mut store = WaypointStore::default();
        let target = |store: &WaypointStore| {
            compass_target(store, [0.0, 64.0, 0.0]).map(|waypoint| waypoint.name.clone())
        };
        assert_eq!(target(&store), None);
        for (name, x, enabled) in [("Far", 90, true), ("Near", -20, true), ("Off", 1, false)] {
            let mut waypoint = Waypoint::new(name, x, 64, 0, WaypointKind::Custom);
            waypoint.enabled = enabled;
            store.add_custom(waypoint);
        }
        assert_eq!(target(&store).as_deref(), Some("Near"));
        store.set_quest("Envoy".to_owned(), 5000, 64, 0);
        assert_eq!(target(&store).as_deref(), Some("Envoy"));
    }

    #[test]
    fn compass_line_ignores_height() {
        let reading = compute_compass([0.0, 200.0, 0.0], -90.0, &at(100, 101));
        assert_eq!(format_compass_line(&reading), "◥ Goal (142m SE)");
    }

    #[test]
    fn reads_every_discovery_announcement() {
        let mut compass = QuestCompass::new();
        for line in [
            "§6[New Discovery] §fAlpha",
            "[New Discovery]: Beta",
            "§eTerritory Discovery: §fGamma (+5 XP)",
            "World Discovery: Delta",
            "Secret Discovery: Epsilon",
        ] {
            assert!(compass.on_chat(line).is_some(), "{line}");
        }
        assert!(compass.on_title("§6[New Discovery]", "Zeta").is_some());
        assert!(compass.on_title("Territory Discovery", "Eta").is_some());
        assert!(compass.on_title("Territory Discovery", "Alpha").is_none());
        assert!(compass.on_chat("Bob: [New Discovery] Fake").is_none());
        assert!(compass.on_chat("[Bob] New Discovery: Fake").is_none());
        assert_eq!(compass.discoveries().count(), 7);
        assert_eq!(compass.discoveries().discoveries()[2].name, "Gamma");
    }

    #[test]
    fn discoveries_are_saved_and_loaded() {
        let dir = test_dir("round_trip");
        let path = dir.join("nested").join(FILE_NAME);
        let mut compass = QuestCompass::open(path.clone());
        compass.on_chat("Area Discovered: Ragni");
        compass.on_chat(r#"World Discovery: The "Old" \ Portal = [x]"#);
        compass.on_chat("Secret Discovery: Cave (East)");

        let reopened = QuestCompass::open(path.clone());
        assert_eq!(reopened.discoveries(), compass.discoveries());
        assert_eq!(reopened.discoveries().count(), 3);

        let copy = dir.join("copy.toml");
        save_to(&copy, compass.discoveries()).unwrap();
        assert_eq!(&load_from(&copy).unwrap(), compass.discoveries());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_unreadable_file_is_not_overwritten() {
        let dir = test_dir("unreadable");
        let path = dir.join(FILE_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"\xFF").unwrap();
        let mut compass = QuestCompass::open(path.clone());
        assert!(compass.on_chat("Area Discovered: Ragni").is_some());
        assert_eq!(std::fs::read(&path).unwrap(), b"\xFF");
        assert!(compass.format_discoveries()[2].starts_with("Discoveries are not being saved"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chat_formatters() {
        let mut compass = QuestCompass::new();
        let mut state = on_wynn();
        assert_eq!(compass.format_quests(&state), ["No tracked quest"]);
        assert_eq!(compass.format_discoveries(), ["No discoveries yet"]);

        track(&mut state, "§fEnvoy", "§7Go to [1, 2, 3]");
        assert_eq!(
            compass.format_quests(&state),
            [
                "Tracked: Envoy",
                "Objective: Go to [1, 2, 3]",
                "Location: 1, 2, 3"
            ]
        );
        state.update_sidebar(sidebar::parse(&["Tracked Quest:", "Envoy"]));
        assert_eq!(compass.format_quests(&state), ["Tracked: Envoy"]);

        compass.on_chat("Area Discovered: Ragni");
        compass.on_chat("Secret Discovery: Cave");
        assert_eq!(
            compass.format_discoveries(),
            [
                "Discoveries: 2 (1 territory, 0 world, 1 secret)",
                "[Territory] Ragni",
                "[Secret] Cave",
            ]
        );
    }
}
