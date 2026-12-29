//! Runs received chat lines through the chat filter, at the current time.

use std::time::{SystemTime, UNIX_EPOCH};

use mod_api::Text;

use crate::core::chat::{
    ChatChannel, ChatFilter, ChatMessage, ChatTab, FilterDecision, RecipientType, classify_styled,
    format_timestamp,
};
use crate::core::item_encoding::{EncodedItem, extract_encoded_items};
use crate::core::items::StatUnit;
use crate::core::quests::{Discovery, DiscoveryTracker};
use crate::core::text_strip::clean;
use crate::features::styled_text::from_mod_text;

/// A chat line read with its styles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyledChatResult {
    /// `raw` is the line's plain text, and `channel` agrees with `recipient`.
    pub message: ChatMessage,
    pub recipient: RecipientType,
    /// [`FilterDecision::Hide`] for a muted channel, or a line the tab doesn't show.
    pub decision: FilterDecision,
    /// A summary of each item shared in the line, in order.
    pub shared_items: Vec<String>,
    /// The discovery the line announces. It is reported again if announced again, so count it
    /// through a [`DiscoveryTracker`] that lasts the session.
    pub discovery: Option<Discovery>,
}

/// Classifies a chat line received now, and decides whether to show it.
pub fn process(raw: &str, filter: &mut ChatFilter) -> (ChatMessage, FilterDecision) {
    let msg = ChatMessage::new(raw, now_secs());
    let decision = filter.check(&msg);
    (msg, decision)
}

/// Like [`process`], but reads the channel from the line's colours, fonts and glyphs, and shows
/// only what `tab` does. Lines of other tabs are still remembered for collapsing repeats.
#[cfg_attr(not(test), expect(dead_code, reason = "not wired into the hooks yet"))]
pub fn process_styled(text: &Text, filter: &mut ChatFilter, tab: ChatTab) -> StyledChatResult {
    let styled = from_mod_text(text);
    let recipient = classify_styled(&styled);
    let mut message = ChatMessage::new(&text.plain(), now_secs());
    message.channel = match recipient {
        RecipientType::Guild => ChatChannel::Guild,
        RecipientType::Party => ChatChannel::Party,
        RecipientType::PrivateMessage => ChatChannel::Whisper,
        RecipientType::Loot => ChatChannel::Loot,
        RecipientType::Combat => ChatChannel::Combat,
        RecipientType::System => ChatChannel::System,
        RecipientType::Local | RecipientType::Shout | RecipientType::Global => ChatChannel::General,
        RecipientType::Info | RecipientType::NpcDialogue => message.channel,
    };

    let items = extract_encoded_items(&styled.plain());
    // Cleaning drops the items' characters, so lines sharing different items would read the same.
    let mut key = message.clone();
    for item in &items {
        key.cleaned.push_str(&format!("{item:?}"));
    }
    let mut decision = filter.check(&key);
    if !tab.matches(&recipient) {
        decision = FilterDecision::Hide;
    }

    // What someone says is never an announcement, whatever their nickname.
    let said = matches!(
        recipient,
        RecipientType::Local
            | RecipientType::Guild
            | RecipientType::Party
            | RecipientType::PrivateMessage
            | RecipientType::Shout
            | RecipientType::Global
            | RecipientType::NpcDialogue
    );
    let discovery = if said {
        None
    } else {
        DiscoveryTracker::new().observe_chat(&styled.plain())
    };

    StyledChatResult {
        message,
        recipient,
        decision,
        shared_items: items.iter().map(format_shared_item_summary).collect(),
        discovery,
    }
}

/// One line describing a shared item, as `Name (shiny: Stat 5) | Walk Speed +27% | 2 powders`.
pub fn format_shared_item_summary(item: &EncodedItem) -> String {
    // The names come from another player: no formatting codes or line breaks.
    let mut out = clean(&item.name);
    if let Some(shiny) = &item.shiny {
        out.push_str(&format!(" (shiny: {} {})", clean(&shiny.name), shiny.count));
    }
    for identification in &item.identifications {
        let unit = match identification.unit {
            StatUnit::Percent => "%",
            StatUnit::Per3s => "/3s",
            StatUnit::Per4s => "/4s",
            StatUnit::Per5s => "/5s",
            StatUnit::Tier => " tier",
            StatUnit::Raw => "",
        };
        let name = clean(&identification.name);
        out.push_str(&format!(" | {name} {:+}{unit}", identification.value));
    }
    let counted = |count: u64, word: &str| {
        let plural = if count == 1 { "" } else { "s" };
        format!(" | {count} {word}{plural}")
    };
    if !item.powders.is_empty() {
        out.push_str(&counted(item.powders.len() as u64, "powder"));
    }
    if let Some(rerolls) = item.rerolls {
        out.push_str(&counted(rerolls.into(), "reroll"));
    }
    out
}

/// The UTC time of day to show before a message, as `[HH:MM:SS] `.
pub fn timestamp_prefix(unix_secs: u64) -> String {
    format!("[{}] ", format_timestamp(unix_secs))
}

