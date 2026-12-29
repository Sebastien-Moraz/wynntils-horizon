//! Formatting of raw server snapshots for `/wynn dump`, so live Wynncraft captures can be
//! inspected and pasted directly into `src/core/` regression tests.

use std::fmt::Write as _;

use super::styled_text::StyledText;
use super::text_strip::clean;

/// A captured text: its characters as the parsers get them, and its styles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DumpText {
    pub raw: String,
    pub styled: StyledText,
}

/// Raw text data read from the client session at the moment `/wynn dump` runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DumpSnapshot {
    pub timestamp_secs: u64,
    pub server_address: Option<String>,
    pub server_brand: Option<String>,
    pub action_bar: Option<DumpText>,
    pub overlay_chat: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub sidebar_title: Option<DumpText>,
    pub sidebar_lines: Vec<DumpText>,
    pub tab_header: Option<String>,
    pub tab_footer: Option<String>,
    pub tab_entries: Vec<String>,
    pub boss_bars: Vec<DumpText>,
    pub held_item: Option<HeldItemDump>,
    /// The non-empty inventory slots.
    pub inventory: Vec<InventorySlotDump>,
    pub parsed_status: Vec<String>,
}

/// Raw information about the item held in the player's main hand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldItemDump {
    pub id: String,
    pub count: u32,
    pub name: Option<DumpText>,
    pub lore: Vec<DumpText>,
}

/// One non-empty inventory slot, listed compactly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InventorySlotDump {
    pub slot: usize,
    pub id: String,
    pub count: u32,
    pub name: Option<String>,
    pub first_lore: Option<String>,
}

/// Formats `raw` as a double-quoted Rust string literal with every non-ASCII or control
/// character written as `\u{XXXX}` so PUA glyphs, spacing codepoints and `§` codes are exact.
pub fn format_rust_literal(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ' '..='~' => out.push(c),
            other => {
                let _ = write!(out, "\\u{{{:04X}}}", u32::from(other));
            }
        }
    }
    out.push('"');
    out
}

/// Lists the non-ASCII codepoints in `raw` in order of appearance, e.g. `U+00A7 U+E010 U+CFFFF`.
pub fn non_ascii_codepoints(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars().filter(|c| !c.is_ascii()) {
        if !out.is_empty() {
            out.push(' ');
        }
        let _ = write!(out, "U+{:04X}", u32::from(c));
    }
    out
}

/// Renders a full human- and test-friendly capture report from `snapshot`.
pub fn render(snapshot: &DumpSnapshot) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Wynntils Horizon Debug Dump");
    let _ = writeln!(out, "timestamp_unix: {}", snapshot.timestamp_secs);
    let _ = writeln!(
        out,
        "server_address: {}",
        snapshot.server_address.as_deref().unwrap_or("<none>")
    );
    let _ = writeln!(
        out,
        "server_brand: {}",
        snapshot.server_brand.as_deref().unwrap_or("<none>")
    );

    let _ = writeln!(out, "\n## Parsed State");
    if snapshot.parsed_status.is_empty() {
        let _ = writeln!(out, "(empty)");
    } else {
        for line in &snapshot.parsed_status {
            let _ = writeln!(out, "- {line}");
        }
    }

    let _ = writeln!(out, "\n## Action Bar & Titles");
    write_optional_styled(&mut out, "titles.action_bar", snapshot.action_bar.as_ref());
    write_optional_text(
        &mut out,
        "last_overlay_chat",
        snapshot.overlay_chat.as_deref(),
    );
    write_optional_text(&mut out, "titles.title", snapshot.title.as_deref());
    write_optional_text(&mut out, "titles.subtitle", snapshot.subtitle.as_deref());

    let _ = writeln!(out, "\n## Scoreboard Sidebar");
    write_optional_styled(&mut out, "title", snapshot.sidebar_title.as_ref());
    write_list(
        &mut out,
        "lines",
        &snapshot.sidebar_lines,
        write_styled_entry,
    );

    let _ = writeln!(out, "\n## Tab List");
    write_optional_text(&mut out, "header", snapshot.tab_header.as_deref());
    write_optional_text(&mut out, "footer", snapshot.tab_footer.as_deref());
    write_list(
        &mut out,
        "entries",
        &snapshot.tab_entries,
        |out, indent, raw| write_entry(out, indent, raw),
    );

    let _ = writeln!(out, "\n## Boss Bars");
    write_list(&mut out, "bars", &snapshot.boss_bars, write_styled_entry);

    let _ = writeln!(out, "\n## Held Item (Main Hand)");
    match &snapshot.held_item {
        None => {
            let _ = writeln!(out, "(empty)");
        }
        Some(item) => {
            let _ = writeln!(out, "id: {} (count: {})", item.id, item.count);
            write_optional_styled(&mut out, "name", item.name.as_ref());
            write_list(&mut out, "lore", &item.lore, write_styled_entry);
        }
    }

    let _ = writeln!(
        out,
        "\n=== INVENTORY ({} non-empty slots) ===",
        snapshot.inventory.len()
    );
    for slot in &snapshot.inventory {
        let name = slot.name.as_deref().map(clean).unwrap_or_default();
        let name = if name.is_empty() { "<none>" } else { &name };
        let _ = write!(
            out,
            "slot {}: {} x{} | {name}",
            slot.slot, slot.id, slot.count
        );
        let lore = slot.first_lore.as_deref().map(clean).unwrap_or_default();
        if !lore.is_empty() {
            let _ = write!(out, " | {lore}");
        }
        out.push('\n');
    }

    out
}

