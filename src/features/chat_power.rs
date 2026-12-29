//! Chat power tools: redirects noisy messages to HUD notifications, filters others out,
//! transcribes typed text to Wynnic and Gavellian, and keeps command aliases.
//!
//! The patterns and character tables follow Wynntils' `ChatRedirectFeature`,
//! `MessageFilterFeature` and `WynnAlphabetModel`. The patterns here read plain text, so they are
//! anchored to the whole line, where Wynntils also checks colours.

#![deny(unsafe_code)]
// Not wired into the hooks yet.
#![allow(dead_code)]

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use crate::core::text_strip::{clean, is_font_glyph, strip_codes};
use crate::features::config_store::data_dir;

/// The kind of a repeatable message worth moving out of the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedirectKind {
    LowMana,
    PotionUsed,
    Blacksmith,
    SkillPoints,
    GuildObjective,
    LoginAnnouncement,
}

/// The kind of a whole chat line, or `None` if it stays in the chat. What a player says never
/// matches, as their name comes before it.
pub fn classify_redirect(plain: &str) -> Option<RedirectKind> {
    let line = clean(plain);
    let line = line.as_str();
    match line {
        "You don't have enough mana to cast that spell!" | "Your mana bank is empty!" => {
            Some(RedirectKind::LowMana)
        }
        "You already have that potion active..."
        | "You already are holding the maximum amount of potions allowed."
        | "You already are holding the maximum amount of potions allowed so your crafting result was moved to your Character Bank."
        | "One less powerful potion was replaced to open space for the added one." => {
            Some(RedirectKind::PotionUsed)
        }
        "[INFO] New Weekly Guild Objectives are being assigned." => {
            Some(RedirectKind::GuildObjective)
        }
        _ if is_blacksmith(line) => Some(RedirectKind::Blacksmith),
        _ if is_unused_points(line) => Some(RedirectKind::SkillPoints),
        _ if is_objective_finished(line) => Some(RedirectKind::GuildObjective),
        _ if line
            .strip_suffix(" has just logged in!")
            .is_some_and(is_player_name) =>
        {
            Some(RedirectKind::LoginAnnouncement)
        }
        _ => None,
    }
}

/// A username or a nickname.
fn is_player_name(name: &str) -> bool {
    (1..=20).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | ' '))
}

fn is_blacksmith(line: &str) -> bool {
    line.strip_prefix("Blacksmith: You have ")
        .and_then(|rest| {
            rest.strip_prefix("sold ")
                .or_else(|| rest.strip_prefix("repaired "))
        })
        .is_some_and(|rest| rest.contains(" for "))
}

fn is_unused_points(line: &str) -> bool {
    line.strip_prefix("You have ")
        .and_then(|rest| rest.split_once(" unused "))
        .is_some_and(|(count, rest)| {
            !count.is_empty()
                && count.bytes().all(|b| b.is_ascii_digit())
                && (rest.starts_with("Skill Point") || rest.starts_with("Ability Point"))
                && rest.ends_with("Right-Click while holding your compass to use them")
        })
}

fn is_objective_finished(line: &str) -> bool {
    line.strip_prefix("[INFO] ")
        .and_then(|rest| rest.strip_suffix(" has finished their weekly objective."))
        .is_some_and(is_player_name)
}

/// How long a notification stays on the HUD.
pub const NOTIFICATION_MS: u64 = 3500;
/// The most notifications kept at once.
pub const MAX_NOTIFICATIONS: usize = 5;

/// A temporary HUD line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub text: String,
    pub expires_at_ms: u64,
}

/// The HUD notifications, oldest first.
#[derive(Clone, Debug, Default)]
pub struct GameNotifications {
    queue: VecDeque<Notification>,
}

impl GameNotifications {
    /// Shows `text` for [`NOTIFICATION_MS`], dropping the oldest notification if there are too
    /// many.
    pub fn push(&mut self, text: impl Into<String>, now_ms: u64) {
        self.prune(now_ms);
        if self.queue.len() >= MAX_NOTIFICATIONS {
            self.queue.pop_front();
        }
        self.queue.push_back(Notification {
            text: text.into(),
            expires_at_ms: now_ms.saturating_add(NOTIFICATION_MS),
        });
    }

    /// Forgets the expired notifications.
    pub fn prune(&mut self, now_ms: u64) {
        self.queue.retain(|n| n.expires_at_ms > now_ms);
    }

    /// The notifications still to show, without allocating.
    pub fn active(&self, now_ms: u64) -> impl Iterator<Item = &Notification> {
        self.queue.iter().filter(move |n| n.expires_at_ms > now_ms)
    }
}

