//! What the mod knows of the player's session, and what the HUD shows of it.

use std::sync::Arc;

use super::actionbar::{
    self, Awakened, Coordinates, Gauge, Meter, PowderCharge, SpellCast, StyledActionBar,
};
use super::quests::{self, MiniQuestProgress};
use super::sidebar::{Sidebar, TrackedQuest};
use super::styled_text::StyledText;
use super::tab_list::{Character, CharacterClass, TabList};
use super::trackers::{LootrunState, RaidState};
use super::wynn_detect::{is_wynncraft, normalize_host};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    /// On the title screen, or in a world without an address (singleplayer).
    #[default]
    Offline,
    Other(String),
    Wynncraft(String),
}

impl Connection {
    pub fn from_address(address: Option<&str>) -> Self {
        match address {
            None => Self::Offline,
            Some(address) if is_wynncraft(address) => Self::Wynncraft(normalize_host(address)),
            Some(address) => Self::Other(normalize_host(address)),
        }
    }
}

/// What the server told of the game; dropped when the connection changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    pub health: Option<Gauge>,
    pub mana: Option<Gauge>,
    pub coordinates: Option<Coordinates>,
    pub spell: Option<SpellCast>,
    pub meter: Option<Meter>,
    pub powder: Option<PowderCharge>,
    pub awakened: Option<Awakened>,
    pub character: Option<Character>,
    pub quest: Option<TrackedQuest>,
    /// `quest` with the position its objective names.
    pub tracked: Option<quests::TrackedQuest>,
    pub mini_quest: Option<MiniQuestProgress>,
    pub territory: Option<String>,
    pub event: Option<String>,
    pub lootrun: Option<LootrunState>,
    pub raid: Option<RaidState>,
    tab_world: Option<String>,
    sidebar_world: Option<String>,
}

impl Session {
    /// The world's id. The tab list is Wynncraft's own word for it, so it wins.
    pub fn world(&self) -> Option<&str> {
        self.tab_world.as_deref().or(self.sidebar_world.as_deref())
    }

    /// Sample values, to look at the HUD away from Wynncraft.
    fn demo() -> Self {
        use super::actionbar::Click::{Left, Right};
        Self {
            health: Some(Gauge {
                current: 8_420,
                max: 12_500,
            }),
            mana: Some(Gauge {
                current: 96,
                max: 140,
            }),
            spell: Some(SpellCast([Some(Right), Some(Left), None])),
            quest: Some(TrackedQuest {
                kind: "Quest".into(),
                name: "Demo Quest".into(),
                task: String::new(),
            }),
            tab_world: Some("WC12".into()),
            ..Self::default()
        }
    }
}

/// One bar of the HUD, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: String,
    pub fraction: f32,
}

/// The HUD's texts, made when the state changes so that a frame only draws them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HudView {
    pub health: Option<Bar>,
    pub mana: Option<Bar>,
    pub spell: Option<String>,
    pub badge: Option<String>,
    pub tracker: Option<String>,
    pub meter: Option<Meter>,
    pub powder: Option<PowderCharge>,
    pub awakened: Option<Awakened>,
    pub quest: Option<quests::TrackedQuest>,
    pub mini_quest: Option<MiniQuestProgress>,
}

impl HudView {
    fn new(session: &Session) -> Self {
        let bar = |gauge: Gauge| Bar {
            label: format!("{}/{}", gauge.current, gauge.max),
            fraction: gauge.fraction(),
        };
        let quest = session.quest.as_ref().map(|quest| quest.name.as_str());
        let tracker = format_tracker(session.lootrun.as_ref(), session.raid.as_ref());
        Self {
            health: session.health.map(bar),
            mana: session.mana.map(bar),
            spell: session.spell.map(|spell| spell.to_string()),
            badge: match (session.world(), quest) {
                (Some(world), Some(quest)) => Some(format!("{world} | {quest}")),
                (Some(one), None) | (None, Some(one)) => Some(one.to_owned()),
                (None, None) => None,
            },
            tracker,
            meter: session.meter,
            powder: session.powder,
            awakened: session.awakened,
            quest: session.tracked.clone(),
            mini_quest: session.mini_quest.clone(),
        }
    }

    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// An action bar line, in the form it was given.
#[derive(Debug, PartialEq)]
enum ActionBarLine {
    Plain(String),
    Styled(StyledText),
}

#[derive(Debug)]
pub struct WynnState {
    connection: Connection,
    session: Session,
    hud_enabled: bool,
    demo_mode: bool,
    /// The action bar read last: the server repeats it, and it need not be parsed again.
    action_bar: Option<ActionBarLine>,
    hud: Option<Arc<HudView>>,
}

impl Default for WynnState {
    fn default() -> Self {
        Self {
            connection: Connection::default(),
            session: Session::default(),
            hud_enabled: true,
            demo_mode: false,
            action_bar: None,
            hud: None,
        }
    }
}

impl WynnState {
    #[cfg(test)]
    fn session(&self) -> &Session {
        &self.session
    }

