//! Chat lines: which channel each belongs to, and a filter that collapses repeats and hides muted
//! channels.
//!
//! What a player typed can imitate any server text, so words are only searched for anywhere in a
//! line once it is known to have no sender.

use std::collections::VecDeque;

use crate::core::styled_text::{PartStyle, StyledText};
use crate::core::text_strip::{clean, is_font_glyph};

/// Default time during which a repeated message is collapsed.
pub const DEFAULT_DEDUP_WINDOW_SECS: u64 = 5;

/// Distinct messages the filter remembers at most, however long its window is.
const MAX_REMEMBERED: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatChannel {
    /// Player chat, and every line no other channel claims.
    General,
    Guild,
    Party,
    Whisper,
    Loot,
    Combat,
    System,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    pub raw: String,
    /// `raw` without formatting codes and font glyphs.
    pub cleaned: String,
    pub channel: ChatChannel,
    pub timestamp_secs: u64,
}

impl ChatMessage {
    /// Cleans and classifies a line as the server sent it.
    pub fn new(raw: &str, timestamp_secs: u64) -> Self {
        Self {
            raw: raw.to_owned(),
            cleaned: clean(raw),
            channel: classify(raw),
            timestamp_secs,
        }
    }
}

/// Leading `[...]` tags the server signs its own lines with.
const SYSTEM_TAGS: [&str; 8] = [
    "!",
    "info",
    "wynncraft",
    "server",
    "system",
    "announcement",
    "warning",
    "alert",
];
/// Leading `[...]` tags that are as short as a guild's but show a player's rank.
const RANK_TAGS: [&str; 4] = ["vip", "hero", "mod", "gm"];

const SYSTEM_STARTS: [&str; 5] = [
    "welcome to wynncraft",
    "announcement:",
    "warning:",
    "server:",
    "restarting in",
];
const COMBAT_STARTS: [&str; 10] = [
    "you have died",
    "you died",
    "you were killed",
    "you were slain",
    "you have been killed",
    "you have been slain",
    "you killed",
    "you have slain",
    "you dealt",
    "you took",
];
const LOOT_STARTS: [&str; 4] = ["you found", "you have found", "you looted", "you picked up"];

/// The channel of a chat line as the server sent it.
pub fn classify(raw: &str) -> ChatChannel {
    let line = clean(raw).to_lowercase();
    if line.starts_with('<') && line.contains('>') {
        return ChatChannel::General;
    }
    if let Some((tag, rest)) = leading_tag(&line)
        && let Some(channel) = tag_channel(raw, tag, rest)
    {
        return channel;
    }
    if let Some(channel) = gain_channel(&line) {
        return channel;
    }
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| line.starts_with(prefix));
    if starts(&SYSTEM_STARTS) {
        ChatChannel::System
    } else if starts(&COMBAT_STARTS) {
        ChatChannel::Combat
    } else if starts(&LOOT_STARTS) {
        ChatChannel::Loot
    } else if has_sender(&line) {
        ChatChannel::General
    } else {
        keyword_channel(&line)
    }
}

/// Splits `[tag] rest`.
fn leading_tag(line: &str) -> Option<(&str, &str)> {
    let (tag, rest) = line.strip_prefix('[')?.split_once(']')?;
    Some((tag.trim(), rest.trim_start()))
}

/// The channel a leading tag settles by itself. `tag` and `rest` are cleaned and lowercase.
fn tag_channel(raw: &str, tag: &str, rest: &str) -> Option<ChatChannel> {
    if tag == "party" {
        Some(ChatChannel::Party)
    } else if tag == "guild" || tag.starts_with('★') {
        Some(ChatChannel::Guild)
    } else if is_whisper(tag) {
        Some(ChatChannel::Whisper)
    } else if tag.starts_with("lv") {
        Some(ChatChannel::General)
    } else if SYSTEM_TAGS.contains(&tag) {
        Some(ChatChannel::System)
    } else if is_guild_tag(raw, tag, rest) {
        Some(ChatChannel::Guild)
    } else {
        None
    }
}

/// `sender -> receiver`, with any of the arrows used for it.
fn is_whisper(tag: &str) -> bool {
    ["->", "➤", "→"].iter().any(|arrow| {
        tag.split_once(arrow)
            .is_some_and(|(from, to)| !from.trim().is_empty() && !to.trim().is_empty())
    })
}

