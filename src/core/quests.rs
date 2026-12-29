//! Quest, mini-quest and discovery tracking: the tracked objective's coordinates, a mini-quest's
//! count, and the discoveries announced during the session.

use crate::core::sidebar;
use crate::core::text_strip::clean;

/// A position named by a text. `y` is absent from the two-number forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coords {
    pub x: i32,
    pub y: Option<i32>,
    pub z: i32,
}

impl Coords {
    /// The distance in blocks from a position. Height is ignored when `y` is unknown.
    pub fn distance_to(self, x: f64, y: f64, z: f64) -> f64 {
        let flat = (f64::from(self.x) - x).hypot(f64::from(self.z) - z);
        self.y.map_or(flat, |own| flat.hypot(f64::from(own) - y))
    }
}

/// The first position in `text`: `[x, y, z]` or `(x, y, z)`, or else `at x, z` (or `at x, y, z`).
pub fn extract_coords(text: &str) -> Option<Coords> {
    let text = clean(text);
    bracketed(&text).or_else(|| after_at(&text))
}

fn bracketed(text: &str) -> Option<Coords> {
    text.char_indices().find_map(|(i, open)| {
        let close = match open {
            '[' => ']',
            '(' => ')',
            _ => return None,
        };
        let (inner, _) = text[i + 1..].split_once(close)?;
        let mut parts = inner.split(',').map(|part| part.trim().parse::<i32>().ok());
        let (x, y, z) = (parts.next()??, parts.next()??, parts.next()??);
        parts
            .next()
            .is_none()
            .then_some(Coords { x, y: Some(y), z })
    })
}

fn after_at(text: &str) -> Option<Coords> {
    let lower = text.to_ascii_lowercase();
    lower.match_indices("at ").find_map(|(i, word)| {
        // `at` must be a word of its own, not the end of `Combat`.
        if lower[..i].ends_with(char::is_alphanumeric) {
            return None;
        }
        let (first, rest) = leading_int(&lower[i + word.len()..])?;
        // The space is required, so that `at 1,000 XP` is not a position.
        let (second, rest) = leading_int(rest.strip_prefix(", ")?)?;
        let third = rest.strip_prefix(", ").and_then(leading_int);
        Some(match third {
            Some((z, _)) => Coords {
                x: first,
                y: Some(second),
                z,
            },
            None => Coords {
                x: first,
                y: None,
                z: second,
            },
        })
    })
}

/// The integer `text` starts with, and what follows it. A number running into letters is not one.
fn leading_int(text: &str) -> Option<(i32, &str)> {
    let sign = usize::from(text.starts_with('-'));
    let end = text[sign..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(text.len(), |i| i + sign);
    let (number, rest) = text.split_at(end);
    if rest.starts_with(char::is_alphabetic) {
        return None;
    }
    Some((number.parse().ok()?, rest))
}

/// The quest being followed, with the position its objective names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedQuest {
    pub name: String,
    /// The next step, without formatting.
    pub objective: String,
    pub coords: Option<Coords>,
}

impl TrackedQuest {
    pub fn new(name: &str, objective: &str) -> Self {
        let objective = clean(objective);
        Self {
            name: clean(name),
            coords: extract_coords(&objective),
            objective,
        }
    }

    /// The quest the sidebar shows as tracked.
    pub fn from_sidebar(quest: &sidebar::TrackedQuest) -> Self {
        Self::new(&quest.name, &quest.task)
    }

    /// The distance in blocks to the objective, if it names a position.
    pub fn distance_to(&self, x: f64, y: f64, z: f64) -> Option<f64> {
        self.coords.map(|coords| coords.distance_to(x, y, z))
    }
}

/// Verbs that open a mini-quest objective. Other counts, such as `Health 100/200`, are not one.
const MINI_QUEST_VERBS: [&str; 8] = [
    "slay", "kill", "defeat", "gather", "collect", "mine", "chop", "fish",
];

/// How far a mini-quest objective is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MiniQuestProgress {
    /// The verb, as shown.
    pub action: String,
    /// What is counted, empty when the line doesn't say.
    pub target: String,
    pub current: u32,
    /// Never zero. A line showing only a percentage counts out of 100.
    pub required: u32,
}

impl MiniQuestProgress {
    /// Reads `Slay 25/50 Zombies`, `Gather Oak Logs: [10/20]` or `Gather Oak Logs (40%)`.
    pub fn parse(line: &str) -> Option<Self> {
        let line = clean(line);
        let line = line.trim_start_matches(['-', ' ']);
        let mut words = line.split_whitespace();
        let action = words.next()?;
        if !MINI_QUEST_VERBS
            .iter()
            .any(|verb| action.eq_ignore_ascii_case(verb))
        {
            return None;
        }

        let mut count = None;
        let mut target = Vec::new();
        for word in words {
            match count.is_none().then(|| parse_count(word)).flatten() {
                Some(found) => count = Some(found),
                None => target.push(word),
            }
        }
        let (current, required) = count?;
        Some(Self {
            action: action.to_owned(),
            target: target.join(" ").trim_end_matches(':').to_owned(),
            current,
            required,
        })
    }

