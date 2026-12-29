//! Chat quality of life: the Bomb Bell tracker, territory war alerts, coordinates posted in chat
//! and mentions of the player.
//!
//! A player can type any server text, after their name. The server's own announcements are
//! therefore only read from the start of a line, and never with a `name:` before them.

use crate::core::quests::{Coords, extract_coords};
use crate::core::text_strip::clean;

/// How long an attack without an announced start time stays listed.
const UNTIMED_ATTACK_SECS: u64 = 5 * 60;

const WORLD_X: std::ops::RangeInclusive<i32> = -3000..=3000;
const WORLD_Z: std::ops::RangeInclusive<i32> = -6500..=1000;
const WORLD_Y: std::ops::RangeInclusive<i32> = -64..=320;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BombKind {
    CombatXp,
    Loot,
    Dungeon,
    ProfessionXp,
    ProfessionSpeed,
    LootChest,
    Other(String),
}

impl BombKind {
    /// The kind for the name an announcement gives before `Bomb`.
    pub fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "combat xp" | "combat experience" => Self::CombatXp,
            "loot" => Self::Loot,
            "dungeon" | "free dungeon entry" => Self::Dungeon,
            "profession xp" | "profession experience" => Self::ProfessionXp,
            "profession speed" => Self::ProfessionSpeed,
            "loot chest" | "more chest loot" => Self::LootChest,
            _ => Self::Other(name.to_owned()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::CombatXp => "Combat XP",
            Self::Loot => "Loot",
            Self::Dungeon => "Dungeon",
            Self::ProfessionXp => "Profession XP",
            Self::ProfessionSpeed => "Profession Speed",
            Self::LootChest => "Loot Chest",
            Self::Other(name) => name,
        }
    }

    pub fn duration_secs(&self) -> u64 {
        match self {
            Self::Dungeon | Self::ProfessionSpeed => 10 * 60,
            _ => 20 * 60,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveBomb {
    pub player: String,
    pub kind: BombKind,
    pub world: String,
    pub expires_at: u64,
}

impl ActiveBomb {
    pub fn remaining_secs(&self, now_secs: u64) -> u64 {
        self.expires_at.saturating_sub(now_secs)
    }
}

/// A Bomb Bell announcement: `<player> has thrown a <type> Bomb on <world>`, with or without its
/// `[Bomb Bell]` tag or the glyphs the server puts there.
pub fn parse_bomb_bell(plain: &str, now_secs: u64) -> Option<ActiveBomb> {
    let line = clean(plain);
    let body = strip_tag(&line, "Bomb Bell");
    let (player, rest) = body.split_once(" has thrown ")?;
    let rest = rest
        .strip_prefix("a ")
        .or_else(|| rest.strip_prefix("an "))?;
    let (name, world) = rest.split_once(" Bomb on ")?;
    let world = world.trim_end_matches(['.', '!']);
    if !is_server_name(player)
        || name.is_empty()
        || world.is_empty()
        || !world.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return None;
    }
    let kind = BombKind::from_name(name);
    Some(ActiveBomb {
        player: player.to_owned(),
        expires_at: now_secs.saturating_add(kind.duration_secs()),
        kind,
        world: world.to_owned(),
    })
}

/// The kind of bomb a `<player>'s <type> Bomb has expired!` line ends, which the server sends
/// for the player's own world.
pub fn parse_bomb_expired(plain: &str) -> Option<BombKind> {
    let line = clean(plain);
    let (before, _) = line.split_once(" Bomb has expired!")?;
    // A player's message has their name and a mark in front.
    if before.contains([':', '<', '>', '➤', '→']) {
        return None;
    }
    let lower = before.to_ascii_lowercase();
    [
        "combat xp",
        "combat experience",
        "loot",
        "dungeon",
        "free dungeon entry",
        "profession xp",
        "profession experience",
        "profession speed",
        "loot chest",
        "more chest loot",
    ]
    .iter()
    .find(|name| lower.ends_with(&format!(" {name}")))
    .map(|name| BombKind::from_name(name))
}

/// `line` without a leading `[tag]`, if it has that one.
fn strip_tag<'a>(line: &'a str, tag: &str) -> &'a str {
    line.strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .filter(|(found, _)| found.eq_ignore_ascii_case(tag))
        .map_or(line, |(_, rest)| rest.trim_start())
}