/// Whether a leading tag is a guild's: three or four letters, that are capitals, in the guild
/// colour, or followed by a sender.
fn is_guild_tag(raw: &str, tag: &str, rest: &str) -> bool {
    if !(3..=4).contains(&tag.len())
        || !tag.bytes().all(|b| b.is_ascii_alphabetic())
        || RANK_TAGS.contains(&tag)
    {
        return false;
    }
    let (before, after) = raw.split_once('[').unwrap_or_default();
    let shown = clean(after.split(']').next().unwrap_or_default());
    before.contains("§b") || shown.bytes().all(|b| b.is_ascii_uppercase()) || has_sender(rest)
}

/// `+123 Combat XP`, `[+1 Emerald]`, `[+100 ❤]`, `-50 ❤`: an amount gained or lost.
fn gain_channel(line: &str) -> Option<ChatChannel> {
    let amount = line.strip_prefix('[').unwrap_or(line);
    let gained = amount.starts_with('+');
    if !amount
        .strip_prefix(['+', '-'])?
        .starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    if ["❤", "damage", "dmg"].iter().any(|w| amount.contains(w)) {
        Some(ChatChannel::Combat)
    } else {
        gained.then_some(ChatChannel::Loot)
    }
}

/// Whether the line reads `Player: text`, after any `[...]` tags.
fn has_sender(line: &str) -> bool {
    let mut rest = line;
    while let Some((_, after)) = leading_tag(rest) {
        rest = after;
    }
    rest.split_once(':').is_some_and(|(name, _)| {
        (3..=16).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

/// The channel of a line without a sender, from words anywhere in it.
fn keyword_channel(line: &str) -> ChatChannel {
    let has = |words: &[&str]| words.iter().any(|word| line.contains(word));
    let has_mythic = || {
        line.split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "mythic")
    };
    if has(&["spell cast", " was slain by ", " was killed by "]) {
        ChatChannel::Combat
    } else if has(&["loot chest", "combat xp"]) || has_mythic() {
        ChatChannel::Loot
    } else if line.contains("restart") && has(&["world", "server"]) {
        ChatChannel::System
    } else {
        ChatChannel::General
    }
}

/// Who a chat line is addressed to, or what produced it. Finer than [`ChatChannel`], and read from
/// the styled line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecipientType {
    /// Automated answers, announcements, and every line nothing else claims.
    Info,
    Local,
    Guild,
    Party,
    PrivateMessage,
    Shout,
    Global,
    NpcDialogue,
    Loot,
    Combat,
    System,
}

const AQUA: u32 = 0x55_FFFF;
const YELLOW: u32 = 0xFF_FF55;
const GRAY: u32 = 0xAA_AAAA;
const WHITE: u32 = 0xFF_FFFF;
const PRIVATE_COLOR: u32 = 0xDD_CC99;
const SHOUT_COLOR: u32 = 0xBD_45FF;
const SERVER_COLOR: u32 = 0xA0_AEC0;

/// Ends the prefix on the first line of a message.
const PREFIX_END: char = '\u{E002}';
/// The whole prefix of a wrapped line, the same in every channel.
const PREFIX_CONTINUATION: char = '\u{E001}';

/// The type of a chat line with its styles.
///
/// Wynncraft marks its channels with a colour and glyphs at the start of the line, which a player's
/// text comes after and so cannot imitate. A line without such a prefix is read by its words, as
/// [`classify`] does.
pub fn classify_styled(text: &StyledText) -> RecipientType {
    let text = without_codes(text);
    if text
        .parts()
        .iter()
        .any(|part| is_dialogue_font(&part.style))
    {
        return RecipientType::NpcDialogue;
    }
    if let Some(recipient) = prefix_recipient(&text) {
        return recipient;
    }

    let mut line = text.plain();
    // `classify` takes an aqua tag for a guild's.
    let shown_color = text
        .parts()
        .iter()
        .find(|part| !clean(&part.text).is_empty())
        .and_then(|part| part.style.color);
    if shown_color == Some(AQUA) {
        line.insert_str(0, "§b");
    }
    match classify(&line) {
        ChatChannel::Guild => RecipientType::Guild,
        ChatChannel::Party => RecipientType::Party,
        ChatChannel::Whisper => RecipientType::PrivateMessage,
        ChatChannel::Loot => RecipientType::Loot,
        ChatChannel::Combat => RecipientType::Combat,
        ChatChannel::System => RecipientType::System,
        ChatChannel::General if is_numbered_dialogue(&clean(&line)) => RecipientType::NpcDialogue,
        ChatChannel::General => RecipientType::Info,
    }
}

/// `text` with any `§` codes left in its runs read into styles.
fn without_codes(text: &StyledText) -> StyledText {
    let mut out = StyledText::default();
    for part in text.parts() {
        out.push_legacy(&part.text, &part.style);
    }
    out
}

/// `font` without the default namespace.
fn font_path(style: &PartStyle) -> &str {
    let font = style.font.as_deref().unwrap_or("default");
    font.strip_prefix("minecraft:").unwrap_or(font)
}

fn is_dialogue_font(style: &PartStyle) -> bool {
    let font = font_path(style);
    font.starts_with("hud/dialogue/") && !font.ends_with("effect/fade")
}

/// The icons before the first readable character, each with its style, spacers left out. Icons of
/// the tooltip and HUD fonts reuse the same codepoints and mean something else.
fn prefix_glyphs(text: &StyledText) -> impl Iterator<Item = (char, &PartStyle)> {
    text.parts()
        .iter()
        .flat_map(|part| part.text.chars().map(move |c| (c, &part.style)))
        .take_while(|&(c, _)| is_font_glyph(c) || c.is_whitespace())
        .filter(|&(c, style)| {
            let font = font_path(style);
            matches!(c, '\u{E000}'..='\u{F8FF}')
                && !font.starts_with("tooltip/")
                && !font.starts_with("hud/")
        })
}

/// The type a line's glyph prefix and its colour settle together.
fn prefix_recipient(text: &StyledText) -> Option<RecipientType> {
    // The longest prefix is two rank glyphs and three level ones.
    let (glyphs, styles): (Vec<char>, Vec<&PartStyle>) = prefix_glyphs(text).take(6).unzip();
    let color = styles.first()?.color;
    // A channel's colour may be left to the caller's default, but not be another one.
    let in_color =
        |wanted: u32, recipient| color.is_none_or(|rgb| rgb == wanted).then_some(recipient);
    match glyphs.as_slice() {
        ['\u{E006}', PREFIX_END, ..] => in_color(AQUA, RecipientType::Guild),
        ['\u{E005}', PREFIX_END, ..] => in_color(YELLOW, RecipientType::Party),
        ['\u{E007}', PREFIX_END, ..] => in_color(PRIVATE_COLOR, RecipientType::PrivateMessage),
        ['\u{E015}', PREFIX_END, ..] => in_color(SHOUT_COLOR, RecipientType::Shout),
        ['\u{E01B}', PREFIX_END, ..] => in_color(SERVER_COLOR, RecipientType::System),
        // Only the colour tells wrapped lines apart.
        [PREFIX_CONTINUATION, ..] => match color? {
            AQUA => Some(RecipientType::Guild),
            YELLOW => Some(RecipientType::Party),
            PRIVATE_COLOR => Some(RecipientType::PrivateMessage),
            SHOUT_COLOR => Some(RecipientType::Shout),
            SERVER_COLOR => Some(RecipientType::System),
            _ => None,
        },
        badges if is_rank_badges(badges) => match color? {
            GRAY => Some(RecipientType::Global),
            WHITE => Some(RecipientType::Local),
            _ => None,
        },
        _ => None,
    }
}

/// Two rank glyphs, then one to three level ones.
fn is_rank_badges(glyphs: &[char]) -> bool {
    let Some((rank, level)) = glyphs.split_at_checked(2) else {
        return false;
    };
    rank.iter().all(|c| ('\u{E040}'..='\u{E059}').contains(c))
        && (1..=3).contains(&level.len())
        && level.iter().all(|c| ('\u{E060}'..='\u{E069}').contains(c))
}

/// `[1/3] Name: text`, how quest dialogue reads in chat.
fn is_numbered_dialogue(line: &str) -> bool {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    leading_tag(line).is_some_and(|(tag, rest)| {
        tag.split_once('/')
            .is_some_and(|(page, pages)| number(page) && number(pages))
            && rest.contains(':')
    })
}

/// A chat tab, showing some of the [`RecipientType`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatTab {
    #[default]
    All,
    Guild,
    Party,
    Whispers,
    LootCombat,
    System,
}