    pub fn on_wynncraft(&self) -> bool {
        matches!(self.connection, Connection::Wynncraft(_))
    }

    pub fn hud_enabled(&self) -> bool {
        self.hud_enabled
    }

    pub fn set_hud_enabled(&mut self, on: bool) {
        self.hud_enabled = on;
        self.refresh_hud();
    }

    /// The current and maximum health, as last shown by the action bar.
    pub fn health(&self) -> Option<(u32, u32)> {
        let health = self.session.health?;
        Some((health.current, health.max))
    }

    /// The current and maximum mana, as last shown by the action bar.
    pub fn mana(&self) -> Option<(u32, u32)> {
        let mana = self.session.mana?;
        Some((mana.current, mana.max))
    }

    /// The spell being cast, while the action bar shows it.
    pub fn spell(&self) -> Option<SpellCast> {
        self.session.spell
    }

    /// The id of the world the player is in, such as `WC12`.
    pub fn world(&self) -> Option<&str> {
        self.session.world()
    }

    pub fn character_class(&self) -> Option<CharacterClass> {
        self.session.character.as_ref().and_then(|c| c.class)
    }

    /// The quest the sidebar shows as tracked, whether or not the HUD is on.
    pub fn tracked_quest(&self) -> Option<&quests::TrackedQuest> {
        self.session.tracked.as_ref()
    }

    pub fn update_trackers(&mut self, lootrun: Option<LootrunState>, raid: Option<RaidState>) {
        if !self.on_wynncraft() {
            return;
        }
        self.session.lootrun = lootrun;
        self.session.raid = raid;
        self.refresh_hud();
    }

    /// What the HUD shows now; None when it shows nothing.
    pub fn hud(&self) -> Option<Arc<HudView>> {
        self.hud.clone()
    }

    /// Follows the connection; a new one starts from an empty session. The HUD and demo
    /// switches are the player's, so they stay. Returns whether it changed.
    pub fn set_connection(&mut self, connection: Connection) -> bool {
        if self.connection == connection {
            return false;
        }
        self.connection = connection;
        self.session = Session::default();
        self.action_bar = None;
        self.refresh_hud();
        true
    }

    /// Reads the action bar shown now, None once it faded. Health and mana keep their last
    /// value when a line leaves them out; a spell lasts only as long as it is shown.
    pub fn update_action_bar(&mut self, raw: Option<&str>) {
        let line = raw.map(|raw| ActionBarLine::Plain(raw.to_owned()));
        self.read_action_bar(line);
    }

    /// [`Self::update_action_bar`] for a line that kept its fonts, which also tells the meters.
    /// They last only as long as they are shown, like a spell.
    pub fn update_action_bar_styled(&mut self, text: Option<&StyledText>) {
        let line = text.map(|text| ActionBarLine::Styled(text.clone()));
        self.read_action_bar(line);
    }

    fn read_action_bar(&mut self, line: Option<ActionBarLine>) {
        if !self.on_wynncraft() || self.action_bar == line {
            return;
        }
        let read = match &line {
            Some(ActionBarLine::Plain(raw)) => StyledActionBar {
                bar: actionbar::parse(raw),
                ..StyledActionBar::default()
            },
            Some(ActionBarLine::Styled(text)) => actionbar::parse_styled(text),
            None => StyledActionBar::default(),
        };
        self.action_bar = line;
        let bar = read.bar;
        let session = &mut self.session;
        session.health = bar.health.or(session.health);
        session.mana = bar.mana.or(session.mana);
        session.coordinates = bar.coordinates.or(session.coordinates);
        session.spell = bar.spell;
        session.meter = read.meter;
        session.powder = read.powder;
        session.awakened = read.awakened;
        self.refresh_hud();
    }