/// Whether `name` can be what a server line names: not empty, and free of the marks that put a
/// sender in front of a player's text.
fn is_server_name(name: &str) -> bool {
    !name.is_empty() && !name.contains([':', '<', '>', '[', ']', '➤', '→'])
}

fn duration_text(secs: u64) -> String {
    format!("{}m {:02}s", secs / 60, secs % 60)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BombTracker {
    bombs: Vec<ActiveBomb>,
}

impl BombTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a bomb, replacing an earlier one of the same player, kind and world.
    pub fn record(&mut self, bomb: ActiveBomb) {
        self.bombs.retain(|old| {
            old.player != bomb.player || old.kind != bomb.kind || old.world != bomb.world
        });
        self.bombs.push(bomb);
    }

    /// Ends the bomb of `kind` on `world` that was due first, as the server says one has ended.
    pub fn expire(&mut self, kind: &BombKind, world: &str, now_secs: u64) {
        self.prune(now_secs);
        let first = self
            .bombs
            .iter()
            .enumerate()
            .filter(|(_, bomb)| bomb.kind == *kind && bomb.world.eq_ignore_ascii_case(world))
            .min_by_key(|(_, bomb)| bomb.expires_at)
            .map(|(index, _)| index);
        if let Some(index) = first {
            self.bombs.remove(index);
        }
    }

    pub fn prune(&mut self, now_secs: u64) {
        self.bombs.retain(|bomb| bomb.expires_at > now_secs);
    }

    /// Bombs still running, the first to expire first.
    pub fn active(&self, now_secs: u64) -> Vec<&ActiveBomb> {
        let mut active: Vec<_> = self
            .bombs
            .iter()
            .filter(|bomb| bomb.expires_at > now_secs)
            .collect();
        active.sort_by_key(|bomb| bomb.expires_at);
        active
    }

    /// One line per running bomb, for `/wynn bombs`.
    pub fn format_bombs(&self, now_secs: u64) -> Vec<String> {
        self.active(now_secs)
            .into_iter()
            .map(|bomb| {
                format!(
                    "{} on {}: {} left ({})",
                    bomb.kind.name(),
                    bomb.world,
                    duration_text(bomb.remaining_secs(now_secs)),
                    bomb.player
                )
            })
            .collect()
    }

    /// The number of running bombs and the next one to expire.
    pub fn hud_summary(&self, now_secs: u64) -> Option<String> {
        let active = self.active(now_secs);
        let next = active.first()?;
        Some(format!(
            "Bombs: {} | {} {} {}",
            active.len(),
            next.kind.name(),
            next.world,
            duration_text(next.remaining_secs(now_secs))
        ))
    }
}

/// What a war line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerritoryEvent {
    WarQueued { territory: String, in_secs: u64 },
    Attacked { territory: String },
    Captured { territory: String, guild: String },
}