impl ChatTab {
    /// Whether the tab shows lines of this type.
    pub fn matches(self, recipient: &RecipientType) -> bool {
        use RecipientType as R;
        match self {
            Self::All => true,
            Self::Guild => *recipient == R::Guild,
            Self::Party => *recipient == R::Party,
            Self::Whispers => *recipient == R::PrivateMessage,
            Self::LootCombat => matches!(recipient, R::Loot | R::Combat),
            Self::System => *recipient == R::System,
        }
    }
}

/// What to do with a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterDecision {
    Allow,
    /// A repeat of a recent message, now seen `count` times (2 for the first repeat).
    Collapse {
        count: u32,
    },
    Hide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    cleaned: String,
    channel: ChatChannel,
    last_secs: u64,
    count: u32,
}

/// Collapses repeated messages and hides muted channels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatFilter {
    /// How long after its last copy a message still counts as repeated. 0 turns this off.
    pub dedup_window_secs: u64,
    muted: Vec<ChatChannel>,
    /// Oldest first.
    recent: VecDeque<Seen>,
}

impl Default for ChatFilter {
    fn default() -> Self {
        Self::new(DEFAULT_DEDUP_WINDOW_SECS)
    }
}

impl ChatFilter {
    /// A filter with no muted channel.
    pub fn new(dedup_window_secs: u64) -> Self {
        Self {
            dedup_window_secs,
            muted: Vec::new(),
            recent: VecDeque::new(),
        }
    }