/// Which messages to drop from the chat. Nothing is dropped by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MessageFilterRules {
    pub hide_welcome: bool,
    pub hide_level_up: bool,
    pub hide_party_finder: bool,
    pub hide_system_tips: bool,
}

impl MessageFilterRules {
    pub fn should_hide(&self, plain: &str) -> bool {
        if self.hide_system_tips && is_system_tip(plain) {
            return true;
        }
        if !(self.hide_welcome || self.hide_level_up || self.hide_party_finder) {
            return false;
        }
        let line = clean(plain);
        (self.hide_welcome && is_welcome(&line))
            || (self.hide_level_up && is_level_up(&line))
            || (self.hide_party_finder && is_party_finder(&line))
    }
}

fn is_welcome(line: &str) -> bool {
    matches!(
        line,
        "Loading Resource Pack..."
            | "Thank you for using the WynnPack. Enjoy the game!"
            | "Select a character! Each character is saved individually across all servers, you can come back at any time with /class and select another character!"
            | "Welcome to Wynncraft!"
            | "play.wynncraft.com -/- wynncraft.com"
    )
}

fn is_level_up(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix("[!] Congratulations to ") {
        return rest.split_once(" for reaching ").is_some_and(|(_, what)| {
            what.strip_prefix("combat ")
                .unwrap_or(what)
                .starts_with("level ")
                && what.ends_with('!')
        });
    }
    line.split_once(" is now ").is_some_and(|(who, what)| {
        let what = what.strip_prefix("combat ").unwrap_or(what);
        // A colon would make it something a player says.
        !who.contains(':')
            && what
                .strip_prefix("level ")
                .is_some_and(|level| level.starts_with(|c: char| c.is_ascii_digit()))
    })
}

fn is_party_finder(line: &str) -> bool {
    line.strip_prefix("Party Finder: Hey ").is_some_and(|rest| {
        rest.contains(", over here! Join the ")
            && (rest.ends_with(" other player!") || rest.ends_with(" other players!"))
    })
}

/// Wynncraft marks its tips with an information icon, which [`clean`] would drop.
fn is_system_tip(plain: &str) -> bool {
    strip_codes(plain)
        // Skip the alignment spacers, but not the icons.
        .trim_start_matches(|c: char| {
            c.is_whitespace() || (is_font_glyph(c) && !('\u{E000}'..='\u{F8FF}').contains(&c))
        })
        .starts_with("\u{E01B}\u{E002}")
}

const WYNNIC_LETTERS: [char; 26] = [
    '⒜', '⒝', '⒞', '⒟', '⒠', '⒡', '⒢', '⒣', '⒤', '⒥', '⒦', '⒧', '⒨', '⒩', '⒪', '⒫', '⒬', '⒭', '⒮',
    '⒯', '⒰', '⒱', '⒲', '⒳', '⒴', '⒵',
];
const GAVELLIAN_LETTERS: [char; 26] = [
    'ⓐ', 'ⓑ', 'ⓒ', 'ⓓ', 'ⓔ', 'ⓕ', 'ⓖ', 'ⓗ', 'ⓘ', 'ⓙ', 'ⓚ', 'ⓛ', 'ⓜ', 'ⓝ', 'ⓞ', 'ⓟ', 'ⓠ', 'ⓡ', 'ⓢ',
    'ⓣ', 'ⓤ', 'ⓥ', 'ⓦ', 'ⓧ', 'ⓨ', 'ⓩ',
];
const WYNNIC_DIGITS: [char; 9] = ['⑴', '⑵', '⑶', '⑷', '⑸', '⑹', '⑺', '⑻', '⑼'];
const WYNNIC_TEN: char = '⑽';
const WYNNIC_FIFTY: char = '⑾';
const WYNNIC_HUNDRED: char = '⑿';
/// Larger numbers are written `∞`.
const MAX_WYNNIC_NUMBER: u32 = 5000;

