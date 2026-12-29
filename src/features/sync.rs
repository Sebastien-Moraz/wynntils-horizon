//! Reads the client session into the state, once a tick.

use mod_api::ClientHost;

use crate::core::state::{Connection, WynnState};
use crate::core::styled_text::StyledText;
use crate::core::{sidebar, tab_list, trackers};
use crate::features::styled_text::from_mod_text;

// The host copies what it answers, so what changes slowly is read less often.
const CONNECTION_TICKS: u64 = 10;
const SIDEBAR_TICKS: u64 = 5;
const TAB_LIST_TICKS: u64 = 20;

/// What Wynncraft shows now, for the trackers outside of the state.
#[derive(Debug, Default)]
pub struct Seen {
    /// The title and its subtitle, if there is a title.
    pub title: Option<[String; 2]>,
    /// The subtitle with its styles.
    pub subtitle: Option<StyledText>,
    /// The action bar; `None` also when it wasn't read this tick, as for the fields below.
    pub action_bar: Option<String>,
    /// The names of the boss bars.
    pub boss_bars: Option<Vec<String>>,
    /// The tab list's footer.
    pub footer: Option<String>,
}

/// Brings `state` up to date with the client. `tick` counts the calls.
pub fn sync(host: &dyn ClientHost, state: &mut WynnState, tick: u64) -> Seen {
    let session = host.client_session();
    let mut joined = false;
    if tick.is_multiple_of(CONNECTION_TICKS) {
        let server = session.client_server();
        let address = server.as_ref().and_then(|server| server.address.as_deref());
        joined = state.set_connection(Connection::from_address(address));
    }
    let mut seen = Seen::default();
    if !state.on_wynncraft() {
        return seen;
    }
    // Action bar packets don't reach `client_chat_received`; only overlay system messages do.
    let (title, subtitle, action_bar) = session
        .client_titles()
        .map_or((None, None, None), |titles| {
            (titles.title, titles.subtitle, titles.action_bar)
        });
    let action_bar = action_bar.map(|text| from_mod_text(&text));
    state.update_action_bar_styled(action_bar.as_ref());
    if joined || tick.is_multiple_of(SIDEBAR_TICKS) {
        seen.action_bar = action_bar.map(|text| text.plain());
        seen.boss_bars = session
            .client_boss_bars()
            .map(|bars| bars.iter().map(|bar| bar.name.plain()).collect());
        let lines: Vec<String> = session
            .client_sidebar()
            .map(|sidebar| sidebar.lines.iter().map(|line| line.name.plain()).collect())
            .unwrap_or_default();
        state.update_sidebar(sidebar::parse(&lines));
        state.update_trackers(
            trackers::parse_lootrun_sidebar(&lines),
            trackers::parse_raid_sidebar(&lines),
        );
    }
    if joined || tick.is_multiple_of(TAB_LIST_TICKS) {
        let parsed = session.client_tab_list().map(|list| {
            let entries: Vec<String> = list.entries.iter().map(|e| e.display.plain()).collect();
            let plain = |text: Option<mod_api::Text>| text.map_or_else(String::new, |t| t.plain());
            let footer = plain(list.footer);
            let parsed = tab_list::parse(&plain(list.header), &entries, &footer);
            seen.footer = Some(footer);
            parsed
        });
        state.update_tab_list(parsed.unwrap_or_default());
    }
    seen.title = title.map(|title| {
        let subtitle = subtitle
            .as_ref()
            .map_or_else(String::new, |text| text.plain());
        [title.plain(), subtitle]
    });
    seen.subtitle = subtitle.as_ref().map(from_mod_text);
    seen
}
