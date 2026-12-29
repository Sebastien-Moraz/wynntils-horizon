//! Small utilities: Streamer Mode redaction, the server uptime tracker, custom HUD InfoBoxes
//! and saved build loadouts.
//!
//! InfoBoxes and loadouts are TOML files of the configuration directory. Their parser never
//! fails: whatever it doesn't understand is skipped.

#![deny(unsafe_code)]

use std::borrow::Cow;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use crate::core::state::HudView;
use crate::features::config_store;

const HIDDEN_WORLD: &str = "WC??";
const HIDDEN_COORDS: &str = "???, ???, ???";
const HIDDEN_GUILD: &str = "[hidden]";
const INFOBOXES_FILE: &str = "infoboxes.toml";
const LOADOUTS_FILE: &str = "loadouts.toml";

/// Hides what could tell viewers where the player is. Each `hide_*` switch counts only while
/// `enabled` is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamerMode {
    pub enabled: bool,
    pub hide_world: bool,
    pub hide_coords: bool,
    pub hide_guild: bool,
}

impl Default for StreamerMode {
    /// Off, and hiding everything once switched on.
    fn default() -> Self {
        Self {
            enabled: false,
            hide_world: true,
            hide_coords: true,
            hide_guild: true,
        }
    }
}

impl StreamerMode {
    pub fn redact_world<'a>(&self, world: &'a str) -> &'a str {
        if self.enabled && self.hide_world {
            HIDDEN_WORLD
        } else {
            world
        }
    }

    pub fn redact_coords(&self, coords: &str) -> String {
        if self.enabled && self.hide_coords {
            HIDDEN_COORDS.to_owned()
        } else {
            coords.to_owned()
        }
    }

    pub fn redact_guild<'a>(&self, guild: &'a str) -> &'a str {
        if self.enabled && self.hide_guild {
            HIDDEN_GUILD
        } else {
            guild
        }
    }

    /// `text` with the player's own `world` hidden wherever it is a word of its own.
    pub fn redact_world_in<'a>(&self, text: &'a str, world: Option<&str>) -> Cow<'a, str> {
        let Some(world) = world.filter(|&world| self.redact_world(world) != world) else {
            return Cow::Borrowed(text);
        };
        let words: Vec<&str> = text
            .split(' ')
            .map(|word| {
                if word == world {
                    self.redact_world(word)
                } else {
                    word
                }
            })
            .collect();
        Cow::Owned(words.join(" "))
    }

    /// `view` without the player's `world` and the quest's position.
    pub fn redact_view<'a>(&self, view: &'a HudView, world: Option<&str>) -> Cow<'a, HudView> {
        if !self.enabled {
            return Cow::Borrowed(view);
        }
        let mut view = view.clone();
        if let Some(badge) = &mut view.badge {
            *badge = self.redact_world_in(badge, world).into_owned();
        }
        if self.hide_coords
            && let Some(quest) = &mut view.quest
        {
            quest.coords = None;
        }
        Cow::Owned(view)
    }
}

/// How long the player has been on the current world, and playing at all. Times are
/// milliseconds of any clock that doesn't go back. A new [`Default`] starts a new session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UptimeTracker {
    world: Option<String>,
    world_joined_ms: u64,
    session_start_ms: Option<u64>,
}

impl UptimeTracker {
    /// Records the world the player is on. Telling of the same world again keeps its time, and
    /// an empty name, as when none is known, changes nothing.
    pub fn on_world_change(&mut self, world: &str, now_ms: u64) {
        if world.is_empty() || self.world.as_deref() == Some(world) {
            return;
        }
        self.world = Some(world.to_owned());
        self.world_joined_ms = now_ms;
        self.session_start_ms.get_or_insert(now_ms);
    }

    pub fn world(&self) -> Option<&str> {
        self.world.as_deref()
    }

    /// The lines of `/wynn uptime`, the world hidden if `streamer` says so.
    pub fn format_uptime(&self, now_ms: u64, streamer: &StreamerMode) -> Vec<String> {
        let (Some(world), Some(start)) = (&self.world, self.session_start_ms) else {
            return vec!["Uptime: no world joined yet".to_owned()];
        };
        vec![
            format!(
                "World {}: {}",
                streamer.redact_world(world),
                format_duration(now_ms.saturating_sub(self.world_joined_ms))
            ),
            format!("Session: {}", format_duration(now_ms.saturating_sub(start))),
        ]
    }

