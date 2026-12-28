//! Endgame trackers: timed buffs, and the lootrun and raid sections of the sidebar.

use crate::core::text_strip::clean;

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveBuff {
    pub name: String,
    pub remaining_secs: f32,
    /// The signed amount shown with the name, such as `+20%`.
    pub amplifier: Option<String>,
}

impl ActiveBuff {
    /// Reads `Vanish (5s)`, `Heal +20% (12s)` or `+20% Walk Speed (01:30)`.
    pub fn parse(line: &str) -> Option<Self> {
        let line = clean(line);
        let (label, duration) = line.strip_suffix(')')?.rsplit_once('(')?;
        let remaining_secs = parse_duration(duration)?;

        let mut amplifier = None;
        let mut name: Vec<&str> = Vec::new();
        for word in label.split_whitespace() {
            if amplifier.is_none() && is_signed_amount(word) {
                amplifier = Some(word.to_owned());
            } else if !name.is_empty() || word.contains(char::is_alphanumeric) {
                // Icons before the name are left out.
                name.push(word);
            }
        }
        (!name.is_empty()).then(|| Self {
            name: name.join(" "),
            remaining_secs,
            amplifier,
        })
    }
}

fn is_signed_amount(word: &str) -> bool {
    word.strip_prefix(['+', '-'])
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// The active buffs, counted down between the server's updates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuffTracker {
    buffs: Vec<ActiveBuff>,
}

impl BuffTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// The active buffs, in the order they were shown or added.
    pub fn buffs(&self) -> &[ActiveBuff] {
        &self.buffs
    }

    pub fn clear(&mut self) {
        self.buffs.clear();
    }

    /// Adds `buff`, or refreshes the one of the same name. A finished one is removed.
    pub fn apply(&mut self, buff: ActiveBuff) {
        match self.buffs.iter_mut().find(|old| old.name == buff.name) {
            Some(old) => *old = buff,
            None => self.buffs.push(buff),
        }
        self.expire();
    }

    /// Applies a single buff line, and tells whether it was one.
    pub fn apply_line(&mut self, line: &str) -> bool {
        let buff = ActiveBuff::parse(line);
        let parsed = buff.is_some();
        if let Some(buff) = buff {
            self.apply(buff);
        }
        parsed
    }

    /// Replaces the buffs with those in `lines`, a complete list from the server. Other lines are
    /// ignored.
    ///
    /// The server shows whole seconds, so a countdown less than a second away from its line is
    /// kept: reading the same line again doesn't set it back.
    pub fn sync<S: AsRef<str>>(&mut self, lines: &[S]) {
        let mut old = std::mem::take(&mut self.buffs);
        for line in lines {
            let Some(mut buff) = ActiveBuff::parse(line.as_ref()) else {
                continue;
            };
            let known = old
                .iter()
                .position(|o| o.name == buff.name && o.amplifier == buff.amplifier);
            if let Some(i) = known {
                let remaining = old.remove(i).remaining_secs;
                if (remaining - buff.remaining_secs).abs() < 1.0 {
                    buff.remaining_secs = remaining;
                }
            }
            self.buffs.push(buff);
        }
        self.expire();
    }

    /// Counts down by `dt_secs` and removes finished buffs. A negative or non-finite time is
    /// ignored.
    pub fn tick(&mut self, dt_secs: f32) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        for buff in &mut self.buffs {
            buff.remaining_secs -= dt_secs;
        }
        self.expire();
    }

    fn expire(&mut self) {
        self.buffs.retain(|buff| buff.remaining_secs > 0.0);
    }
}

/// Seconds in `12s`, `1.5s`, `1m 30s`, `1h`, `01:30` or `1:02:03`. A bare number has no unit, so
/// it is not a duration.
fn parse_duration(text: &str) -> Option<f32> {
    let text = text.trim();
    if text.contains(':') {
        return parse_clock(text);
    }
    let mut total = 0.0;
    let mut rest = text;
    loop {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let number: f32 = rest[..end].parse().ok()?;
        let unit = rest[end..].trim_start();
        let end = unit
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(unit.len());
        let scale = match unit[..end].to_ascii_lowercase().as_str() {
            "h" | "hour" | "hours" => 3600.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            _ => return None,
        };
        total += number * scale;
        rest = unit[end..].trim_start();
        if rest.is_empty() {
            return total.is_finite().then_some(total);
        }
    }
}