/// Transcribes `[[text]]` to Wynnic and `<<text>>` to Gavellian, dropping the brackets. Anything
/// else, including unclosed brackets, is left as typed. The result may be longer than the chat
/// allows.
pub fn transcribe_input(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(c) = rest.chars().next() {
        if let Some((text, after)) = bracketed(rest, "[[", "]]") {
            push_wynnic(&mut out, text);
            rest = after;
        } else if let Some((text, after)) = bracketed(rest, "<<", ">>") {
            out.extend(text.chars().map(|c| letter(&GAVELLIAN_LETTERS, c)));
            rest = after;
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The text between `open` at the start of `input` and `close`, and what follows. The text can't
/// hold the closing character.
fn bracketed<'a>(input: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let body = input.strip_prefix(open)?;
    let end = body.find(close.chars().next()?)?;
    Some((&body[..end], body[end..].strip_prefix(close)?))
}

/// The letter of `alphabet` for an English one, in either case.
fn letter(alphabet: &[char; 26], c: char) -> char {
    if c.is_ascii_alphabetic() {
        alphabet[usize::from(c.to_ascii_lowercase() as u8 - b'a')]
    } else {
        c
    }
}

fn push_wynnic(out: &mut String, text: &str) {
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            let end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            push_wynnic_number(out, &rest[..end]);
            rest = &rest[end..];
            continue;
        }
        out.push(match c {
            '.' => '０',
            '!' => '１',
            '?' => '２',
            c => letter(&WYNNIC_LETTERS, c),
        });
        rest = &rest[c.len_utf8()..];
    }
}

/// Writes a run of ASCII digits with Wynnic numerals. Zero has none, and is kept as typed.
fn push_wynnic_number(out: &mut String, digits: &str) {
    let Some(mut number) = digits
        .parse::<u32>()
        .ok()
        .filter(|&n| n <= MAX_WYNNIC_NUMBER)
    else {
        out.push('∞');
        return;
    };
    if number == 0 {
        out.push_str(digits);
        return;
    }
    for (value, numeral) in [(100, WYNNIC_HUNDRED), (50, WYNNIC_FIFTY), (10, WYNNIC_TEN)] {
        while number >= value {
            out.push(numeral);
            number -= value;
        }
    }
    if number > 0 {
        out.push(WYNNIC_DIGITS[number as usize - 1]);
    }
}

const ALIAS_FILE: &str = "aliases.toml";

/// The aliases file.
pub fn alias_path() -> PathBuf {
    data_dir().join(ALIAS_FILE)
}

/// Short names for commands. Names ignore case; commands are kept without their leading `/`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AliasStore {
    aliases: BTreeMap<String, String>,
}

impl AliasStore {
    /// Adds or replaces an alias. Returns `false`, changing nothing, if the name isn't a single
    /// word or the command is empty.
    pub fn set(&mut self, alias: &str, command: &str) -> bool {
        let command = command.trim();
        let command = command.strip_prefix('/').unwrap_or(command);
        if alias.is_empty()
            || alias.contains(|c: char| c.is_whitespace() || c == '/')
            || command.is_empty()
        {
            return false;
        }
        self.aliases
            .insert(alias.to_lowercase(), command.to_owned());
        true
    }

    /// Removes an alias, and says whether there was one.
    pub fn remove(&mut self, alias: &str) -> bool {
        self.aliases.remove(&alias.to_lowercase()).is_some()
    }

    pub fn resolve(&self, alias: &str) -> Option<&str> {
        self.aliases.get(&alias.to_lowercase()).map(String::as_str)
    }

    /// One `alias → /command` line per alias, sorted by name.
    pub fn format_list(&self) -> Vec<String> {
        self.aliases
            .iter()
            .map(|(alias, command)| format!("{alias} → /{command}"))
            .collect()
    }

    /// The aliases saved in `path`, none if there is no such file. Lines that can't be read are
    /// skipped. An unreadable file is an error, so that it isn't saved over.
    pub fn load_from(path: &Path) -> io::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(toml) => Ok(Self::from_toml(&toml)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_toml())
    }

    fn from_toml(input: &str) -> Self {
        let mut store = Self::default();
        let mut in_aliases = true;
        for line in input.strip_prefix('\u{FEFF}').unwrap_or(input).lines() {
            let line = line.trim();
            if line.starts_with('[') {
                let header = line.split('#').next().unwrap_or(line);
                in_aliases = header.trim_end() == "[aliases]";
                continue;
            }
            if !in_aliases || line.starts_with('#') {
                continue;
            }
            let Some((key, rest)) = toml_token(line, '=') else {
                continue;
            };
            let Some(value) = rest
                .strip_prefix('=')
                .and_then(|value| toml_token(value.trim_start(), '#'))
                .filter(|(_, rest)| rest.is_empty() || rest.starts_with('#'))
                .and_then(|(value, _)| toml_string(value))
            else {
                continue;
            };
            let key = if key.starts_with(['"', '\'']) {
                toml_string(key)
            } else {
                Some(key.to_owned())
            };
            if let Some(key) = key {
                store.set(&key, &value);
            }
        }
        store
    }

    fn to_toml(&self) -> String {
        let mut out = String::from("[aliases]\n");
        for (alias, command) in &self.aliases {
            // Writing to a `String` can't fail.
            let _ = writeln!(out, "{} = {}", toml_quote(alias), toml_quote(command));
        }
        out
    }
}