    pub fn update_sidebar(&mut self, sidebar: Sidebar) {
        if !self.on_wynncraft() {
            return;
        }
        let quest = sidebar.quest.as_ref();
        self.session.tracked = quest.map(quests::TrackedQuest::from_sidebar);
        self.session.mini_quest = quest
            .filter(|quest| quest.kind == "Mini-Quest")
            .and_then(|quest| MiniQuestProgress::parse(&quest.task));
        self.session.quest = sidebar.quest;
        self.session.territory = sidebar.territory;
        self.session.event = sidebar.event;
        self.session.sidebar_world = sidebar.world;
        self.refresh_hud();
    }

    pub fn update_tab_list(&mut self, tab_list: TabList) {
        if !self.on_wynncraft() {
            return;
        }
        self.session.tab_world = tab_list.world;
        self.session.character = tab_list.character;
        self.refresh_hud();
    }

    /// Switches the HUD and returns whether it is on now.
    pub fn toggle_hud(&mut self) -> bool {
        self.hud_enabled = !self.hud_enabled;
        self.refresh_hud();
        self.hud_enabled
    }

    pub fn set_demo_mode(&mut self, on: bool) {
        self.demo_mode = on;
        self.refresh_hud();
    }

    /// The lines of `/wynn status`.
    pub fn status(&self) -> Vec<String> {
        let on_off = |on| if on { "on" } else { "off" };
        let mut lines = vec![
            match &self.connection {
                Connection::Offline => "Not on a server".to_owned(),
                Connection::Other(host) => format!("Not on Wynncraft ({host})"),
                Connection::Wynncraft(host) => format!("On Wynncraft ({host})"),
            },
            format!(
                "HUD: {}, demo: {}",
                on_off(self.hud_enabled),
                on_off(self.demo_mode)
            ),
        ];
        let session = &self.session;
        let mut line = |label: &str, value: Option<String>| {
            if let Some(value) = value {
                lines.push(format!("{label}: {value}"));
            }
        };
        let gauge = |gauge: Gauge| format!("{}/{}", gauge.current, gauge.max);
        line("World", session.world().map(str::to_owned));
        line("Character", session.character.as_ref().and_then(describe));
        line("Health", session.health.map(gauge));
        line("Mana", session.mana.map(gauge));
        line(
            "Position",
            session.coordinates.map(|at| match at.y {
                Some(y) => format!("{}, {y}, {}", at.x, at.z),
                None => format!("{}, {}", at.x, at.z),
            }),
        );
        line("Spell", session.spell.map(|spell| spell.to_string()));
        line("Area", session.territory.clone());
        line("Event", session.event.clone());
        if let Some(quest) = &session.quest {
            line(&quest.kind, Some(quest.name.clone()));
            line("Task", Some(quest.task.clone()).filter(|t| !t.is_empty()));
        }
        lines
    }