/// `MM:SS` or `HH:MM:SS`.
fn parse_clock(text: &str) -> Option<f32> {
    let mut total: u16 = 0;
    let mut parts = 0;
    for part in text.split(':') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value: u16 = part.parse().ok()?;
        if parts == 3 || (parts > 0 && value >= 60) {
            return None;
        }
        // Up to 18 hours, far over any timer.
        total = total.checked_mul(60)?.checked_add(value)?;
        parts += 1;
    }
    (parts >= 2).then(|| f32::from(total))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootrunState {
    /// False once the sidebar says the lootrun is completed or failed.
    pub active: bool,
    pub time_remaining_secs: Option<u32>,
    pub challenges_done: u32,
    /// 0 when the sidebar shows no total.
    pub challenges_total: u32,
    pub pulls: u32,
    pub boons: Vec<String>,
    pub curses: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RaidState {
    /// Empty when the sidebar has a raid section that doesn't name the raid.
    pub name: String,
    /// What follows `Room`: `2/4`, or `2` for `Room 2`.
    pub room: Option<String>,
    pub time_remaining_secs: Option<u32>,
    pub objective: Option<String>,
}

/// Starts of other sidebar sections, lowercase.
const SECTIONS: [&str; 8] = [
    "tracked ",
    "daily objective",
    "guild obj",
    "party:",
    "war:",
    "upcoming attacks",
    LOOTRUN,
    RAID,
];
const LOOTRUN: &str = "lootrun";
const RAID: &str = "raid";

const RAIDS: [&str; 4] = [
    "Nest of the Grootslangs",
    "Orphion's Nexus of Light",
    "The Canyon Colossus",
    "The Nameless Anomaly",
];

const TIME_LABELS: [&str; 5] = [
    "time",
    "time left",
    "time remaining",
    "timer",
    "remaining time",
];

/// The list or text that the lines after a label belong to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Nothing,
    Boons,
    Curses,
    Objective,
}

/// Reads the lootrun section of the sidebar's lines, `None` when there is none.
pub fn parse_lootrun_sidebar<S: AsRef<str>>(lines: &[S]) -> Option<LootrunState> {
    let lines = clean_lines(lines);
    let (header, body) = section(&lines, LOOTRUN, |line| {
        line == LOOTRUN || line.starts_with("lootrun:") || is_lootrun_end(line)
    })?;
    let mut state = LootrunState {
        active: !is_lootrun_end(&header.to_lowercase()),
        time_remaining_secs: header.split_once(':').and_then(|(_, v)| parse_time(v)),
        ..LootrunState::default()
    };
    let mut open = Open::Nothing;
    for line in body {
        let (bulleted, line) = strip_bullet(line);
        if line.is_empty() {
            open = Open::Nothing;
            continue;
        }
        if let Some(secs) = parse_time(line) {
            state.time_remaining_secs = Some(secs);
            open = Open::Nothing;
            continue;
        }
        if is_lootrun_end(&line.to_lowercase()) {
            state.active = false;
            open = Open::Nothing;
            continue;
        }
        let labelled = split_label(line);
        if let Some((label, value)) = &labelled {
            let known = match label.as_str() {
                label if TIME_LABELS.contains(&label) => {
                    state.time_remaining_secs = parse_time(value);
                    Some(Open::Nothing)
                }
                "challenges" | "challenge" | "challenges completed" | "challenges done" => {
                    let (done, total) = value.split_once('/').unwrap_or((value, ""));
                    state.challenges_done = leading_number(done).unwrap_or(0);
                    state.challenges_total = leading_number(total).unwrap_or(0);
                    Some(Open::Nothing)
                }
                "pulls" | "reward pulls" | "total pulls" => {
                    state.pulls = leading_number(value).unwrap_or(0);
                    Some(Open::Nothing)
                }
                "boons" | "boon" => {
                    push_items(&mut state.boons, value);
                    Some(Open::Boons)
                }
                "curses" | "curse" => {
                    push_items(&mut state.curses, value);
                    Some(Open::Curses)
                }
                _ => None,
            };
            if let Some(next) = known {
                open = next;
                continue;
            }
        }
        // An unknown label is an item's own text only behind a bullet.
        if labelled.is_some() && !bulleted {
            open = Open::Nothing;
        }
        match open {
            Open::Boons => push_items(&mut state.boons, line),
            Open::Curses => push_items(&mut state.curses, line),
            Open::Objective | Open::Nothing => {}
        }
    }
    Some(state)
}