    /// Completion from 0 to 100.
    pub fn percent(&self) -> f32 {
        (self.current as f32 / self.required as f32 * 100.0).min(100.0)
    }

    pub fn is_complete(&self) -> bool {
        self.current >= self.required
    }
}

/// `25/50` or `40%`, possibly in brackets.
fn parse_count(word: &str) -> Option<(u32, u32)> {
    let word = word.trim_matches(['[', ']', '(', ')', '.', ',', ':']);
    let (current, required) = match word.strip_suffix('%') {
        Some(percent) => (percent.parse().ok()?, 100),
        None => {
            let (current, required) = word.split_once('/')?;
            (current.parse().ok()?, required.parse().ok()?)
        }
    };
    (required > 0).then_some((current, required))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiscoveryKind {
    Territory,
    World,
    Secret,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discovery {
    pub kind: DiscoveryKind,
    pub name: String,
}

/// The headings that announce a discovery, in lowercase.
const DISCOVERY_HEADINGS: [(&str, DiscoveryKind); 9] = [
    ("area discovered", DiscoveryKind::Territory),
    ("new area discovered", DiscoveryKind::Territory),
    ("territory discovered", DiscoveryKind::Territory),
    ("territorial discovery", DiscoveryKind::Territory),
    ("world discovery", DiscoveryKind::World),
    ("world discovered", DiscoveryKind::World),
    ("secret discovery", DiscoveryKind::Secret),
    ("secret discovered", DiscoveryKind::Secret),
    ("secret area discovered", DiscoveryKind::Secret),
];

/// The discoveries announced this session, each counted once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscoveryTracker {
    found: Vec<Discovery>,
}

impl DiscoveryTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a chat line such as `Area Discovered: Ragni (+5 XP)`, and returns the discovery if
    /// it is a new one. The heading must open the line, so that a player's message is not taken for
    /// an announcement.
    pub fn observe_chat(&mut self, line: &str) -> Option<Discovery> {
        let line = clean(line);
        let (heading, name) = line.split_once(':')?;
        self.record(heading_kind(heading)?, name)
    }

    /// Records a title: either a heading with the name in the subtitle, or a whole chat-like line
    /// in one of the two.
    pub fn observe_title(&mut self, title: &str, subtitle: &str) -> Option<Discovery> {
        match heading_kind(&clean(title)) {
            Some(kind) => self.record(kind, &clean(subtitle)),
            None => self
                .observe_chat(title)
                .or_else(|| self.observe_chat(subtitle)),
        }
    }

    /// The session's discoveries, oldest first.
    pub fn discoveries(&self) -> &[Discovery] {
        &self.found
    }

    pub fn count(&self) -> usize {
        self.found.len()
    }

    pub fn count_of(&self, kind: DiscoveryKind) -> usize {
        self.found.iter().filter(|found| found.kind == kind).count()
    }

    pub fn clear(&mut self) {
        self.found.clear();
    }

    fn record(&mut self, kind: DiscoveryKind, name: &str) -> Option<Discovery> {
        // The experience reward is not part of the name.
        let name = match name.rsplit_once('(') {
            Some((before, reward)) if reward.starts_with('+') => before,
            _ => name,
        };
        let name = name.trim_matches([' ', '[', ']']);
        if name.is_empty() {
            return None;
        }
        let discovery = Discovery {
            kind,
            name: name.to_owned(),
        };
        // Chat and title both announce the same discovery.
        if self.found.contains(&discovery) {
            return None;
        }
        self.found.push(discovery.clone());
        Some(discovery)
    }
}