    /// The time spent on the world, once one is known.
    pub fn time_on_world(&self, now_ms: u64) -> Option<String> {
        self.world.as_ref()?;
        Some(format_duration(now_ms.saturating_sub(self.world_joined_ms)))
    }
}

/// `45s`, `5m 03s` or `2h 07m`.
fn format_duration(ms: u64) -> String {
    let secs = ms / 1000;
    let (hours, minutes, seconds) = (secs / 3600, secs / 60 % 60, secs % 60);
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

/// The values a template can show; an unknown one shows as `?`. The texts are shown as given,
/// so the caller formats them and applies [`StreamerMode`] first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfoBoxVars {
    pub hp: Option<u32>,
    pub max_hp: Option<u32>,
    pub mana: Option<u32>,
    pub max_mana: Option<u32>,
    pub world: Option<String>,
    pub territory: Option<String>,
    pub emeralds: Option<String>,
    pub dps: Option<String>,
    pub coords: Option<String>,
    pub uptime: Option<String>,
}

impl InfoBoxVars {
    /// The text of a placeholder, or None if there is no placeholder of this name.
    fn value(&self, name: &str) -> Option<String> {
        let number = |n: Option<u32>| n.map(|n| n.to_string());
        let value = match name {
            "hp" => number(self.hp),
            "max_hp" => number(self.max_hp),
            "mana" => number(self.mana),
            "max_mana" => number(self.max_mana),
            "world" => self.world.clone(),
            "territory" => self.territory.clone(),
            "emeralds" => self.emeralds.clone(),
            "dps" => self.dps.clone(),
            "coords" => self.coords.clone(),
            "uptime" => self.uptime.clone(),
            _ => return None,
        };
        Some(value.unwrap_or_else(|| "?".to_owned()))
    }
}

/// Fills the `{name}` placeholders of a template. Other braces stay as written, and the values
/// are not expanded in turn.
pub fn render_template(tpl: &str, vars: &InfoBoxVars) -> String {
    let mut out = String::with_capacity(tpl.len());
    let mut rest = tpl;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let placeholder = rest
            .find('}')
            .and_then(|close| Some((close, vars.value(&rest[1..close])?)));
        match placeholder {
            Some((close, value)) => {
                out.push_str(&value);
                rest = &rest[close + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// One custom line of the HUD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfoBox {
    pub name: String,
    pub template: String,
}

/// The InfoBoxes of the player, in the order they were added. Names ignore ASCII case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfoBoxStore {
    boxes: Vec<InfoBox>,
}

impl InfoBoxStore {
    pub fn path() -> PathBuf {
        config_store::data_dir().join(INFOBOXES_FILE)
    }

    pub fn boxes(&self) -> &[InfoBox] {
        &self.boxes
    }

    /// Adds an InfoBox, or replaces the one of the same name.
    pub fn set(&mut self, name: &str, template: &str) {
        let new = InfoBox {
            name: name.to_owned(),
            template: template.to_owned(),
        };
        match self
            .boxes
            .iter_mut()
            .find(|b| b.name.eq_ignore_ascii_case(name))
        {
            Some(old) => *old = new,
            None => self.boxes.push(new),
        }
    }

    /// Returns whether there was an InfoBox of this name.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.boxes.len();
        self.boxes.retain(|b| !b.name.eq_ignore_ascii_case(name));
        self.boxes.len() != before
    }

    /// The saved InfoBoxes, or none if the file is missing or can't be read.
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map_or_else(|_| Self::default(), |toml| Self::from_toml(&toml))
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        write_file(path, &self.to_toml())
    }

    fn to_toml(&self) -> String {
        let mut out = String::from("# Wynntils Horizon InfoBoxes\n");
        for InfoBox { name, template } in &self.boxes {
            // Writing to a `String` can't fail.
            let _ = write!(
                out,
                "\n[[infoboxes]]\nname = {}\ntemplate = {}\n",
                quote(name),
                quote(template)
            );
        }
        out
    }

    fn from_toml(input: &str) -> Self {
        let mut store = Self::default();
        for table in tables(input) {
            if table.header == "infoboxes"
                && let (Some(name), Some(template)) = (table.get("name"), table.get("template"))
            {
                store.set(name, template);
            }
        }
        store
    }
}

/// A named snapshot of the gear worn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildLoadout {
    pub name: String,
    pub class: String,
    /// Slot and item names, such as `("Helmet", "Cumulonimbus")`.
    pub slots: Vec<(String, String)>,
}