    fn refresh_hud(&mut self) {
        let view = if !self.hud_enabled {
            HudView::default()
        } else if self.on_wynncraft() {
            HudView::new(&self.session)
        } else if self.demo_mode {
            HudView::new(&Session::demo())
        } else {
            HudView::default()
        };
        if self.hud.as_deref() != Some(&view) {
            self.hud = (!view.is_empty()).then(|| Arc::new(view));
        }
    }
}

fn format_tracker(lootrun: Option<&LootrunState>, raid: Option<&RaidState>) -> Option<String> {
    if let Some(lr) = lootrun.filter(|lr| lr.active) {
        let mut parts = vec![format!(
            "Lootrun {}/{}",
            lr.challenges_done, lr.challenges_total
        )];
        if lr.pulls > 0 {
            parts.push(format!("{} pulls", lr.pulls));
        }
        if let Some(secs) = lr.time_remaining_secs {
            parts.push(format!("{}:{:02}", secs / 60, secs % 60));
        }
        return Some(parts.join(" | "));
    }
    if let Some(raid) = raid {
        let mut parts = Vec::new();
        if !raid.name.is_empty() {
            parts.push(raid.name.clone());
        } else {
            parts.push("Raid".to_owned());
        }
        if let Some(room) = &raid.room {
            parts.push(room.clone());
        }
        if let Some(secs) = raid.time_remaining_secs {
            parts.push(format!("{}:{:02}", secs / 60, secs % 60));
        }
        return Some(parts.join(" | "));
    }
    None
}

fn describe(character: &Character) -> Option<String> {
    let parts = [
        character.name.clone(),
        character.class.map(|class| class.name().to_owned()),
        character.level.map(|level| format!("Lv. {level}")),
    ];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{sidebar, tab_list};

    fn on_wynn() -> WynnState {
        let mut state = WynnState::default();
        state.set_connection(Connection::from_address(Some("play.wynncraft.com:25565")));
        state
    }

    #[test]
    fn connection_from_address() {
        assert_eq!(Connection::from_address(None), Connection::Offline);
        assert_eq!(
            Connection::from_address(Some("Example.org:25565")),
            Connection::Other("example.org".into())
        );
        assert_eq!(
            Connection::from_address(Some("play.wynncraft.com.")),
            Connection::Wynncraft("play.wynncraft.com".into())
        );
    }

    #[test]
    fn values_last_between_lines_and_a_spell_does_not() {
        let mut state = on_wynn();
        state.update_action_bar(Some("❤ 10/20 L-R-? ✺ 5/10"));
        assert_eq!(state.hud().unwrap().spell.as_deref(), Some("L-R-?"));
        state.update_action_bar(Some("✺ 6/10"));
        let hud = state.hud().unwrap();
        assert_eq!(hud.health.as_ref().unwrap().label, "10/20");
        assert_eq!(hud.health.as_ref().unwrap().fraction, 0.5);
        assert_eq!(hud.mana.as_ref().unwrap().label, "6/10");
        assert_eq!(hud.spell, None);
    }

    #[test]
    fn a_faded_action_bar_ends_the_spell() {
        let mut state = on_wynn();
        state.update_action_bar(Some("❤ 10/20 L-R-? ✺ 5/10"));
        state.update_action_bar(None);
        assert_eq!(state.session().spell, None);
        assert!(state.session().health.is_some());
    }

    #[test]
    fn badge_joins_world_and_quest() {
        let mut state = on_wynn();
        state.update_sidebar(sidebar::parse(&[
            "World: EU5",
            "",
            "Tracked Quest:",
            "Envoy",
        ]));
        assert_eq!(state.hud().unwrap().badge.as_deref(), Some("EU5 | Envoy"));
        state.update_tab_list(tab_list::parse("", &["Global [WC12]"], ""));
        assert_eq!(state.hud().unwrap().badge.as_deref(), Some("WC12 | Envoy"));
        state.update_sidebar(Sidebar::default());
        assert_eq!(state.hud().unwrap().badge.as_deref(), Some("WC12"));
    }

    #[test]
    fn other_servers_are_not_read() {
        let mut state = WynnState::default();
        state.set_connection(Connection::from_address(Some("example.org")));
        state.update_action_bar(Some("❤ 10/20"));
        state.update_tab_list(tab_list::parse("", &["Global [WC12]"], ""));
        assert_eq!(state.session(), &Session::default());
        assert!(state.hud().is_none());
    }

    #[test]
    fn a_new_connection_keeps_only_the_switches() {
        let mut state = on_wynn();
        state.update_action_bar(Some("❤ 10/20"));
        state.toggle_hud();
        assert!(!state.set_connection(Connection::from_address(Some("play.wynncraft.com"))));
        assert!(state.session().health.is_some());
        assert!(state.set_connection(Connection::Offline));
        assert_eq!(state.session(), &Session::default());
        assert!(!state.hud_enabled());
        // The same line on the next connection is read again.
        state.set_connection(Connection::from_address(Some("play.wynncraft.com")));
        state.update_action_bar(Some("❤ 10/20"));
        assert!(state.session().health.is_some());
    }

    #[test]
    fn demo_shows_offline_and_never_over_real_values() {
        let mut state = WynnState::default();
        assert!(state.hud().is_none());
        state.set_demo_mode(true);
        let hud = state.hud().unwrap();
        assert!(hud.health.is_some() && hud.mana.is_some());
        assert!(hud.spell.is_some() && hud.badge.is_some());
        state.set_connection(Connection::from_address(Some("play.wynncraft.com")));
        assert!(state.hud().is_none());
        state.update_action_bar(Some("❤ 10/20"));
        assert_eq!(state.hud().unwrap().health.as_ref().unwrap().label, "10/20");
    }

    #[test]
    fn toggling_hides_and_shows() {
        let mut state = WynnState::default();
        state.set_demo_mode(true);
        assert!(!state.toggle_hud());
        assert!(state.hud().is_none());
        assert!(state.toggle_hud());
        assert!(state.hud().is_some());
    }

    #[test]
    fn status_lists_what_is_known() {
        let mut state = on_wynn();
        state.update_action_bar(Some("❤ 10/20 5 N -6 ✺ 5/10"));
        state.update_tab_list(tab_list::parse(
            "Class: Mage\nLevel: 9",
            &["Global [WC12]"],
            "",
        ));
        assert_eq!(
            state.status(),
            [
                "On Wynncraft (play.wynncraft.com)",
                "HUD: on, demo: off",
                "World: WC12",
                "Character: Mage Lv. 9",
                "Health: 10/20",
                "Mana: 5/10",
                "Position: 5, -6",
            ]
        );
        assert_eq!(WynnState::default().status().len(), 2);
    }

    #[test]
    fn styled_meters_last_only_while_shown() {
        let mut state = on_wynn();
        let line = StyledText::from_plain(
            "❤ 10/20 \u{CFFF4}\u{E090}\u{CFFF3}\u{CFFF0}\u{E020}\u{CFFEF}\u{CFFF0}\u{E320}\u{CFFEF}",
        );
        state.update_action_bar_styled(Some(&line));
        let hud = state.hud().unwrap();
        assert_eq!(hud.health.as_ref().unwrap().label, "10/20");
        assert_eq!(hud.meter.unwrap().gauge.current, 25);
        assert_eq!(hud.powder.unwrap().percent, 10);
        assert_eq!(hud.awakened.unwrap().set, 1);
        state.update_action_bar_styled(None);
        let hud = state.hud().unwrap();
        assert!(hud.health.is_some());
        assert_eq!((hud.meter, hud.powder, hud.awakened), (None, None, None));
        // A plain line tells of no meter.
        state.update_action_bar_styled(Some(&line));
        state.update_action_bar(Some("❤ 10/20"));
        assert_eq!(state.hud().unwrap().meter, None);
    }

    #[test]
    fn styled_action_bar_is_not_read_off_wynncraft() {
        let mut state = WynnState::default();
        state.update_action_bar_styled(Some(&StyledText::from_plain("❤ 10/20")));
        assert_eq!(state.session(), &Session::default());
    }

    #[test]
    fn tracked_quest_gives_coordinates_and_mini_quest_progress() {
        let mut state = on_wynn();
        state.update_sidebar(sidebar::parse(&[
            "Tracked Mini-Quest:",
            "§fGather Oak Logs",
            "Gather Oak Logs [10/20] at [1, 2, 3]",
        ]));
        let hud = state.hud().unwrap();
        let coords = hud.quest.as_ref().unwrap().coords.unwrap();
        assert_eq!((coords.x, coords.y, coords.z), (1, Some(2), 3));
        let progress = hud.mini_quest.as_ref().unwrap();
        assert_eq!((progress.current, progress.required), (10, 20));

        state.update_sidebar(sidebar::parse(&[
            "Tracked Quest:",
            "§fHunt",
            "Slay 1/2 Rats",
        ]));
        let hud = state.hud().unwrap();
        assert_eq!(hud.quest.as_ref().unwrap().name, "Hunt");
        assert_eq!(hud.mini_quest, None);

        state.update_sidebar(Sidebar::default());
        assert!(state.hud().is_none());
    }
}