/// The kind `heading` announces, ignoring case and the decoration around it.
fn heading_kind(heading: &str) -> Option<DiscoveryKind> {
    let heading = heading.trim_matches(|c: char| !c.is_alphanumeric());
    DISCOVERY_HEADINGS
        .iter()
        .find(|(known, _)| heading.eq_ignore_ascii_case(known))
        .map(|&(_, kind)| kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coords(x: i32, y: impl Into<Option<i32>>, z: i32) -> Option<Coords> {
        Some(Coords { x, y: y.into(), z })
    }

    #[test]
    fn extracts_every_coordinate_format() {
        assert_eq!(
            extract_coords("Go to [123, 64, -456]"),
            coords(123, 64, -456)
        );
        assert_eq!(
            extract_coords("§7Talk to Aledar §f[-120, 45, 890]"),
            coords(-120, 45, 890)
        );
        assert_eq!(extract_coords("Cave (1,2,3)."), coords(1, 2, 3));
        assert_eq!(
            extract_coords("Meet them at 123, -456."),
            coords(123, None, -456)
        );
        assert_eq!(extract_coords("At 5, 6, 7"), coords(5, 6, 7));
        assert_eq!(
            extract_coords("[Lv. 5] (optional) [1, 2, 3]"),
            coords(1, 2, 3)
        );
    }

    #[test]
    fn rejects_what_is_not_a_position() {
        for text in [
            "",
            "Slay [25/50] mobs",
            "[1, 2]",
            "(1, 2, 3, 4)",
            "Combat 12, 30",
            "Sold at 1,000 emeralds",
            "Wait at 5 minutes",
            "at 12, 30s left",
            "[99999999999, 1, 2]",
        ] {
            assert_eq!(extract_coords(text), None, "{text}");
        }
    }

    #[test]
    fn tracked_quest_from_the_sidebar() {
        let quest = TrackedQuest::from_sidebar(&sidebar::TrackedQuest {
            kind: "Quest".into(),
            name: "King's Recruit".into(),
            task: "§7Go to [3, 0, 4]".into(),
        });
        assert_eq!(quest.name, "King's Recruit");
        assert_eq!(quest.objective, "Go to [3, 0, 4]");
        assert_eq!(quest.distance_to(0.0, 0.0, 0.0), Some(5.0));
        assert_eq!(
            TrackedQuest::new("Q", "Talk").distance_to(0.0, 0.0, 0.0),
            None
        );
    }

    #[test]
    fn distance_without_height() {
        let coords = extract_coords("at 3, 4").unwrap();
        assert_eq!(coords.distance_to(0.0, 100.0, 0.0), 5.0);
    }

    #[test]
    fn mini_quest_counts() {
        let slay = MiniQuestProgress::parse("§7- Slay §f25/50§7 Rotten Zombies").unwrap();
        assert_eq!(slay.action, "Slay");
        assert_eq!(slay.target, "Rotten Zombies");
        assert_eq!((slay.current, slay.required), (25, 50));
        assert_eq!(slay.percent(), 50.0);
        assert!(!slay.is_complete());

        let gather = MiniQuestProgress::parse("Gather Oak Logs: [20/20]").unwrap();
        assert_eq!(gather.target, "Oak Logs");
        assert!(gather.is_complete());

        let percent = MiniQuestProgress::parse("Gather Oak Logs (40%)").unwrap();
        assert_eq!(percent.percent(), 40.0);

        let over = MiniQuestProgress::parse("Slay 12/10 Spiders").unwrap();
        assert_eq!(over.percent(), 100.0);
    }

    #[test]
    fn other_lines_are_not_mini_quests() {
        for line in [
            "",
            "Health 100/200",
            "Slay the Dragon",
            "Slay 1/0 mobs",
            "Bob: Slay 1/2 mobs",
        ] {
            assert_eq!(MiniQuestProgress::parse(line), None, "{line}");
        }
    }

    #[test]
    fn counts_each_discovery_once() {
        let mut tracker = DiscoveryTracker::new();
        let ragni = tracker.observe_chat("§e§lArea Discovered: §rRagni (+5 XP)");
        assert_eq!(
            ragni,
            Some(Discovery {
                kind: DiscoveryKind::Territory,
                name: "Ragni".into()
            })
        );
        assert_eq!(tracker.observe_title("§eArea Discovered", "§fRagni"), None);
        assert!(
            tracker
                .observe_title("[Secret Discovery]", "Hidden Cave (East)")
                .is_some()
        );
        assert!(
            tracker
                .observe_title("", "World Discovery: The Portal")
                .is_some()
        );
        assert_eq!(tracker.count(), 3);
        assert_eq!(tracker.count_of(DiscoveryKind::Secret), 1);
        assert_eq!(tracker.discoveries()[1].name, "Hidden Cave (East)");

        tracker.clear();
        assert_eq!(tracker.count(), 0);
    }

    #[test]
    fn players_cannot_announce_discoveries() {
        let mut tracker = DiscoveryTracker::new();
        for line in [
            "<Bob> Area Discovered: Fake",
            "Bob: Area Discovered: Fake",
            "[Bob -> You] Secret Discovery: Fake",
            "Area Discovered:",
            "Area Discovered",
        ] {
            assert_eq!(tracker.observe_chat(line), None, "{line}");
        }
        assert_eq!(tracker.count(), 0);
    }
}