/// The loadouts of the player, in the order they were added. Names ignore ASCII case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadoutStore {
    loadouts: Vec<BuildLoadout>,
}

impl LoadoutStore {
    pub fn path() -> PathBuf {
        config_store::data_dir().join(LOADOUTS_FILE)
    }

    pub fn get(&self, name: &str) -> Option<&BuildLoadout> {
        self.loadouts
            .iter()
            .find(|l| l.name.eq_ignore_ascii_case(name))
    }

    /// Adds a loadout, or replaces the one of the same name.
    pub fn insert(&mut self, loadout: BuildLoadout) {
        match self
            .loadouts
            .iter_mut()
            .find(|l| l.name.eq_ignore_ascii_case(&loadout.name))
        {
            Some(old) => *old = loadout,
            None => self.loadouts.push(loadout),
        }
    }

    /// Returns whether there was a loadout of this name.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.loadouts.len();
        self.loadouts.retain(|l| !l.name.eq_ignore_ascii_case(name));
        self.loadouts.len() != before
    }

    pub fn format_list(&self) -> Vec<String> {
        if self.loadouts.is_empty() {
            return vec!["No saved loadouts".to_owned()];
        }
        let mut lines = vec![format!("Loadouts ({}):", self.loadouts.len())];
        lines.extend(
            self.loadouts
                .iter()
                .map(|l| format!("- {} ({})", l.name, l.class)),
        );
        lines
    }

    pub fn format_detail(&self, name: &str) -> Vec<String> {
        let Some(loadout) = self.get(name) else {
            return vec![format!("No loadout named {name}")];
        };
        let mut lines = vec![format!("{} ({})", loadout.name, loadout.class)];
        lines.extend(
            loadout
                .slots
                .iter()
                .map(|(slot, item)| format!("{slot}: {item}")),
        );
        lines
    }

    /// The saved loadouts, or none if the file is missing or can't be read.
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map_or_else(|_| Self::default(), |toml| Self::from_toml(&toml))
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        write_file(path, &self.to_toml())
    }

    fn to_toml(&self) -> String {
        let mut out = String::from("# Wynntils Horizon build loadouts\n");
        // Writing to a `String` can't fail.
        for loadout in &self.loadouts {
            let _ = write!(
                out,
                "\n[[loadouts]]\nname = {}\nclass = {}\n",
                quote(&loadout.name),
                quote(&loadout.class)
            );
            for (slot, item) in &loadout.slots {
                let _ = write!(
                    out,
                    "\n[[loadouts.slots]]\nslot = {}\nitem = {}\n",
                    quote(slot),
                    quote(item)
                );
            }
        }
        out
    }

    fn from_toml(input: &str) -> Self {
        let mut loadouts: Vec<BuildLoadout> = Vec::new();
        // Whether slot tables belong to the last loadout: not if its own table was dropped.
        let mut open = false;
        for table in tables(input) {
            match table.header.as_str() {
                "loadouts" => {
                    open = false;
                    if let Some(name) = table.get("name") {
                        loadouts.push(BuildLoadout {
                            name: name.to_owned(),
                            class: table.get("class").unwrap_or_default().to_owned(),
                            slots: Vec::new(),
                        });
                        open = true;
                    }
                }
                "loadouts.slots" if open => {
                    if let (Some(loadout), Some(slot), Some(item)) =
                        (loadouts.last_mut(), table.get("slot"), table.get("item"))
                    {
                        loadout.slots.push((slot.to_owned(), item.to_owned()));
                    }
                }
                _ => {}
            }
        }
        let mut store = Self::default();
        for loadout in loadouts {
            store.insert(loadout);
        }
        store
    }
}

fn write_file(path: &Path, content: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, content)
}

/// One `[[header]]` table and its string settings.
struct Table {
    header: String,
    values: Vec<(String, String)>,
}

impl Table {
    fn get(&self, key: &str) -> Option<&str> {
        let (_, value) = self.values.iter().find(|(k, _)| k == key)?;
        Some(value)
    }
}