/// Short one-line summary for chat feedback after saving a dump.
pub fn summary(snapshot: &DumpSnapshot) -> String {
    let ab = if snapshot.action_bar.is_some() || snapshot.overlay_chat.is_some() {
        "yes"
    } else {
        "no"
    };
    let item = snapshot
        .held_item
        .as_ref()
        .map(|i| i.id.as_str())
        .unwrap_or("none");
    format!(
        "actionbar={ab}, sidebar={} lines, tab={} entries, boss_bars={}, held={item}",
        snapshot.sidebar_lines.len(),
        snapshot.tab_entries.len(),
        snapshot.boss_bars.len(),
    )
}

fn write_optional_text(out: &mut String, label: &str, value: Option<&str>) {
    match value {
        None => {
            let _ = writeln!(out, "{label}: <none>");
        }
        Some(raw) => {
            let _ = writeln!(out, "{label}:");
            write_entry(out, "  ", raw);
        }
    }
}

fn write_optional_styled(out: &mut String, label: &str, value: Option<&DumpText>) {
    write_optional_text(out, label, value.map(|text| text.raw.as_str()));
    if let Some(text) = value {
        write_runs(out, "  ", text);
    }
}

fn write_list<T>(
    out: &mut String,
    label: &str,
    items: &[T],
    write: impl Fn(&mut String, &str, &T),
) {
    if items.is_empty() {
        let _ = writeln!(out, "{label}: []");
        return;
    }
    let _ = writeln!(out, "{label} ({}):", items.len());
    for (i, item) in items.iter().enumerate() {
        let _ = writeln!(out, "  [{i}]");
        write(out, "    ", item);
    }
}

fn write_styled_entry(out: &mut String, indent: &str, text: &DumpText) {
    write_entry(out, indent, &text.raw);
    write_runs(out, indent, text);
}

fn write_runs(out: &mut String, indent: &str, text: &DumpText) {
    if !text.styled.is_empty() {
        let _ = writeln!(out, "{indent}runs:  {}", text.styled.debug_runs());
    }
}