/// Reads the raid section of the sidebar's lines, `None` when there is none.
pub fn parse_raid_sidebar<S: AsRef<str>>(lines: &[S]) -> Option<RaidState> {
    let lines = clean_lines(lines);
    let (header, body) = section(&lines, RAID, |line| {
        line == RAID || line.starts_with("raid:") || is_raid_name(line)
    })?;
    let mut state = RaidState {
        name: if is_raid_name(header) {
            header.to_owned()
        } else {
            let (_, name) = header.split_once(':').unwrap_or_default();
            name.trim().to_owned()
        },
        ..RaidState::default()
    };
    let mut open = Open::Nothing;
    for (i, line) in body.iter().enumerate() {
        let (bulleted, line) = strip_bullet(line);
        if line.is_empty() {
            open = Open::Nothing;
            continue;
        }
        if let Some(secs) = parse_time(line) {
            state.time_remaining_secs = Some(secs);
            open = Open::Nothing;
            continue;
        }
        if let Some(room) = room_number(line) {
            state.room = Some(room.to_owned());
            open = Open::Nothing;
            continue;
        }
        if let Some((label, value)) = split_label(line) {
            open = Open::Nothing;
            let value_text = || (!value.is_empty()).then(|| value.to_owned());
            match label.as_str() {
                label if TIME_LABELS.contains(&label) => {
                    state.time_remaining_secs = parse_time(value);
                }
                "room" | "current room" | "challenge" | "challenges" => state.room = value_text(),
                "objective" | "current objective" | "goal" | "task" => {
                    state.objective = value_text();
                    open = Open::Objective;
                }
                _ => {}
            }
            continue;
        }
        if state.name.is_empty() && (is_raid_name(line) || (i == 0 && !bulleted)) {
            state.name = line.to_owned();
        } else if open == Open::Objective || state.objective.is_none() {
            // The rest of a wrapped objective, or one shown without its label.
            match &mut state.objective {
                Some(objective) => {
                    objective.push(' ');
                    objective.push_str(line);
                }
                None => state.objective = Some(line.to_owned()),
            }
            open = Open::Objective;
        }
    }
    Some(state)
}

/// Cleaned lines, without the stars before headers. Wynncraft fills its blank lines with `À`.
fn clean_lines<S: AsRef<str>>(lines: &[S]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            clean(&line.as_ref().replace('À', " "))
                .trim_start_matches(['★', '⭑', ' '])
                .to_owned()
        })
        .collect()
}

/// The first line that `is_header` accepts in lowercase, and the lines after it, up to a section
/// other than `own`.
fn section<'a>(
    lines: &'a [String],
    own: &str,
    is_header: impl Fn(&str) -> bool,
) -> Option<(&'a str, &'a [String])> {
    let start = lines
        .iter()
        .position(|line| is_header(&line.to_lowercase()))?;
    let body = &lines[start + 1..];
    let len = body
        .iter()
        .position(|line| {
            let line = line.to_lowercase();
            SECTIONS
                .iter()
                .any(|other| *other != own && line.starts_with(other))
        })
        .unwrap_or(body.len());
    Some((&lines[start], &body[..len]))
}