/// Reads `The war for <territory> will start in <time>`, `Your territory <territory> is being
/// attacked`, `<guild> has taken control of <territory>` and `[<guild>] captured the territory
/// <territory>`, with or without a `[WAR]` tag.
pub fn parse_territory_event(plain: &str) -> Option<TerritoryEvent> {
    let line = clean(plain);
    let body = strip_tag(&line, "WAR");

    if let Some(rest) = body.strip_prefix("The war for ") {
        let (territory, time) = rest.rsplit_once(" will start in ")?;
        return is_server_name(territory).then_some(TerritoryEvent::WarQueued {
            territory: territory.to_owned(),
            in_secs: parse_countdown(time.trim_end_matches(['.', '!']))?,
        });
    }
    if let Some(rest) = body.strip_prefix("Your territory ") {
        let (territory, _) = rest.split_once(" is being attacked")?;
        return is_server_name(territory).then(|| TerritoryEvent::Attacked {
            territory: territory.to_owned(),
        });
    }

    let (guild, territory) = [
        " has taken control of ",
        " has captured the territory ",
        " captured the territory ",
    ]
    .iter()
    .find_map(|verb| body.split_once(verb))?;
    let guild = guild
        .strip_prefix('[')
        .and_then(|g| g.strip_suffix(']'))
        .unwrap_or(guild);
    let territory = territory.trim_end_matches(['.', '!']);
    (is_server_name(guild) && is_server_name(territory)).then(|| TerritoryEvent::Captured {
        territory: territory.to_owned(),
        guild: guild.to_owned(),
    })
}

/// `mm:ss`, or `1 minute and 30 seconds` with either part alone.
fn parse_countdown(time: &str) -> Option<u64> {
    if let Some((minutes, seconds)) = time.split_once(':') {
        let minutes: u64 = minutes.parse().ok()?;
        let seconds: u64 = seconds.parse().ok()?;
        return (seconds < 60).then(|| minutes.checked_mul(60)?.checked_add(seconds))?;
    }
    let mut total: u64 = 0;
    let mut words = time.split(' ').filter(|word| *word != "and");
    let mut read_any = false;
    while let Some(number) = words.next() {
        let unit = match words.next()? {
            "minute" | "minutes" => 60,
            "second" | "seconds" => 1,
            _ => return None,
        };
        total = total.checked_add(number.parse::<u64>().ok()?.checked_mul(unit)?)?;
        read_any = true;
    }
    read_any.then_some(total)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerritoryAttack {
    pub territory: String,
    /// When the war starts, if the server said.
    pub starts_at: Option<u64>,
    pub expires_at: u64,
}

impl TerritoryAttack {
    fn describe(&self, now_secs: u64) -> String {
        match self.starts_at {
            Some(start) => format!(
                "{}: war in {}",
                self.territory,
                duration_text(start.saturating_sub(now_secs))
            ),
            None => format!("{}: under attack", self.territory),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerritoryAlertTracker {
    attacks: Vec<TerritoryAttack>,
}

impl TerritoryAlertTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies a chat line, and returns what it said if it was a war line.
    pub fn observe(&mut self, plain: &str, now_secs: u64) -> Option<TerritoryEvent> {
        self.prune(now_secs);
        let event = parse_territory_event(plain)?;
        match &event {
            TerritoryEvent::WarQueued { territory, in_secs } => {
                let start = now_secs.saturating_add(*in_secs);
                self.remove(territory);
                self.attacks.push(TerritoryAttack {
                    territory: territory.clone(),
                    starts_at: Some(start),
                    expires_at: start,
                });
            }
            TerritoryEvent::Attacked { territory } => {
                // A known start time says more than this line does.
                if !self.attacks.iter().any(|a| a.territory == *territory) {
                    self.attacks.push(TerritoryAttack {
                        territory: territory.clone(),
                        starts_at: None,
                        expires_at: now_secs.saturating_add(UNTIMED_ATTACK_SECS),
                    });
                }
            }
            TerritoryEvent::Captured { territory, .. } => self.remove(territory),
        }
        Some(event)
    }

    fn remove(&mut self, territory: &str) {
        self.attacks.retain(|a| a.territory != territory);
    }

    pub fn prune(&mut self, now_secs: u64) {
        self.attacks.retain(|a| a.expires_at > now_secs);
    }

    /// Current attacks: timed wars by start, then the others.
    pub fn active(&self, now_secs: u64) -> Vec<&TerritoryAttack> {
        let mut active: Vec<_> = self
            .attacks
            .iter()
            .filter(|a| a.expires_at > now_secs)
            .collect();
        active.sort_by_key(|a| (a.starts_at.is_none(), a.expires_at));
        active
    }

    pub fn format_alerts(&self, now_secs: u64) -> Vec<String> {
        self.active(now_secs)
            .into_iter()
            .map(|a| a.describe(now_secs))
            .collect()
    }

    /// The most urgent attack, and how many more there are.
    pub fn hud_summary(&self, now_secs: u64) -> Option<String> {
        let active = self.active(now_secs);
        let first = active.first()?.describe(now_secs);
        Some(match active.len() - 1 {
            0 => first,
            more => format!("{first} (+{more})"),
        })
    }
}

/// The first position in a chat line that lies inside the Wynncraft map: the formats of
/// [`extract_coords`], else a bare `x, y, z` or `x, z`.
pub fn extract_chat_coords(plain: &str) -> Option<Coords> {
    let line = clean(plain);
    extract_coords(&line)
        .filter(|c| in_world(*c))
        .or_else(|| bare_coords(&line))
}

fn in_world(c: Coords) -> bool {
    WORLD_X.contains(&c.x) && WORLD_Z.contains(&c.z) && c.y.is_none_or(|y| WORLD_Y.contains(&y))
}

fn bare_coords(line: &str) -> Option<Coords> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !starts_number(bytes, i) {
            i += 1;
            continue;
        }
        let (numbers, end, grouped) = number_list(line, i);
        // A number running into a unit, a percentage or a decimal is not a coordinate.
        let tail = &line[end..];
        let runs_on = tail.starts_with(|c: char| c.is_alphanumeric() || c == '%')
            || tail
                .strip_prefix('.')
                .is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()));
        if !runs_on && !grouped {
            let found = match numbers[..] {
                [Some(x), Some(y), Some(z)] => Some(Coords { x, y: Some(y), z }),
                // Small pairs are usually counts: `5, 6`.
                [Some(x), Some(z)] if x.unsigned_abs() >= 100 || z.unsigned_abs() >= 100 => {
                    Some(Coords { x, y: None, z })
                }
                _ => None,
            };
            if let Some(coords) = found.filter(|c| in_world(*c)) {
                return Some(coords);
            }
        }
        i = end.max(i + 1);
    }
    None
}

