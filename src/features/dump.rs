//! Captures raw client session data for `/wynn dump` and writes it to a temporary file.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use mod_api::{ClientHost, Hand, ItemStack, Text};

use crate::core::dump::{self, DumpSnapshot, DumpText, HeldItemDump, InventorySlotDump};
use crate::core::state::WynnState;
use crate::features::styled_text::from_mod_text;

/// Reads the current client session and held item into a pure [`DumpSnapshot`].
pub fn capture(
    host: &dyn ClientHost,
    state: &WynnState,
    last_overlay_chat: Option<&str>,
) -> DumpSnapshot {
    let session = host.client_session();
    let timestamp_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let server_address = session.client_server().and_then(|server| server.address);
    let server_brand = session.client_server_brand();

    let (title, subtitle, action_bar) = match session.client_titles() {
        Some(titles) => (
            titles.title.map(|t| t.plain()),
            titles.subtitle.map(|t| t.plain()),
            titles.action_bar.as_ref().map(dump_text),
        ),
        None => (None, None, None),
    };

    let (sidebar_title, sidebar_lines) = match session.client_sidebar() {
        Some(sidebar) => (
            Some(dump_text(&sidebar.title)),
            sidebar
                .lines
                .iter()
                .map(|line| dump_text(&line.name))
                .collect(),
        ),
        None => (None, Vec::new()),
    };

    let (tab_header, tab_footer, tab_entries) = match session.client_tab_list() {
        Some(list) => (
            list.header.map(|t| t.plain()),
            list.footer.map(|t| t.plain()),
            list.entries
                .into_iter()
                .map(|entry| entry.display.plain())
                .collect(),
        ),
        None => (None, None, Vec::new()),
    };

    let boss_bars = session
        .client_boss_bars()
        .map(|bars| bars.iter().map(|bar| dump_text(&bar.name)).collect())
        .unwrap_or_default();

    let held_item = host
        .local_held_stack(Hand::Main)
        .map(|stack| held_item_dump(host, &stack));

    let inventory = host
        .local_inventory()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter_map(|(slot, stack)| Some(inventory_slot_dump(host, slot, stack.as_ref()?)))
        .collect();

    DumpSnapshot {
        timestamp_secs,
        server_address,
        server_brand,
        action_bar,
        overlay_chat: last_overlay_chat.map(str::to_owned),
        title,
        subtitle,
        sidebar_title,
        sidebar_lines,
        tab_header,
        tab_footer,
        tab_entries,
        boss_bars,
        held_item,
        inventory,
        parsed_status: state.status(),
    }
}

fn dump_text(text: &Text) -> DumpText {
    DumpText {
        raw: text.plain(),
        styled: from_mod_text(text),
    }
}

fn held_item_dump(host: &dyn ClientHost, stack: &ItemStack) -> HeldItemDump {
    let id = stack.item().id(host);
    let name = stack.display_name(host).as_ref().map(dump_text);
    let lore = stack.lore(host).iter().map(dump_text).collect();
    HeldItemDump {
        id,
        count: stack.count(),
        name,
        lore,
    }
}

fn inventory_slot_dump(host: &dyn ClientHost, slot: usize, stack: &ItemStack) -> InventorySlotDump {
    InventorySlotDump {
        slot,
        id: stack.item().id(host),
        count: stack.count(),
        name: stack.display_name_plain(host),
        first_lore: stack.lore(host).first().map(Text::plain),
    }
}

/// Captures the current session, writes the report to a temporary file, and returns chat lines.
pub fn run(
    host: &dyn ClientHost,
    state: &WynnState,
    last_overlay_chat: Option<&str>,
) -> Vec<String> {
    let snapshot = capture(host, state, last_overlay_chat);
    let report = dump::render(&snapshot);
    let line_count = report.lines().count();
    let summary = dump::summary(&snapshot);
    match write_to_temp(&snapshot, &report) {
        Ok(path) => vec![
            format!("Dump saved to {} ({line_count} lines)", path.display()),
            summary,
        ],
        Err(err) => vec![format!("Failed to write dump: {err}"), summary],
    }
}

fn write_to_temp(snapshot: &DumpSnapshot, report: &str) -> std::io::Result<PathBuf> {
    let path = std::env::temp_dir().join(format!(
        "wynntils_horizon_dump_{}.txt",
        snapshot.timestamp_secs
    ));
    std::fs::write(&path, report)?;
    Ok(path)
}