/// `Lootrun Completed!`, `Lootrun: Failed`... in lowercase.
fn is_lootrun_end(line: &str) -> bool {
    line.strip_prefix(LOOTRUN).is_some_and(|rest| {
        matches!(
            rest.trim_matches([':', ' ', '!', '.']),
            "complete" | "completed" | "failed" | "ended" | "over"
        )
    })
}

fn is_raid_name(line: &str) -> bool {
    RAIDS.iter().any(|raid| raid.eq_ignore_ascii_case(line))
}

/// `2` in `Room 2`.
fn room_number(line: &str) -> Option<&str> {
    let (word, rest) = line.split_once(' ')?;
    (word.eq_ignore_ascii_case("room") && rest.starts_with(|c: char| c.is_ascii_digit()))
        .then_some(rest)
}

/// Whether the line starts with a bullet, and the line without it. The bullet needs a space after
/// it: `-10% Damage` has none.
fn strip_bullet(line: &str) -> (bool, &str) {
    let rest = line
        .strip_prefix(['-', '–', '—', '•', '*'])
        .filter(|rest| rest.is_empty() || rest.starts_with(' '));
    (rest.is_some(), rest.unwrap_or(line).trim_start())
}

/// Splits `Label (2): value`, with the label in lowercase and without its count and icons.
fn split_label(line: &str) -> Option<(String, &str)> {
    let (label, value) = line.split_once(':')?;
    let label = label.split_once('(').map_or(label, |(label, _)| label);
    let label = label.trim_matches(|c: char| !c.is_alphanumeric());
    Some((label.to_lowercase(), value.trim()))
}

/// A duration in whole seconds, as in `5:32` or `5m 32s left`.
fn parse_time(text: &str) -> Option<u32> {
    let text = text.trim();
    let text = ["left", "remaining"]
        .iter()
        .find_map(|suffix| text.strip_suffix(suffix))
        .unwrap_or(text);
    // Never negative; the fraction is dropped.
    parse_duration(text).map(|secs| secs as u32)
}

fn leading_number(text: &str) -> Option<u32> {
    let text = text.trim_start();
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text[..end].parse().ok()
}