/// Whether a number starts at `i`, rather than continuing a word, decimal, time or level.
fn starts_number(bytes: &[u8], i: usize) -> bool {
    let digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
    if !(digit(i) || bytes[i] == b'-' && digit(i + 1)) {
        return false;
    }
    let Some(before) = i.checked_sub(1) else {
        return true;
    };
    match bytes[before] {
        b'.' | b'/' | b'+' | b'#' | b'-' | b'_' => false,
        b':' => !before.checked_sub(1).is_some_and(digit),
        other => !other.is_ascii_alphanumeric(),
    }
}

/// The comma-separated integers from `start`, where they end, and whether they read as one number
/// with thousands separators (`1,000,000`). A number too large for `i32` is `None`.
fn number_list(line: &str, start: usize) -> (Vec<Option<i32>>, usize, bool) {
    let bytes = line.as_bytes();
    let mut numbers = Vec::new();
    let mut grouped = true;
    let mut from = start;
    loop {
        let mut end = from + usize::from(bytes[from] == b'-');
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        numbers.push(line[from..end].parse().ok());
        let Some(rest) = line[end..].strip_prefix(',') else {
            return (numbers, end, grouped && from != start);
        };
        let next = rest.trim_start_matches(' ');
        let digits = next.strip_prefix('-').unwrap_or(next);
        if !digits.starts_with(|c: char| c.is_ascii_digit()) {
            return (numbers, end, grouped && from != start);
        }
        let group = next.bytes().take_while(u8::is_ascii_digit).count();
        grouped &= next.len() == rest.len() && group == 3;
        from = line.len() - next.len();
    }
}

/// The last position posted in chat, for `/wynn wp chat`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatCoordsTracker {
    /// The position and the cleaned line that gave it.
    pub last_chat_coords: Option<([f64; 3], String)>,
}