/// Splits `line` at the first `end` outside quotes, or at its end. Both parts are trimmed.
fn toml_token(line: &str, end: char) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match quote {
            None if c == end => return Some((line[..at].trim(), line[at..].trim())),
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None => {}
            Some(_) if escaped => escaped = false,
            Some('"') if c == '\\' => escaped = true,
            Some(open) if c == open => quote = None,
            Some(_) => {}
        }
    }
    quote.is_none().then(|| (line.trim(), ""))
}

/// A `"basic"` string with escapes, or a `'literal'` one without.
fn toml_string(value: &str) -> Option<String> {
    if let Some(literal) = value.strip_prefix('\'') {
        let literal = literal.strip_suffix('\'')?;
        return (!literal.contains('\'')).then(|| literal.to_owned());
    }
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return chars.as_str().is_empty().then_some(out),
            '\\' => out.push(match chars.next()? {
                'b' => '\u{8}',
                't' => '\t',
                'n' => '\n',
                'f' => '\u{C}',
                'r' => '\r',
                c @ ('"' | '\\') => c,
                escape @ ('u' | 'U') => {
                    let mut code = 0;
                    for _ in 0..if escape == 'u' { 4 } else { 8 } {
                        code = code << 4 | chars.next()?.to_digit(16)?;
                    }
                    char::from_u32(code)?
                }
                _ => return None,
            }),
            c => out.push(c),
        }
    }
}

