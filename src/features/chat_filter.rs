//! Runs received chat lines through the chat filter, at the current time.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::chat::{ChatFilter, ChatMessage, FilterDecision, format_timestamp};

/// Classifies a chat line received now, and decides whether to show it.
pub fn process(raw: &str, filter: &mut ChatFilter) -> (ChatMessage, FilterDecision) {
    // A clock set before 1970 only makes the times shown wrong.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let msg = ChatMessage::new(raw, now);
    let decision = filter.check(&msg);
    (msg, decision)
}

/// The UTC time of day to show before a message, as `[HH:MM:SS] `.
pub fn timestamp_prefix(unix_secs: u64) -> String {
    format!("[{}] ", format_timestamp(unix_secs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::chat::ChatChannel;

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
}