    pub fn set_muted(&mut self, channel: ChatChannel, muted: bool) {
        self.muted.retain(|&other| other != channel);
        if muted {
            self.muted.push(channel);
        }
    }

    pub fn muted(&self) -> &[ChatChannel] {
        &self.muted
    }

    /// Forgets the recent messages, but not the muted channels.
    pub fn clear(&mut self) {
        self.recent.clear();
    }

    /// Decides on `msg` and remembers it. Messages are the same when they read the same in one
    /// channel, whatever their colours. Blank ones only space others out, so they always pass.
    pub fn check(&mut self, msg: &ChatMessage) -> FilterDecision {
        if self.muted.contains(&msg.channel) {
            return FilterDecision::Hide;
        }
        if self.dedup_window_secs == 0 || msg.cleaned.is_empty() {
            return FilterDecision::Allow;
        }
        // The distance either way, so a clock set back doesn't keep old messages alive.
        let (now, window) = (msg.timestamp_secs, self.dedup_window_secs);
        self.recent
            .retain(|seen| now.abs_diff(seen.last_secs) <= window);

        let repeated = self
            .recent
            .iter()
            .position(|seen| seen.channel == msg.channel && seen.cleaned == msg.cleaned)
            .and_then(|i| self.recent.remove(i));
        if let Some(mut seen) = repeated {
            seen.last_secs = now;
            seen.count = seen.count.saturating_add(1);
            let count = seen.count;
            self.recent.push_back(seen);
            return FilterDecision::Collapse { count };
        }
        if self.recent.len() >= MAX_REMEMBERED {
            self.recent.pop_front();
        }
        self.recent.push_back(Seen {
            cleaned: msg.cleaned.clone(),
            channel: msg.channel,
            last_secs: now,
            count: 1,
        });
        FilterDecision::Allow
    }
}