/// Adds the comma-separated items of `text`.
fn push_items(items: &mut Vec<String>, text: &str) {
    items.extend(
        text.split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty() && !item.eq_ignore_ascii_case("none"))
            .map(str::to_owned),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [&str; 0] = [];

    fn buff(name: &str, remaining_secs: f32, amplifier: Option<&str>) -> ActiveBuff {
        ActiveBuff {
            name: name.into(),
            remaining_secs,
            amplifier: amplifier.map(Into::into),
        }
    }

    #[test]
    fn buff_lines() {
        for (line, expected) in [
            ("Vanish (5s)", buff("Vanish", 5.0, None)),
            ("§aHeal §7+20% §8(12s)", buff("Heal", 12.0, Some("+20%"))),
            ("Totem (20s)", buff("Totem", 20.0, None)),
            (
                "\u{E006}➲ -10% Walk Speed (01:30)",
                buff("Walk Speed", 90.0, Some("-10%")),
            ),
            (
                "Mana Regen +2/5s (1m 30s)",
                buff("Mana Regen", 90.0, Some("+2/5s")),
            ),
            ("War Scream II (1.5s)", buff("War Scream II", 1.5, None)),
        ] {
            assert_eq!(ActiveBuff::parse(line), Some(expected), "{line}");
        }
    }

    #[test]
    fn other_lines_are_not_buffs() {
        for line in [
            "",
            "Vanish",
            "(5s)",
            "+20% (5s)",
            "Vanish ()",
            "Vanish (5)",
            "Vanish (infs)",
            "Vanish (-5s)",
            "Party (3/4)",
            "Vanish (5s) soon",
        ] {
            assert_eq!(ActiveBuff::parse(line), None, "{line}");
        }
    }

    #[test]
    fn durations() {
        for (text, expected) in [
            ("5s", Some(5.0)),
            ("1h2m3s", Some(3723.0)),
            ("2 minutes 1 second", Some(121.0)),
            ("0:07", Some(7.0)),
            ("1:02:03", Some(3723.0)),
            ("90:00", Some(5400.0)),
            ("1:60", None),
            ("1:2:3:4", None),
            (":30", None),
            ("**:**", None),
            ("65535:00", None),
            ("1m 30", None),
            ("1..5s", None),
            ("5é", None),
            ("", None),
        ] {
            assert_eq!(parse_duration(text), expected, "{text}");
        }
    }

    #[test]
    fn buffs_count_down_and_expire() {
        let mut tracker = BuffTracker::new();
        assert!(tracker.apply_line("Vanish (5s)"));
        assert!(tracker.apply_line("Totem (20s)"));
        assert!(!tracker.apply_line("hello"));
        tracker.tick(4.5);
        assert_eq!(
            tracker.buffs(),
            [buff("Vanish", 0.5, None), buff("Totem", 15.5, None)]
        );
        tracker.tick(0.5);
        assert_eq!(tracker.buffs(), [buff("Totem", 15.0, None)]);
        for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            tracker.tick(dt);
        }
        assert_eq!(tracker.buffs(), [buff("Totem", 15.0, None)]);
        tracker.clear();
        assert!(tracker.buffs().is_empty());
    }

    #[test]
    fn applying_refreshes_by_name() {
        let mut tracker = BuffTracker::new();
        tracker.apply_line("Heal +20% (12s)");
        tracker.apply_line("Heal +30% (15s)");
        assert_eq!(tracker.buffs(), [buff("Heal", 15.0, Some("+30%"))]);
        tracker.apply_line("Heal (0s)");
        assert!(tracker.buffs().is_empty());
    }

    #[test]
    fn sync_replaces_the_list_but_keeps_the_countdown() {
        let mut tracker = BuffTracker::new();
        tracker.sync(&["Vanish (5s)", "Status:", "Totem (20s)"]);
        tracker.tick(0.5);
        tracker.sync(&["Vanish (5s)", "Heal (3s)"]);
        assert_eq!(
            tracker.buffs(),
            [buff("Vanish", 4.5, None), buff("Heal", 3.0, None)]
        );
        // Recast.
        tracker.sync(&["Vanish (9s)"]);
        assert_eq!(tracker.buffs(), [buff("Vanish", 9.0, None)]);
        tracker.sync(&NONE);
        assert!(tracker.buffs().is_empty());
    }

    #[test]
    fn sync_keeps_same_named_effects_apart() {
        let mut tracker = BuffTracker::new();
        let lines = ["+10% Speed (5s)", "+20% Speed (8s)"];
        tracker.sync(&lines);
        tracker.tick(0.25);
        tracker.sync(&lines);
        assert_eq!(
            tracker.buffs(),
            [
                buff("Speed", 4.75, Some("+10%")),
                buff("Speed", 7.75, Some("+20%"))
            ]
        );
    }

    #[test]
    fn full_lootrun() {
        let state = parse_lootrun_sidebar(&[
            "§6§lTracked Quest:",
            "§fThe Envoy",
            "À",
            "§b§lLootrun:",
            "§7- Time Left: §b05:32",
            "§7- Challenges: §f3§7/10",
            "§7Reward Pulls: §f12",
            "§aBoons (2):",
            "§7- §a+20% Damage",
            "§7- Gambler: extra pull",
            "§cCurses:",
            "§7- §c-10% Health",
            "ÀÀ",
            "Choose a beacon!",
            "§a§lDaily Objective:",
            "§7- Challenges: 9/9",
        ]);
        assert_eq!(
            state,
            Some(LootrunState {
                active: true,
                time_remaining_secs: Some(332),
                challenges_done: 3,
                challenges_total: 10,
                pulls: 12,
                boons: vec!["+20% Damage".into(), "Gambler: extra pull".into()],
                curses: vec!["-10% Health".into()],
            })
        );
    }

    #[test]
    fn lootrun_with_inline_lists() {
        let state = parse_lootrun_sidebar(&[
            "★ Lootrun",
            "4m 5s left",
            "Challenges: 2",
            "Boons: Speed, Strength",
            "Curses: None",
            "World: WC12",
            "Something",
        ])
        .unwrap();
        assert_eq!(state.time_remaining_secs, Some(245));
        assert_eq!((state.challenges_done, state.challenges_total), (2, 0));
        assert_eq!(state.boons, ["Speed", "Strength"]);
        assert!(state.curses.is_empty());
    }

    #[test]
    fn finished_lootrun_is_inactive() {
        for lines in [
            &["§aLootrun Completed!", "Pulls: 7"][..],
            &["Lootrun: Failed", "Pulls: 7"],
            &["Lootrun:", "Lootrun ended", "Pulls: 7"],
        ] {
            let state = parse_lootrun_sidebar(lines).unwrap();
            assert!(!state.active, "{lines:?}");
            assert_eq!(state.pulls, 7, "{lines:?}");
        }
    }

    #[test]
    fn sidebar_without_a_lootrun() {
        assert_eq!(parse_lootrun_sidebar(&NONE), None);
        assert_eq!(parse_lootrun_sidebar(&["Challenges: 3/10"]), None);
        // The task of a quest.
        assert_eq!(parse_lootrun_sidebar(&["Lootrun Master at"]), None);
    }

    #[test]
    fn a_bare_lootrun_header_is_active() {
        assert_eq!(
            parse_lootrun_sidebar(&["§b§lLootrun:"]),
            Some(LootrunState {
                active: true,
                ..LootrunState::default()
            })
        );
    }

    #[test]
    fn full_raid() {
        let state = parse_raid_sidebar(&[
            "§e§lRaid: §fNest of the Grootslangs",
            "§7Room: §f2/4",
            "§7Time Left: §b12:05",
            "§7Objective:",
            "§fKill the slimes and",
            "§fcollect the gems",
            "À",
            "§eParty:",
            "- Bob",
        ]);
        assert_eq!(
            state,
            Some(RaidState {
                name: "Nest of the Grootslangs".into(),
                room: Some("2/4".into()),
                time_remaining_secs: Some(725),
                objective: Some("Kill the slimes and collect the gems".into()),
            })
        );
    }

    #[test]
    fn raid_named_under_or_by_its_header() {
        for lines in [
            &["Raid:", "The Canyon Colossus", "Room 3", "- Reach the top"][..],
            &["§6The Canyon Colossus", "Room 3", "- Reach the top"],
        ] {
            let state = parse_raid_sidebar(lines).unwrap();
            assert_eq!(state.name, "The Canyon Colossus", "{lines:?}");
            assert_eq!(state.room.as_deref(), Some("3"), "{lines:?}");
            assert_eq!(state.objective.as_deref(), Some("Reach the top"));
            assert_eq!(state.time_remaining_secs, None);
        }
    }

    #[test]
    fn raid_without_a_name() {
        let state = parse_raid_sidebar(&["Raid:", "- Slay the guardian", "01:00"]).unwrap();
        assert_eq!(state.name, "");
        assert_eq!(state.objective.as_deref(), Some("Slay the guardian"));
        assert_eq!(state.time_remaining_secs, Some(60));
    }

    #[test]
    fn sidebar_without_a_raid() {
        assert_eq!(parse_raid_sidebar(&NONE), None);
        assert_eq!(parse_raid_sidebar(&["Objective: Kill", "Room: 1"]), None);
        assert_eq!(
            parse_raid_sidebar(&["Go to The Canyon Colossus", "Raiders camp"]),
            None
        );
    }

    #[test]
    fn a_lootrun_and_a_raid_do_not_mix() {
        let lines = ["Lootrun:", "Time: 1:00", "Raid: X", "Time: 2:00"];
        let lootrun = parse_lootrun_sidebar(&lines).unwrap();
        let raid = parse_raid_sidebar(&lines).unwrap();
        assert_eq!(lootrun.time_remaining_secs, Some(60));
        assert_eq!(raid.time_remaining_secs, Some(120));
    }
}