/// The array tables of a document. Other tables and values that aren't strings are skipped.
fn tables(input: &str) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    let mut in_table = false;
    for line in input.trim_start_matches('\u{FEFF}').lines().map(str::trim) {
        if line.starts_with('[') {
            let header = line
                .strip_prefix("[[")
                .and_then(|rest| rest.split_once("]]"));
            in_table = header.is_some();
            if let Some((header, _)) = header {
                tables.push(Table {
                    header: header.trim().to_owned(),
                    values: Vec::new(),
                });
            }
        } else if in_table
            && let Some((key, value)) = line.split_once('=')
            && let Some(value) = unquote(value.trim())
            && let Some(table) = tables.last_mut()
        {
            table.values.push((key.trim().to_owned(), value));
        }
    }
    tables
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
                // Writing to a `String` can't fail.
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A `"basic"` or `'literal'` string, possibly followed by a comment.
fn unquote(value: &str) -> Option<String> {
    let (out, rest) = if let Some(literal) = value.strip_prefix('\'') {
        let (text, rest) = literal.split_once('\'')?;
        (text.to_owned(), rest)
    } else {
        let mut chars = value.strip_prefix('"')?.chars();
        let mut out = String::new();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => out.push(match chars.next()? {
                    c @ ('"' | '\\') => c,
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'u' => {
                        let hex: String = chars.by_ref().take(4).collect();
                        char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                    }
                    _ => return None,
                }),
                c => out.push(c),
            }
        }
        (out, chars.as_str())
    };
    let rest = rest.trim_start();
    (rest.is_empty() || rest.starts_with('#')).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of this test's own, not created yet.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_streamer_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn streamer_mode_redacts_only_what_is_switched_on() {
        let mut mode = StreamerMode::default();
        assert_eq!(mode.redact_world("WC12"), "WC12");
        assert_eq!(mode.redact_coords("1, 2, 3"), "1, 2, 3");
        assert_eq!(mode.redact_guild("Avicia"), "Avicia");

        mode.enabled = true;
        assert_eq!(mode.redact_world("WC12"), "WC??");
        assert_eq!(mode.redact_coords("1, 2, 3"), HIDDEN_COORDS);
        assert_eq!(mode.redact_guild("Avicia"), HIDDEN_GUILD);

        mode.hide_world = false;
        mode.hide_coords = false;
        mode.hide_guild = false;
        assert_eq!(mode.redact_world("WC12"), "WC12");
        assert_eq!(mode.redact_coords("1, 2, 3"), "1, 2, 3");
        assert_eq!(mode.redact_guild("Avicia"), "Avicia");
    }

    #[test]
    fn uptime_restarts_with_the_world_and_keeps_the_session() {
        let mut uptime = UptimeTracker::default();
        uptime.on_world_change("", 500);
        assert_eq!(uptime.time_on_world(1_000), None);
        assert_eq!(
            uptime.format_uptime(1_000, &StreamerMode::default()),
            ["Uptime: no world joined yet"]
        );

        uptime.on_world_change("WC12", 1_000);
        uptime.on_world_change("WC12", 30_000);
        assert_eq!(uptime.time_on_world(46_000).as_deref(), Some("45s"));

        uptime.on_world_change("EU5", 3_601_000);
        uptime.on_world_change("", 3_700_000);
        assert_eq!(uptime.world(), Some("EU5"));
        assert_eq!(
            uptime.format_uptime(3_904_000, &StreamerMode::default()),
            ["World EU5: 5m 03s", "Session: 1h 05m"]
        );
        // A time before the join counts as none.
        assert_eq!(uptime.time_on_world(0).as_deref(), Some("0s"));
    }

    #[test]
    fn templates_fill_known_placeholders() {
        let vars = InfoBoxVars {
            hp: Some(90),
            max_hp: Some(120),
            mana: Some(7),
            max_mana: Some(9),
            world: Some("WC12".into()),
            territory: Some("{hp}".into()),
            emeralds: Some("2 LE".into()),
            dps: Some("1.5k".into()),
            coords: Some("1, 2, 3".into()),
            uptime: Some("45s".into()),
        };
        assert_eq!(
            render_template("HP {hp}/{max_hp} | {world} | {emeralds}", &vars),
            "HP 90/120 | WC12 | 2 LE"
        );
        // Values are not expanded again.
        assert_eq!(
            render_template(
                "{mana}/{max_mana} {territory} {dps} {coords} {uptime}",
                &vars
            ),
            "7/9 {hp} 1.5k 1, 2, 3 45s"
        );
        assert_eq!(
            render_template("é {nope} {{hp}} {} } {hp", &vars),
            "é {nope} {90} {} } {hp"
        );
        assert_eq!(
            render_template("{hp} {world}", &InfoBoxVars::default()),
            "? ?"
        );
    }

    #[test]
    fn infoboxes_round_trip() {
        let dir = test_dir("infoboxes");
        let path = dir.join("nested").join(INFOBOXES_FILE);
        assert_eq!(InfoBoxStore::load_from(&path), InfoBoxStore::default());

        let mut store = InfoBoxStore::default();
        store.set("vitals", "HP {hp}");
        store.set("odd \"name\"", "a # b = \\ \n [[infoboxes]] é");
        store.set("Vitals", "HP {hp}/{max_hp}");
        assert_eq!(store.boxes().len(), 2);
        store.save_to(&path).unwrap();
        assert_eq!(InfoBoxStore::load_from(&path), store);

        assert!(store.remove("VITALS"));
        assert!(!store.remove("vitals"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hand_written_infoboxes_are_read_and_bad_ones_skipped() {
        let store = InfoBoxStore::from_toml(
            "[[infoboxes]] # mine\nname = 'a' # first\ntemplate = '{world} \\o/'\n\
             [[infoboxes]]\nname = \"no template\"\n\
             [other]\nname = \"b\"\ntemplate = \"c\"\n",
        );
        assert_eq!(
            store.boxes(),
            [InfoBox {
                name: "a".into(),
                template: "{world} \\o/".into()
            }]
        );
    }

    #[test]
    fn loadouts_persist_and_format() {
        let dir = test_dir("loadouts");
        let path = dir.join(LOADOUTS_FILE);
        let mut store = LoadoutStore::load_from(&path);
        assert_eq!(store.format_list(), ["No saved loadouts"]);

        store.insert(BuildLoadout {
            name: "Raid".into(),
            class: "Mage".into(),
            slots: vec![
                ("Helmet".into(), "Old".into()),
                ("Ring1".into(), "Moon Pool \"Circlet\"".into()),
                ("Ring2".into(), "Moon Pool \"Circlet\"".into()),
            ],
        });
        store.insert(BuildLoadout {
            name: "Empty".into(),
            class: "Archer".into(),
            slots: Vec::new(),
        });
        store.save_to(&path).unwrap();
        assert_eq!(LoadoutStore::load_from(&path), store);

        assert_eq!(
            store.format_list(),
            ["Loadouts (2):", "- Raid (Mage)", "- Empty (Archer)"]
        );
        assert_eq!(
            store.format_detail("raid"),
            [
                "Raid (Mage)",
                "Helmet: Old",
                "Ring1: Moon Pool \"Circlet\"",
                "Ring2: Moon Pool \"Circlet\"",
            ]
        );
        assert_eq!(store.format_detail("x"), ["No loadout named x"]);
        assert!(store.remove("RAID"));
        assert_eq!(store.get("Raid"), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn slots_of_a_dropped_loadout_go_to_no_other() {
        let store = LoadoutStore::from_toml(
            "[[loadouts]]\nname = \"a\"\n[[loadouts]]\nclass = \"Mage\"\n\
             [[loadouts.slots]]\nslot = \"Helmet\"\nitem = \"x\"\n",
        );
        assert_eq!(store.get("a").unwrap().slots, []);
    }

    #[test]
    fn streamer_mode_hides_the_world_in_every_text() {
        let on = StreamerMode {
            enabled: true,
            ..StreamerMode::default()
        };
        let off = StreamerMode::default();
        let bombs = "Bombs: 2 | Loot WC1 9m 05s";
        assert_eq!(off.redact_world_in(bombs, Some("WC1")), bombs);
        assert_eq!(
            on.redact_world_in(bombs, Some("WC1")),
            "Bombs: 2 | Loot WC?? 9m 05s"
        );
        // Another world, or none known.
        assert_eq!(on.redact_world_in(bombs, Some("WC12")), bombs);
        assert_eq!(on.redact_world_in(bombs, None), bombs);

        let mut uptime = UptimeTracker::default();
        uptime.on_world_change("WC1", 0);
        assert_eq!(uptime.format_uptime(5_000, &on)[0], "World WC??: 5s");

        let view = HudView {
            badge: Some("WC1 | A quest".into()),
            quest: Some(crate::core::quests::TrackedQuest::new(
                "A quest",
                "Go to [10, 64, -20]",
            )),
            ..HudView::default()
        };
        assert_eq!(*off.redact_view(&view, Some("WC1")), view);
        let hidden = on.redact_view(&view, Some("WC1"));
        assert_eq!(hidden.badge.as_deref(), Some("WC?? | A quest"));
        assert_eq!(hidden.quest.as_ref().unwrap().coords, None);
    }
}