fn write_entry(out: &mut String, indent: &str, raw: &str) {
    let _ = writeln!(out, "{indent}rust:  {}", format_rust_literal(raw));
    let cleaned = clean(raw);
    if !cleaned.is_empty() {
        let _ = writeln!(out, "{indent}clean: {cleaned}");
    }
    let hex = non_ascii_codepoints(raw);
    if !hex.is_empty() {
        let _ = writeln!(out, "{indent}hex:   {hex}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::styled_text::PartStyle;

    fn text(raw: &str) -> DumpText {
        DumpText {
            raw: raw.to_owned(),
            styled: StyledText::from_legacy(raw),
        }
    }

    #[test]
    fn formats_ascii_and_pua_codepoints_as_rust_literal() {
        let raw = "§c❤ \u{E010}\u{CFFFF}\n\"ok\"\\";
        assert_eq!(
            format_rust_literal(raw),
            "\"\\u{00A7}c\\u{2764} \\u{E010}\\u{CFFFF}\\n\\\"ok\\\"\\\\\""
        );
        assert_eq!(non_ascii_codepoints(raw), "U+00A7 U+2764 U+E010 U+CFFFF");
    }

    #[test]
    fn renders_full_snapshot_with_all_sections() {
        let mut divider = text("§7Mythic Wand");
        divider.styled.push(
            "\u{E000}",
            &PartStyle {
                font: Some("minecraft:tooltip/divider".into()),
                ..PartStyle::default()
            },
        );
        let snapshot = DumpSnapshot {
            timestamp_secs: 1_700_000_000,
            server_address: Some("play.wynncraft.com".into()),
            server_brand: Some("Wynncraft".into()),
            action_bar: Some(text("§c❤ 100/200 \u{E010}")),
            overlay_chat: None,
            title: Some("Detlas".into()),
            subtitle: None,
            sidebar_title: Some(text("Wynncraft")),
            sidebar_lines: vec![text("§6Tracked Quest:"), text("§fThe Envoy")],
            tab_header: Some("play.wynncraft.com".into()),
            tab_footer: None,
            tab_entries: vec!["Global [WC12]".into()],
            boss_bars: vec![text("World Event")],
            held_item: Some(HeldItemDump {
                id: "minecraft:diamond_shovel".into(),
                count: 1,
                name: Some(text("§5Warp")),
                lore: vec![divider],
            }),
            inventory: vec![
                InventorySlotDump {
                    slot: 0,
                    id: "minecraft:diamond_axe".into(),
                    count: 1,
                    name: Some("§aEmerald Pouch §2[Tier 8]".into()),
                    first_lore: Some("§6§l12,345²".into()),
                },
                InventorySlotDump {
                    slot: 9,
                    id: "minecraft:stone".into(),
                    count: 64,
                    ..InventorySlotDump::default()
                },
            ],
            parsed_status: vec!["On Wynncraft (play.wynncraft.com)".into()],
        };

        let report = render(&snapshot);
        assert!(report.contains("# Wynntils Horizon Debug Dump"));
        assert!(report.contains("server_address: play.wynncraft.com"));
        assert!(report.contains("\\u{00A7}c\\u{2764} 100/200 \\u{E010}"));
        assert!(report.contains("hex:   U+00A7 U+2764 U+E010"));
        assert!(report.contains("clean: ❤ 100/200"));
        assert!(report.contains("id: minecraft:diamond_shovel (count: 1)"));
        assert!(report.contains("Global [WC12]"));
        assert!(report.contains("=== INVENTORY (2 non-empty slots) ===\n"));
        assert!(
            report
                .contains("slot 0: minecraft:diamond_axe x1 | Emerald Pouch [Tier 8] | 12,345²\n")
        );
        assert!(report.contains("slot 9: minecraft:stone x64 | <none>\n"));
        for runs in [
            r##"{#FF5555}"\u{2764} 100/200 \u{E010}""##,
            r##"{}"Wynncraft""##,
            r##"{#FFAA00}"Tracked Quest:""##,
            r##"{}"World Event""##,
            r##"{#AA00AA}"Warp""##,
            r##"{#AAAAAA}"Mythic Wand" {tooltip/divider}"\u{E000}""##,
        ] {
            assert!(report.contains(&format!("runs:  {runs}\n")), "{runs}");
        }
        assert_eq!(
            summary(&snapshot),
            "actionbar=yes, sidebar=2 lines, tab=1 entries, boss_bars=1, held=minecraft:diamond_shovel"
        );
    }

    #[test]
    fn empty_snapshot_renders_cleanly() {
        let snapshot = DumpSnapshot::default();
        let report = render(&snapshot);
        assert!(report.contains("server_address: <none>"));
        assert!(report.contains("lines: []"));
        assert!(report.contains("entries: []"));
        assert!(report.contains("(empty)"));
        assert!(report.contains("=== INVENTORY (0 non-empty slots) ==="));
        assert_eq!(
            summary(&snapshot),
            "actionbar=no, sidebar=0 lines, tab=0 entries, boss_bars=0, held=none"
        );
    }
}