/// The UTC time of day, as `HH:MM:SS`.
pub fn format_timestamp(unix_secs: u64) -> String {
    let secs = unix_secs % 86_400;
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::text_strip::live_dump;

    fn assert_channel(channel: ChatChannel, lines: &[&str]) {
        for line in lines {
            assert_eq!(classify(line), channel, "{line}");
        }
    }

    #[test]
    fn guild_lines() {
        assert_channel(
            ChatChannel::Guild,
            &[
                "[Guild] Bob: hi",
                "§3[§b★★★§3Bob] §bhi",
                "§b[ABC] §7war in 5",
                "§b[AbC] war in 5",
                "[ABCD] Bob: hi",
                "[Abc] Bob: hi",
                "[ABC] war in 5",
                "\u{E006}§b[Guild] hi",
            ],
        );
    }

    #[test]
    fn party_lines() {
        assert_channel(
            ChatChannel::Party,
            &["[Party] Bob: hi", "§e[Party] §fBob: hi", "§e[§6Party§e] hi"],
        );
    }

    #[test]
    fn whisper_lines() {
        assert_channel(
            ChatChannel::Whisper,
            &[
                "[Bob -> You] hi",
                "[You -> Bob] hi",
                "§7[§fBob §7➤ §fYou§7] hi",
                "[Bob → You] hi",
            ],
        );
        assert_channel(ChatChannel::General, &["[->] hi", "go -> there"]);
    }

    #[test]
    fn loot_lines() {
        assert_channel(
            ChatChannel::Loot,
            &[
                "§7+123 Combat XP",
                "[+1 Emerald]",
                "You found 3 Emeralds",
                "You opened a Loot Chest",
                "§5Mythic item discovered!",
                "Bob has found a §5Mythic§r Wand",
            ],
        );
    }

    #[test]
    fn combat_lines() {
        assert_channel(
            ChatChannel::Combat,
            &[
                "§c[+100 ❤]",
                "[-50 ❤]",
                "+250 damage",
                "§7Bash Spell Cast! §3[-4 ✺]",
                "You have died...",
                "Bob was slain by Zombie",
                "You dealt 500 damage",
            ],
        );
    }

    #[test]
    fn system_lines() {
        assert_channel(
            ChatChannel::System,
            &[
                "[Info] Vote for us",
                "§6[Wynncraft] New update",
                "§a§lWelcome to Wynncraft!",
                "§4[!] §cBob found a Mythic",
                "§cThis world will restart in 5 minutes",
                "The server is restarting",
                "Warning: lag expected",
            ],
        );
    }

    #[test]
    fn general_lines() {
        assert_channel(
            ChatChannel::General,
            &[
                "§7[Lv. 105] Bob: hi",
                "<Bob> hi",
                "[VIP] Bob: hi",
                "[HERO+] Bob: hi",
                "Bob_1: hi",
                "something else",
                "",
                "[",
                "[]",
                "+",
                "[1/5",
                "§",
            ],
        );
    }

    #[test]
    fn player_text_does_not_change_the_channel() {
        for text in [
            "[Guild] x",
            "You have died",
            "Mythic from a Loot Chest",
            "Spell Cast",
            "the server will restart",
            "[+100 ❤]",
        ] {
            let sent = |prefix: &str| classify(&format!("{prefix}{text}"));
            assert_eq!(sent("[Lv. 105] Bob: "), ChatChannel::General, "{text}");
            assert_eq!(sent("<Bob> "), ChatChannel::General, "{text}");
            assert_eq!(sent("Bob: "), ChatChannel::General, "{text}");
            assert_eq!(sent("[Party] Bob: "), ChatChannel::Party, "{text}");
            assert_eq!(sent("[★Bob] "), ChatChannel::Guild, "{text}");
            assert_eq!(sent("[Bob -> You] "), ChatChannel::Whisper, "{text}");
        }
    }

    #[test]
    fn a_new_message_is_cleaned_and_classified() {
        let msg = ChatMessage::new("§e[Party]  Bob: hi", 7);
        assert_eq!(msg.raw, "§e[Party]  Bob: hi");
        assert_eq!(msg.cleaned, "[Party] Bob: hi");
        assert_eq!(msg.channel, ChatChannel::Party);
        assert_eq!(msg.timestamp_secs, 7);
    }

    fn check(filter: &mut ChatFilter, raw: &str, secs: u64) -> FilterDecision {
        filter.check(&ChatMessage::new(raw, secs))
    }

    #[test]
    fn repeats_collapse_and_count() {
        let mut filter = ChatFilter::default();
        assert_eq!(filter.dedup_window_secs, 5);
        assert_eq!(check(&mut filter, "§aspam", 100), FilterDecision::Allow);
        assert_eq!(check(&mut filter, "other", 101), FilterDecision::Allow);
        assert_eq!(
            check(&mut filter, "§cspam", 102),
            FilterDecision::Collapse { count: 2 }
        );
        // The window runs from the last copy.
        assert_eq!(
            check(&mut filter, "spam", 107),
            FilterDecision::Collapse { count: 3 }
        );
        assert_eq!(check(&mut filter, "spam", 113), FilterDecision::Allow);
        assert_eq!(
            check(&mut filter, "spam", 113),
            FilterDecision::Collapse { count: 2 }
        );
    }

    #[test]
    fn a_zero_window_never_collapses() {
        let mut filter = ChatFilter::new(0);
        assert_eq!(check(&mut filter, "spam", 1), FilterDecision::Allow);
        assert_eq!(check(&mut filter, "spam", 1), FilterDecision::Allow);
    }

    #[test]
    fn blank_lines_always_pass() {
        let mut filter = ChatFilter::default();
        assert_eq!(check(&mut filter, "§r ", 1), FilterDecision::Allow);
        assert_eq!(check(&mut filter, "", 1), FilterDecision::Allow);
    }

    #[test]
    fn a_clock_set_back_forgets() {
        let mut filter = ChatFilter::default();
        assert_eq!(check(&mut filter, "spam", 1000), FilterDecision::Allow);
        assert_eq!(check(&mut filter, "spam", 10), FilterDecision::Allow);
    }

    #[test]
    fn muted_channels_are_hidden() {
        let mut filter = ChatFilter::default();
        filter.set_muted(ChatChannel::Loot, true);
        filter.set_muted(ChatChannel::Loot, true);
        assert_eq!(filter.muted(), [ChatChannel::Loot]);
        assert_eq!(check(&mut filter, "[+1 Emerald]", 1), FilterDecision::Hide);
        assert_eq!(check(&mut filter, "hello", 1), FilterDecision::Allow);
        filter.set_muted(ChatChannel::Loot, false);
        assert_eq!(check(&mut filter, "[+1 Emerald]", 1), FilterDecision::Allow);
    }

    #[test]
    fn memory_is_bounded_and_clearable() {
        let mut filter = ChatFilter::new(u64::MAX);
        for i in 0..=MAX_REMEMBERED {
            assert_eq!(
                check(&mut filter, &format!("line {i}"), 1),
                FilterDecision::Allow
            );
        }
        assert_eq!(filter.recent.len(), MAX_REMEMBERED);
        assert_eq!(
            check(&mut filter, "line 1", 1),
            FilterDecision::Collapse { count: 2 }
        );
        filter.clear();
        assert_eq!(check(&mut filter, "line 1", 1), FilterDecision::Allow);
    }

    #[test]
    fn timestamps_are_the_time_of_day() {
        assert_eq!(format_timestamp(0), "00:00:00");
        assert_eq!(format_timestamp(3_661), "01:01:01");
        assert_eq!(format_timestamp(86_399), "23:59:59");
        assert_eq!(format_timestamp(86_400), "00:00:00");
        assert_eq!(format_timestamp(1_700_000_000), "22:13:20");
    }

    #[test]
    fn live_glyph_prefixes_are_stripped() {
        let first = "\u{CFFFC}\u{E008}\u{CFFFF}\u{E002}\u{CFFFE} ";
        let continued = "\u{CFFFC}\u{E001}\u{D0006} ";
        for (prefix, text) in [
            (
                first,
                "The Rogue Wyrmling World Event starts in 1m 20s! (280 blocks away) Click to track",
            ),
            (first, "The Rogue Wyrmling World Event starts in 1m 20s!"),
            (continued, "(280 blocks away) Click to track"),
        ] {
            let message = ChatMessage::new(&format!("{prefix}{text}"), 0);
            assert_eq!(message.cleaned, text);
            assert_eq!(message.channel, ChatChannel::General);
        }
    }

    const SPACE_BACK: &str = "\u{CFFFC}";

    fn styled(color: u32, font: Option<&str>, text: &str) -> StyledText {
        let mut out = StyledText::default();
        out.push(
            text,
            &PartStyle {
                color: Some(color),
                font: font.map(str::to_owned),
                ..PartStyle::default()
            },
        );
        out
    }

    fn first_line(icon: char) -> String {
        format!("{SPACE_BACK}{icon}\u{CFFFF}\u{E002}\u{CFFFE} ")
    }

    fn wrapped_line() -> String {
        format!("{SPACE_BACK}\u{E001}\u{D0006} ")
    }

    #[test]
    fn channel_prefixes_need_their_colour() {
        use RecipientType as R;
        for (icon, color, recipient) in [
            ('\u{E006}', AQUA, R::Guild),
            ('\u{E005}', YELLOW, R::Party),
            ('\u{E007}', PRIVATE_COLOR, R::PrivateMessage),
            ('\u{E015}', SHOUT_COLOR, R::Shout),
            ('\u{E01B}', SERVER_COLOR, R::System),
        ] {
            for prefix in [first_line(icon), wrapped_line()] {
                let line = format!("{prefix}Bob: hi");
                for font in [None, Some("minecraft:chat/prefix")] {
                    let text = styled(color, font, &line);
                    assert_eq!(classify_styled(&text), recipient, "{line:?}");
                }
            }
            let wrong = styled(0x12_3456, None, &format!("{}Bob: hi", first_line(icon)));
            assert_eq!(classify_styled(&wrong), R::Info);
        }
    }

    #[test]
    fn rank_badges_are_global_or_local_by_colour() {
        for badges in [
            "\u{E040}\u{E059}\u{E060}",
            "\u{E041}\u{CFFFF}\u{E042}\u{CFFFF}\u{E061}\u{E062}\u{E069}",
        ] {
            let line = format!("{badges} Bob: [Guild] You have died");
            let typed = |color| classify_styled(&styled(color, Some("chat/prefix"), &line));
            assert_eq!(typed(GRAY), RecipientType::Global);
            assert_eq!(typed(WHITE), RecipientType::Local);
            assert_eq!(typed(AQUA), RecipientType::Info);
        }
    }

    #[test]
    fn other_fonts_reuse_the_glyphs() {
        let line = format!("{}hi", first_line('\u{E006}'));
        for font in [
            "minecraft:tooltip/divider",
            "hud/gameplay/default/top_right",
        ] {
            let text = styled(AQUA, Some(font), &line);
            assert_eq!(classify_styled(&text), RecipientType::Info, "{font}");
        }
    }

    #[test]
    fn a_prefix_after_words_is_not_one() {
        let line = format!("Bob: {}hi", first_line('\u{E006}'));
        assert_eq!(
            classify_styled(&styled(AQUA, None, &line)),
            RecipientType::Info
        );
    }

    #[test]
    fn legacy_codes_are_read_from_plain_text() {
        let line = format!("§b{}§3Bob: §bhi", first_line('\u{E006}'));
        for text in [
            StyledText::from_plain(&line),
            StyledText::from_legacy(&line),
        ] {
            assert_eq!(classify_styled(&text), RecipientType::Guild);
        }
    }

    #[test]
    fn lines_without_a_prefix_are_read_by_their_words() {
        use RecipientType as R;
        for (line, recipient) in [
            ("§b[AbC] war in 5", R::Guild),
            ("§e[Party] §fBob: hi", R::Party),
            ("[Bob -> You] hi", R::PrivateMessage),
            ("§7+123 Combat XP", R::Loot),
            ("You have died...", R::Combat),
            ("§6[Wynncraft] New update", R::System),
            ("§7[1/3] §3Aledar: §bWait!", R::NpcDialogue),
            ("[1/3] chests opened", R::Info),
            ("Bob: hi", R::Info),
            ("", R::Info),
        ] {
            let text = StyledText::from_legacy(line);
            assert_eq!(classify_styled(&text), recipient, "{line}");
        }
    }

    #[test]
    fn dialogue_fonts_are_npc_dialogue() {
        let typed = |font| classify_styled(&styled(WHITE, Some(font), "Wait!"));
        assert_eq!(
            typed("minecraft:hud/dialogue/text/wynncraft/body_0"),
            RecipientType::NpcDialogue
        );
        assert_eq!(
            typed("minecraft:hud/dialogue/effect/fade"),
            RecipientType::Info
        );
    }

    #[test]
    fn captured_text_that_is_not_chat_is_info() {
        for line in live_dump::sidebar().iter().chain(&live_dump::lore()) {
            let recipient = classify_styled(&StyledText::from_plain(line));
            assert_eq!(recipient, RecipientType::Info, "{line:?}");
        }
    }

    #[test]
    fn tabs_show_their_types() {
        use RecipientType as R;
        let types = [
            R::Info,
            R::Local,
            R::Guild,
            R::Party,
            R::PrivateMessage,
            R::Shout,
            R::Global,
            R::NpcDialogue,
            R::Loot,
            R::Combat,
            R::System,
        ];
        let shown =
            |tab: ChatTab| -> Vec<R> { types.into_iter().filter(|r| tab.matches(r)).collect() };
        assert_eq!(shown(ChatTab::default()), types);
        assert_eq!(shown(ChatTab::Guild), [R::Guild]);
        assert_eq!(shown(ChatTab::Party), [R::Party]);
        assert_eq!(shown(ChatTab::Whispers), [R::PrivateMessage]);
        assert_eq!(shown(ChatTab::LootCombat), [R::Loot, R::Combat]);
        assert_eq!(shown(ChatTab::System), [R::System]);
    }
}