/// A basic string holding `text`.
fn toml_quote(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            // Every control character is below U+00A0. Writing to a `String` can't fail.
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeatable_messages_are_classified() {
        use RedirectKind::*;
        let cases = [
            (
                "§4\u{E008}\u{E002} You don't have enough mana to cast that spell!",
                LowMana,
            ),
            ("§4Your mana bank is empty!", LowMana),
            (
                "\u{E001} You already have that potion active...",
                PotionUsed,
            ),
            (
                "§7One less powerful potion was replaced to open space for the added one.",
                PotionUsed,
            ),
            // Wrapped on two lines, as the server sends long messages.
            (
                "\u{E00A}\u{E002} Blacksmith: You have sold a Stick for\n\u{E001} 5 emeralds",
                Blacksmith,
            ),
            (
                "§4You have §c§l2 unused Skill Points! §4Right-Click while holding your compass to use them",
                SkillPoints,
            ),
            (
                "You have 1 unused Skill Point and 3 unused Ability Points! Right-Click while holding your compass to use them",
                SkillPoints,
            ),
            (
                "§3[INFO]§b Some_One has finished their weekly objective.",
                GuildObjective,
            ),
            (
                "[INFO] New Weekly Guild Objectives are being assigned.",
                GuildObjective,
            ),
            (
                "§f\u{E023} §2Nick Name§f §2has just logged in!",
                LoginAnnouncement,
            ),
        ];
        for (line, kind) in cases {
            assert_eq!(classify_redirect(line), Some(kind), "{line}");
        }
    }

    #[test]
    fn what_players_say_is_not_redirected() {
        for line in [
            "",
            "Bob: You don't have enough mana to cast that spell!",
            "Bob: Steve has just logged in!",
            "Bob: Blacksmith: You have sold x for y",
            "You have no unused Skill Points",
            "Welcome to Wynncraft!",
        ] {
            assert_eq!(classify_redirect(line), None, "{line}");
        }
    }

    #[test]
    fn notifications_expire() {
        let mut notifications = GameNotifications::default();
        notifications.push("a", 1000);
        assert_eq!(
            notifications.active(1000).next(),
            Some(&Notification {
                text: "a".into(),
                expires_at_ms: 4500
            })
        );
        assert_eq!(notifications.active(4499).count(), 1);
        assert_eq!(notifications.active(4500).count(), 0);

        notifications.prune(4500);
        assert_eq!(notifications.active(0).count(), 0);
    }

    #[test]
    fn only_the_newest_notifications_are_kept() {
        let mut notifications = GameNotifications::default();
        for i in 0..7 {
            notifications.push(i.to_string(), i);
        }
        let texts: Vec<_> = notifications.active(7).map(|n| n.text.as_str()).collect();
        assert_eq!(texts, ["2", "3", "4", "5", "6"]);
    }

    #[test]
    fn each_filter_hides_only_its_messages() {
        let welcome = "      §6§lWelcome to Wynncraft!";
        let level_up = "§8[§7!§8]§7 Congratulations to §fBob for reaching combat §flevel 50§7!";
        let profession = "§6Bob is now level 20 in §fⒷ Mining";
        let party = "§5\u{E00A}\u{E002} Party Finder:§d Hey Bob, over here! Join the §bThe Nameless Anomaly§d queue and match up with §e3§d other players!";
        let tip = "§#a0aec0ff\u{CFFF4}\u{E01B}\u{E002} Use /help to learn more";
        let all = [welcome, level_up, profession, party, tip];

        let none = MessageFilterRules::default();
        assert!(all.iter().all(|line| !none.should_hide(line)));

        let only = |rules: MessageFilterRules| all.map(|line| rules.should_hide(line));
        let welcome_only = MessageFilterRules {
            hide_welcome: true,
            ..none
        };
        assert_eq!(only(welcome_only), [true, false, false, false, false]);
        let level_only = MessageFilterRules {
            hide_level_up: true,
            ..none
        };
        assert_eq!(only(level_only), [false, true, true, false, false]);
        let party_only = MessageFilterRules {
            hide_party_finder: true,
            ..none
        };
        assert_eq!(only(party_only), [false, false, false, true, false]);
        let tips_only = MessageFilterRules {
            hide_system_tips: true,
            ..none
        };
        assert_eq!(only(tips_only), [false, false, false, false, true]);
    }

    #[test]
    fn what_players_say_is_not_hidden() {
        let rules = MessageFilterRules {
            hide_welcome: true,
            hide_level_up: true,
            hide_party_finder: true,
            hide_system_tips: true,
        };
        for line in [
            "Bob: Welcome to Wynncraft!",
            "Bob: Alice is now level 5",
            "Bob: Party Finder: Hey, over here!",
            "\u{E01B} Bob: hello",
        ] {
            assert!(!rules.should_hide(line), "{line}");
        }
    }

    #[test]
    fn brackets_are_transcribed_and_the_rest_is_kept() {
        assert_eq!(
            transcribe_input("Hi [[Abz.!?]] and <<Abz.1>>, ok."),
            "Hi ⒜⒝⒵０１２ and ⓐⓑⓩ.1, ok."
        );
        assert_eq!(transcribe_input("é [[é a]] 12"), "é é ⒜ 12");
        assert_eq!(transcribe_input("[[]]<<>>"), "");
    }

    #[test]
    fn wynnic_numbers_are_transcribed() {
        assert_eq!(
            transcribe_input("[[1 9 10 49 50 100 188]]"),
            "⑴ ⑼ ⑽ ⑽⑽⑽⑽⑼ ⑾ ⑿ ⑿⑾⑽⑽⑽⑻"
        );
        assert_eq!(transcribe_input("[[5000]]"), "⑿".repeat(50));
        assert_eq!(transcribe_input("[[0 5001 99999999999]]"), "0 ∞ ∞");
    }

    #[test]
    fn unclosed_brackets_are_left_alone() {
        for input in ["[[abc", "[[a]b]]", "<<abc>", "a << b", "[a]", ":>>"] {
            assert_eq!(transcribe_input(input), input);
        }
    }

    #[test]
    fn aliases_resolve_and_list() {
        let mut store = AliasStore::default();
        assert!(store.set("P", "/party create"));
        assert!(store.set("hub", "hub"));
        assert!(!store.set("two words", "x"));
        assert!(!store.set("", "x"));
        assert!(!store.set("x", " / "));
        assert_eq!(store.resolve("p"), Some("party create"));
        assert_eq!(store.resolve("class"), None);
        assert_eq!(store.format_list(), ["hub → /hub", "p → /party create"]);
        assert!(store.remove("HUB"));
        assert!(!store.remove("hub"));
    }

    #[test]
    fn aliases_round_trip_through_toml() {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_chat_power_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join(ALIAS_FILE);
        assert_eq!(AliasStore::load_from(&path).unwrap(), AliasStore::default());

        let mut store = AliasStore::default();
        store.set("class", "class");
        store.set("a=#\"b", "msg Bob \"hi\" \\ # = \u{1}");
        store.save_to(&path).unwrap();
        assert_eq!(AliasStore::load_from(&path).unwrap(), store);

        std::fs::write(&path, b"\xFF").unwrap();
        assert!(AliasStore::load_from(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_hand_written_file_is_read() {
        let store = AliasStore::from_toml(
            "# mine\n[aliases] # short names\np = 'party list' # list\n\"g\"=\"guild\"\nbad = 3\n[other]\nx = \"y\"\n",
        );
        assert_eq!(store.format_list(), ["g → /guild", "p → /party list"]);
    }
}