impl ChatCoordsTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Remembers the position in a line, if it has one. `fallback_y`, usually the player's height,
    /// stands in for a missing one.
    pub fn observe(&mut self, plain: &str, fallback_y: f64) -> Option<[f64; 3]> {
        let coords = extract_chat_coords(plain)?;
        let position = [
            f64::from(coords.x),
            coords.y.map_or(fallback_y, f64::from),
            f64::from(coords.z),
        ];
        self.last_chat_coords = Some((position, clean(plain)));
        Some(position)
    }
}

/// The username or alias that another player's message mentions, as a whole word in any case.
///
/// Only lines with a sender (`name: text` or `<name> text`) count, and only their text: not the
/// server's announcements, nor the player's own messages.
pub fn detect_mention<'a>(
    plain: &str,
    username: &'a str,
    aliases: &'a [String],
) -> Option<&'a str> {
    let line = clean(plain);
    let (header, body) = line
        .strip_prefix('<')
        .and_then(|rest| rest.split_once('>'))
        .or_else(|| line.split_once(':'))?;
    let names = || {
        std::iter::once(username)
            .chain(aliases.iter().map(String::as_str))
            .map(str::trim)
            .filter(|name| !name.is_empty())
    };
    let sender = sender_of(header).to_lowercase();
    if names().any(|name| name.to_lowercase() == sender) {
        return None;
    }
    let body = body.to_lowercase();
    names().find(|name| contains_word(&body, &name.to_lowercase()))
}