/// Seconds since 1970.
fn now_secs() -> u64 {
    // A clock set before 1970 only makes the times shown wrong.
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::item_encoding::{Element, Identification, Powder, ShinyStat, encode};
    use crate::core::quests::DiscoveryKind;
    use mod_api::text::TextStyle;

    fn colored(line: &str, color: &str) -> Text {
        let mut style = TextStyle::default();
        style.color = Some(color.to_owned());
        Text::literal(line).with_style(style)
    }

    fn item(name: &str) -> EncodedItem {
        EncodedItem {
            name: name.to_owned(),
            ..EncodedItem::default()
        }
    }

    #[test]
    fn lines_are_stamped_classified_and_filtered() {
        // The longest window, so a slow test run can't fall out of it.
        let mut filter = ChatFilter::new(u64::MAX);
        let (msg, decision) = process("§e[Party] Bob: hi", &mut filter);
        assert_eq!(msg.cleaned, "[Party] Bob: hi");
        assert_eq!(msg.channel, ChatChannel::Party);
        assert!(msg.timestamp_secs > 0);
        assert_eq!(decision, FilterDecision::Allow);

        let (_, decision) = process("[Party] Bob: hi", &mut filter);
        assert_eq!(decision, FilterDecision::Collapse { count: 2 });

        filter.set_muted(ChatChannel::Party, true);
        let (_, decision) = process("[Party] Bob: hi", &mut filter);
        assert_eq!(decision, FilterDecision::Hide);
    }

    #[test]
    fn the_prefix_is_the_time_in_brackets() {
        assert_eq!(timestamp_prefix(3_661), "[01:01:01] ");
    }

    #[test]
    fn styled_lines_are_classified_muted_and_tabbed() {
        let mut filter = ChatFilter::new(u64::MAX);
        let guild = colored(
            "\u{CFFFC}\u{E006}\u{CFFFF}\u{E002}\u{CFFFE} Bob: hi",
            "aqua",
        );
        let result = process_styled(&guild, &mut filter, ChatTab::Guild);
        assert_eq!(result.recipient, RecipientType::Guild);
        assert_eq!(result.message.channel, ChatChannel::Guild);
        assert_eq!(result.decision, FilterDecision::Allow);

        let result = process_styled(&guild, &mut filter, ChatTab::Party);
        assert_eq!(result.decision, FilterDecision::Hide);
        let result = process_styled(&guild, &mut filter, ChatTab::All);
        assert_eq!(result.decision, FilterDecision::Collapse { count: 3 });

        filter.set_muted(ChatChannel::Guild, true);
        let result = process_styled(&guild, &mut filter, ChatTab::All);
        assert_eq!(result.decision, FilterDecision::Hide);
    }

    #[test]
    fn shared_items_are_summarised_and_told_apart() {
        let mut filter = ChatFilter::new(u64::MAX);
        let mut share = |names: &[&str]| {
            let items: String = names.iter().map(|name| encode(&item(name))).collect();
            let line = Text::literal(format!("Bob: WTS {items}"));
            process_styled(&line, &mut filter, ChatTab::All)
        };
        let first = share(&["Cataclysm", "Guardian"]);
        assert_eq!(first.shared_items, ["Cataclysm", "Guardian"]);
        assert_eq!(first.decision, FilterDecision::Allow);
        assert_eq!(share(&["Idol"]).decision, FilterDecision::Allow);
        assert_eq!(
            share(&["Idol"]).decision,
            FilterDecision::Collapse { count: 2 }
        );
    }

    #[test]
    fn summaries_show_every_field_without_codes() {
        let full = EncodedItem {
            name: "§cCata\nclysm".into(),
            rerolls: Some(1),
            shiny: Some(ShinyStat {
                name: "Mobs Killed".into(),
                count: 5,
            }),
            powders: vec![
                Powder {
                    element: Element::Air,
                    tier: 1,
                };
                2
            ],
            identifications: vec![
                Identification {
                    name: "Walk Speed".into(),
                    unit: StatUnit::Percent,
                    value: 27,
                },
                Identification {
                    name: "Mana Steal".into(),
                    unit: StatUnit::Per3s,
                    value: -12,
                },
            ],
        };
        assert_eq!(
            format_shared_item_summary(&full),
            "Cata clysm (shiny: Mobs Killed 5) | Walk Speed +27% | Mana Steal -12/3s \
             | 2 powders | 1 reroll"
        );
    }

    #[test]
    fn discoveries_are_reported_but_not_from_players() {
        let mut filter = ChatFilter::default();
        let mut process = |line: &Text| process_styled(line, &mut filter, ChatTab::Guild);
        let result = process(&Text::literal("§eArea Discovered: §fRagni (+5 Combat XP)"));
        assert_eq!(
            result.discovery,
            Some(Discovery {
                kind: DiscoveryKind::Territory,
                name: "Ragni".into()
            })
        );
        assert_eq!(result.decision, FilterDecision::Hide);

        let local = colored("\u{E040}\u{E041}\u{E060} Area Discovered: Fake", "white");
        let result = process(&local);
        assert_eq!(result.recipient, RecipientType::Local);
        assert_eq!(result.discovery, None);
    }
}
