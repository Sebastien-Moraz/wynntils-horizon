//! The scoreboard sidebar: the tracked quest, and the labelled area, world and event lines.

use super::tab_list::find_world;
use super::text_strip::clean;

/// What the content book tracks. `kind` is as the sidebar names it: `Quest`, `World Event`...
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedQuest {
    pub kind: String,
    pub name: String,
    /// The next step, empty when none is shown.
    pub task: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sidebar {
    pub quest: Option<TrackedQuest>,
    pub territory: Option<String>,
    pub world: Option<String>,
    pub event: Option<String>,
}

/// Headers that start another section, after an optional star.
const HEADERS: [&str; 9] = [
    "Objective",
    "Daily Objective",
    "Guild Obj",
    "Party:",
    "War:",
    "Upcoming Attacks:",
    "Lootrun",
    "Raid",
    "Tracked ",
];
const TERRITORY_LABELS: [&str; 3] = ["Territory", "Area", "Location"];
const EVENT_LABELS: [&str; 3] = ["World Event", "Event", "Upcoming Attacks"];

/// Reads the sidebar's lines, top to bottom, as the server sent them.
pub fn parse<S: AsRef<str>>(lines: &[S]) -> Sidebar {
    let raw: Vec<&str> = lines.iter().map(AsRef::as_ref).collect();
    // Wynncraft fills its blank lines with `À`.
    let cleaned: Vec<String> = raw
        .iter()
        .map(|line| clean(&line.replace('À', " ")))
        .collect();
    Sidebar {
        quest: tracked(&raw, &cleaned),
        territory: labelled(&cleaned, &TERRITORY_LABELS),
        world: cleaned.iter().find_map(|line| find_world(line)),
        event: labelled(&cleaned, &EVENT_LABELS),
    }
}

fn is_header(line: &str) -> bool {
    let line = line.trim_start_matches(['★', '⭑', ' ']);
    HEADERS.iter().any(|header| line.starts_with(header))
}

/// The section under `Tracked <kind>:`, up to a blank line or the next header.
fn tracked(raw: &[&str], cleaned: &[String]) -> Option<TrackedQuest> {
    let (header, kind) = cleaned.iter().enumerate().find_map(|(i, line)| {
        let kind = line.strip_prefix("Tracked ")?.strip_suffix(':')?;
        Some((i, kind))
    })?;
    let body = header + 1;
    let len = cleaned[body..]
        .iter()
        .take_while(|line| !line.is_empty() && !is_header(line))
        .count();
    if len == 0 {
        return None;
    }
    // A name may wrap: its lines are the leading white ones. Without colours, it is one line.
    let name_len = raw[body..body + len]
        .iter()
        .take_while(|line| line.trim_start().starts_with("§f"))
        .count()
        .max(1);
    let (name, task) = cleaned[body..body + len].split_at(name_len);
    Some(TrackedQuest {
        kind: kind.to_owned(),
        name: name.join(" "),
        task: task.join(" "),
    })
}

/// The value of the first line labelled with one of `labels`: after the colon, or the next line.
fn labelled(lines: &[String], labels: &[&str]) -> Option<String> {
    lines.iter().enumerate().find_map(|(i, line)| {
        let (label, value) = line.split_once(':')?;
        if !labels.contains(&label.trim_start_matches(['★', '⭑', ' '])) {
            return None;
        }
        let value = match value.trim() {
            "" => lines
                .get(i + 1)
                .filter(|next| !is_header(next))?
                .trim_start_matches("- "),
            value => value,
        };
        (!value.is_empty()).then(|| value.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::text_strip::live_dump;

    #[test]
    fn tracked_quest_with_wrapped_name() {
        let sidebar = parse(&[
            "À",
            "§6§lTracked Quest:",
            "§fThe Envoy",
            "§fPart II",
            "§7Talk to §fSeluc§7 at",
            "§7[-100, 40, 200]",
            "ÀÀ",
            "§a§lDaily Objective:",
            "§a- §7Slay mobs: §f3§7/10",
        ]);
        assert_eq!(
            sidebar.quest,
            Some(TrackedQuest {
                kind: "Quest".into(),
                name: "The Envoy Part II".into(),
                task: "Talk to Seluc at [-100, 40, 200]".into(),
            })
        );
        assert_eq!(sidebar.territory, None);
        assert_eq!(sidebar.event, None);
    }

    #[test]
    fn uncoloured_name_is_one_line_and_a_header_ends_it() {
        let quest = parse(&[
            "Tracked Mini-Quest:",
            "Gather Logs",
            "Chop trees",
            "★ Guild Obj: Kill",
        ])
        .quest
        .unwrap();
        assert_eq!(quest.kind, "Mini-Quest");
        assert_eq!(quest.name, "Gather Logs");
        assert_eq!(quest.task, "Chop trees");
    }

    #[test]
    fn tracker_without_content_is_none() {
        assert_eq!(parse(&["Tracked Quest:"]).quest, None);
        assert_eq!(parse(&["Tracked Quest:", "À", "Other"]).quest, None);
        assert_eq!(parse::<&str>(&[]), Sidebar::default());
    }

    #[test]
    fn labelled_lines() {
        let sidebar = parse(&[
            "§7Territory: §fRagni",
            "§7World: §fWC12",
            "§c§lUpcoming Attacks:",
            "§b- 12:30 §3Detlas",
        ]);
        assert_eq!(sidebar.territory.as_deref(), Some("Ragni"));
        assert_eq!(sidebar.world.as_deref(), Some("WC12"));
        assert_eq!(sidebar.event.as_deref(), Some("12:30 Detlas"));
    }

    #[test]
    fn a_label_does_not_take_the_next_header() {
        assert_eq!(parse(&["Event:", "Party: [Lv. 3]"]).event, None);
        assert_eq!(parse(&["Event:"]).event, None);
    }

    #[test]
    fn live_capture_has_objectives_but_nothing_tracked() {
        let lines = live_dump::sidebar();
        assert_eq!(lines.len(), 6);
        assert_eq!(parse(&lines), Sidebar::default());
    }

    #[test]
    fn spacers_and_objective_headers_end_the_tracked_section() {
        let live = live_dump::sidebar();
        for end in [&live[0], &live[1], &live[3], &live[4]] {
            let quest = parse(&["Tracked Quest:", "The Envoy", "Talk", end, "Other"])
                .quest
                .unwrap();
            assert_eq!(quest.task, "Talk", "{end}");
        }
    }
}
