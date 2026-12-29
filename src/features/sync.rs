//! Reads the client session into the state, once a tick.

use mod_api::ClientHost;

use crate::core::state::{Connection, WynnState};
use crate::core::{sidebar, tab_list, trackers};
use crate::features::styled_text::from_mod_text;

// The host copies what it answers, so what changes slowly is read less often.
const CONNECTION_TICKS: u64 = 10;
const SIDEBAR_TICKS: u64 = 5;
const TAB_LIST_TICKS: u64 = 20;

/// Brings `state` up to date with the client. `tick` counts the calls. Returns the title and
/// subtitle that Wynncraft shows now, if any.
pub fn sync(host: &dyn ClientHost, state: &mut WynnState, tick: u64) -> Option<[String; 2]> {
    let session = host.client_session();
    let mut joined = false;
    if tick.is_multiple_of(CONNECTION_TICKS) {
        let server = session.client_server();
        let address = server.as_ref().and_then(|server| server.address.as_deref());
        joined = state.set_connection(Connection::from_address(address));
    }
    if !state.on_wynncraft() {
        return None;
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
            tab_list::parse(&plain(list.header), &entries, &plain(list.footer))
        });
        state.update_tab_list(parsed.unwrap_or_default());
    }
    let subtitle = subtitle.map_or_else(String::new, |text| text.plain());
    title.map(|title| [title.plain(), subtitle])
}