/// The sender in what precedes a message: without its `[...]` tags, or a whisper's receiver.
fn sender_of(header: &str) -> &str {
    let mut rest = header.trim();
    while let Some((_, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        rest = after.trim_start();
    }
    // A whisper may be wrapped whole: `[from ➤ to]`.
    if rest.is_empty() {
        rest = header.trim().trim_start_matches('[').trim_end_matches(']');
    }
    rest.split(['➤', '→'])
        .next()
        .unwrap_or_default()
        .trim_end_matches(['-', ' '])
        .trim()
}

fn contains_word(text: &str, word: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    text.char_indices().any(|(i, _)| {
        text[i..].starts_with(word)
            && !text[..i].ends_with(is_word)
            && !text[i + word.len()..].starts_with(is_word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bomb(line: &str) -> Option<ActiveBomb> {
        parse_bomb_bell(line, 1000)
    }

    #[test]
    fn parses_bomb_bells() {
        let tagged = bomb("[Bomb Bell] Wanytails has thrown a Combat XP Bomb on NA3").unwrap();
        assert_eq!(tagged.player, "Wanytails");
        assert_eq!(tagged.kind, BombKind::CombatXp);
        assert_eq!(tagged.world, "NA3");
        assert_eq!(tagged.expires_at, 1000 + 20 * 60);

        let live = bomb(
            "§#fddd5cff\u{E01E}\u{E002} xX_NoScope_Xx has thrown a §#f3e6b2ffProfession \
             Experience Bomb§#fddd5cff  on §#f3e6b2ff§nEU5",
        )
        .unwrap();
        assert_eq!(live.kind, BombKind::ProfessionXp);
        assert_eq!(live.world, "EU5");
    }

    #[test]
    fn knows_every_bomb_kind() {
        for (name, kind, minutes) in [
            ("Combat Experience", BombKind::CombatXp, 20),
            ("Loot", BombKind::Loot, 20),
            ("Free Dungeon Entry", BombKind::Dungeon, 10),
            ("Dungeon", BombKind::Dungeon, 10),
            ("Profession Speed", BombKind::ProfessionSpeed, 10),
            ("More Chest Loot", BombKind::LootChest, 20),
            ("Party", BombKind::Other("Party".to_owned()), 20),
        ] {
            let found = bomb(&format!("A has thrown a {name} Bomb on AS1.")).unwrap();
            assert_eq!(found.kind, kind);
            assert_eq!(found.kind.duration_secs(), minutes * 60);
        }
    }

    #[test]
    fn players_cannot_throw_bombs_by_typing() {
        for line in [
            "Bob: Al has thrown a Loot Bomb on NA1",
            "<Bob> Al has thrown a Loot Bomb on NA1",
            "[Lv. 100] Bob: [Bomb Bell] Al has thrown a Loot Bomb on NA1",
            "Al has thrown a Loot Bomb on NA1 lol",
            "Al has thrown a snowball",
        ] {
            assert_eq!(bomb(line), None, "{line}");
        }
    }

    #[test]
    fn tracks_and_expires_bombs() {
        let mut tracker = BombTracker::new();
        assert_eq!(tracker.hud_summary(1000), None);
        tracker.record(bomb("A has thrown a Loot Bomb on NA1").unwrap());
        tracker.record(bomb("B has thrown a Dungeon Bomb on EU2").unwrap());
        tracker.record(bomb("A has thrown a Loot Bomb on NA1").unwrap());

        assert_eq!(
            tracker.format_bombs(1055),
            [
                "Dungeon on EU2: 9m 05s left (B)",
                "Loot on NA1: 19m 05s left (A)"
            ]
        );
        assert_eq!(
            tracker.hud_summary(1055).as_deref(),
            Some("Bombs: 2 | Dungeon EU2 9m 05s")
        );
        assert_eq!(tracker.active(1600).len(), 1);
        tracker.prune(2200);
        assert_eq!(tracker, BombTracker::new());
    }

    #[test]
    fn an_announced_expiry_ends_the_bomb_early() {
        let mut tracker = BombTracker::new();
        tracker.record(bomb("A has thrown a Loot Bomb on NA1").unwrap());
        tracker.record(bomb("B has thrown a Loot Bomb on EU2").unwrap());
        let line = "A's Loot Bomb has expired! You can buy bombs in the store.";
        let kind = parse_bomb_expired(line).unwrap();
        assert_eq!(kind, BombKind::Loot);
        tracker.expire(&kind, "NA1", 1100);
        assert_eq!(
            tracker.hud_summary(1100).as_deref(),
            Some("Bombs: 1 | Loot EU2 18m 20s")
        );
        assert_eq!(
            parse_bomb_expired("A's Loot Chest Bomb has expired!"),
            Some(BombKind::LootChest)
        );
        assert_eq!(parse_bomb_expired("Bob: A's Loot Bomb has expired!"), None);
    }

    #[test]
    fn parses_war_lines() {
        let queued = |in_secs| {
            Some(TerritoryEvent::WarQueued {
                territory: "Detlas Close Suburbs".to_owned(),
                in_secs,
            })
        };
        for (time, secs) in [
            ("02:30", 150),
            ("1 minute.", 60),
            ("2 minutes.", 120),
            ("1 minute and 30 seconds.", 90),
            ("30 seconds.", 30),
        ] {
            let line = format!("[WAR] The war for Detlas Close Suburbs will start in {time}");
            assert_eq!(parse_territory_event(&line), queued(secs), "{time}");
        }
        assert_eq!(
            parse_territory_event(
                "§c\u{E006}\u{E002} The war for Detlas Close Suburbs will start in 30 seconds."
            ),
            queued(30)
        );
        assert_eq!(
            parse_territory_event("§c\u{E001} [Paladins United] captured the territory Ragni."),
            Some(TerritoryEvent::Captured {
                territory: "Ragni".to_owned(),
                guild: "Paladins United".to_owned(),
            })
        );
        for line in [
            "Bob: The war for Ragni will start in 1 minute.",
            "Bob: we has taken control of Ragni",
            "The war for Ragni will start in soon",
            "The war for Ragni will start in 1:99",
        ] {
            assert_eq!(parse_territory_event(line), None, "{line}");
        }
    }

    #[test]
    fn counts_down_and_clears_attacks() {
        let mut tracker = TerritoryAlertTracker::new();
        tracker.observe("Your territory Almuj is being attacked...", 100);
        tracker.observe("[WAR] The war for Ragni will start in 01:30", 100);
        // Doesn't replace the timer.
        tracker.observe("Your territory Ragni is being attacked!", 110);

        assert_eq!(
            tracker.format_alerts(120),
            ["Ragni: war in 1m 10s", "Almuj: under attack"]
        );
        assert_eq!(
            tracker.hud_summary(120).as_deref(),
            Some("Ragni: war in 1m 10s (+1)")
        );
        assert_eq!(tracker.format_alerts(190), ["Almuj: under attack"]);
        tracker.observe("Some Guild has taken control of Almuj!", 200);
        assert_eq!(tracker.hud_summary(200), None);

        tracker.observe("Your territory Almuj is being attacked", 300);
        tracker.prune(300 + UNTIMED_ATTACK_SECS);
        assert_eq!(tracker, TerritoryAlertTracker::new());
    }

    fn at(line: &str) -> Option<(i32, Option<i32>, i32)> {
        extract_chat_coords(line).map(|c| (c.x, c.y, c.z))
    }

    #[test]
    fn extracts_chat_coordinates() {
        assert_eq!(at("Bob: [-500, 70, -1500]"), Some((-500, Some(70), -1500)));
        assert_eq!(at("Bob: meet at 120, -340"), Some((120, None, -340)));
        assert_eq!(
            at("Bob: -500 is wrong, go -510, 70, -1500."),
            Some((-510, Some(70), -1500))
        );
        assert_eq!(at("coords:-500,70,-1500"), Some((-500, Some(70), -1500)));
        assert_eq!(at("Bob: 800, -5000"), Some((800, None, -5000)));
    }

    #[test]
    fn rejects_numbers_that_are_not_positions() {
        for line in [
            "Bob: 5000, 70, -1500",
            "Bob: [100, 70, 2000]",
            "Bob: 100, -7000",
            "Bob: 100, 900, -200",
            "Bob: I have 5, 6",
            "You earned 1,000 XP",
            "You earned 1,000,000",
            "Bob: 100, 200%",
            "Bob: 100.5, 200",
            "Bob: 1, 2, 3, 400",
            "Bob: 12:30, 200m",
            "Bob: 99999999999, 100",
            "Bob: hello",
        ] {
            assert_eq!(at(line), None, "{line}");
        }
    }

    #[test]
    fn remembers_the_last_position() {
        let mut tracker = ChatCoordsTracker::new();
        assert_eq!(
            tracker.observe("Bob: 120, -340", 65.0),
            Some([120.0, 65.0, -340.0])
        );
        assert_eq!(tracker.observe("Bob: hi", 65.0), None);
        assert_eq!(
            tracker.last_chat_coords,
            Some(([120.0, 65.0, -340.0], "Bob: 120, -340".to_owned()))
        );
    }

    #[test]
    fn detects_mentions() {
        let aliases = ["Seb".to_owned(), " ".to_owned()];
        let found = |line| detect_mention(line, "Steve_1", &aliases);
        assert_eq!(found("Bob: hi STEVE_1!"), Some("Steve_1"));
        assert_eq!(found("<Bob> seb, come"), Some("Seb"));
        assert_eq!(found("[GLD] Bob: (seb)"), Some("Seb"));
        assert_eq!(found("[Bob ➤ Steve_1] hi: seb"), Some("Seb"));
        assert_eq!(found("Bob: sebastian and Steve_12"), None);
        assert_eq!(found("Seb has thrown a Loot Bomb on NA1"), None);
    }

    #[test]
    fn own_messages_are_not_mentions() {
        for line in [
            "Steve_1: I am Steve_1",
            "<Steve_1> Steve_1",
            "[★★] steve_1: seb",
            "[Steve_1 ➤ Bob]: seb",
            "Steve_1 -> Bob: seb",
        ] {
            assert_eq!(detect_mention(line, "Steve_1", &[]), None, "{line}");
        }
    }
}
