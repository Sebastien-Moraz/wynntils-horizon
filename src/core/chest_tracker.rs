//! Loot chests opened and the Mythic dry streak, saved as TOML.
//!
//! As in Wynntils, a chest is counted when it opens, before its content is read: call
//! [`ChestStats::record_chest`] first, then [`ChestStats::record_mythic`] if it held one. The
//! chest with the Mythic is therefore the last one of the streak it ends.

use std::fmt::Write as _;

/// The kind of chest opened: a loot chest by its stars, or a reward chest (raid, lootrun…).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestTier {
    Tier1,
    Tier2,
    Tier3,
    Tier4,
    RewardChest,
}

impl ChestTier {
    pub const ALL: [Self; 5] = [
        Self::Tier1,
        Self::Tier2,
        Self::Tier3,
        Self::Tier4,
        Self::RewardChest,
    ];

    /// The key its count is saved under.
    fn key(self) -> &'static str {
        match self {
            Self::Tier1 => "tier1",
            Self::Tier2 => "tier2",
            Self::Tier3 => "tier3",
            Self::Tier4 => "tier4",
            Self::RewardChest => "reward",
        }
    }
}

/// One Mythic found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MythicFind {
    pub name: String,
    /// Chests opened in total when it was found.
    pub chest_count: u32,
    /// Chests opened since the Mythic before it, the one that held it included.
    pub dry_streak: u32,
    /// Unix time in seconds.
    pub timestamp_s: u64,
}

/// Everything tracked about the chests opened. Counts stop at `u32::MAX`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChestStats {
    /// Indexed by `ChestTier as usize`.
    counts: [u32; ChestTier::ALL.len()],
    dry_streak: u32,
    /// Oldest first.
    mythics: Vec<MythicFind>,
}

impl ChestStats {
    pub fn record_chest(&mut self, tier: ChestTier) {
        let count = &mut self.counts[tier as usize];
        *count = count.saturating_add(1);
        self.dry_streak = self.dry_streak.saturating_add(1);
    }

    /// Adds a find to the history and ends the current dry streak.
    pub fn record_mythic(&mut self, name: &str, timestamp_s: u64) {
        self.mythics.push(MythicFind {
            name: name.to_owned(),
            chest_count: self.total_chests(),
            dry_streak: self.dry_streak,
            timestamp_s,
        });
        self.dry_streak = 0;
    }

    pub fn count(&self, tier: ChestTier) -> u32 {
        self.counts[tier as usize]
    }

    pub fn total_chests(&self) -> u32 {
        self.counts.iter().fold(0, |sum, &n| sum.saturating_add(n))
    }

    /// Chests opened since the last Mythic.
    pub fn dry_streak(&self) -> u32 {
        self.dry_streak
    }

    pub fn mythics(&self) -> &[MythicFind] {
        &self.mythics
    }

    /// The shortest dry streak a Mythic ended. The current one isn't over, so it doesn't count.
    pub fn best_dry_streak(&self) -> Option<u32> {
        self.ended_streaks().min()
    }

    /// The longest dry streak a Mythic ended.
    pub fn worst_dry_streak(&self) -> Option<u32> {
        self.ended_streaks().max()
    }

    /// A second Mythic from the same chest has no streak of its own.
    fn ended_streaks(&self) -> impl Iterator<Item = u32> + '_ {
        self.mythics
            .iter()
            .map(|find| find.dry_streak)
            .filter(|&streak| streak > 0)
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::from("[chests]\n");
        // Writing to a `String` can't fail.
        for tier in ChestTier::ALL {
            let _ = writeln!(out, "{} = {}", tier.key(), self.count(tier));
        }
        let _ = writeln!(out, "dry_streak = {}", self.dry_streak);
        for find in &self.mythics {
            let _ = write!(
                out,
                "\n\
                 [[mythics]]\n\
                 name = {}\n\
                 chest_count = {}\n\
                 dry_streak = {}\n\
                 timestamp = {}\n",
                quote(&find.name),
                find.chest_count,
                find.dry_streak,
                find.timestamp_s,
            );
        }
        out
    }

    /// Reads what [`Self::to_toml`] writes, and never fails: unknown or malformed lines are
    /// skipped, and a find without a valid name and chest count is dropped.
    pub fn from_toml(input: &str) -> Self {
        let mut stats = Self::default();
        let mut drafts: Vec<FindDraft> = Vec::new();
        let mut section = Section::Other;

        for line in input.trim_start_matches('\u{FEFF}').lines().map(str::trim) {
            if line.starts_with('[') {
                section = match line.split('#').next().unwrap_or_default().trim_end() {
                    "[chests]" => Section::Chests,
                    "[[mythics]]" => {
                        drafts.push(FindDraft::default());
                        Section::Mythic
                    }
                    _ => Section::Other,
                };
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            match section {
                Section::Chests => stats.set_count(key, value),
                Section::Mythic => {
                    if let Some(draft) = drafts.last_mut() {
                        draft.set(key, value);
                    }
                }
                Section::Other => {}
            }
        }

        stats.mythics = drafts.into_iter().filter_map(FindDraft::finish).collect();
        stats
    }

    fn set_count(&mut self, key: &str, value: &str) {
        let Some(value) = parse_int(value) else {
            return;
        };
        if key == "dry_streak" {
            self.dry_streak = value;
        } else if let Some(tier) = ChestTier::ALL.into_iter().find(|tier| tier.key() == key) {
            self.counts[tier as usize] = value;
        }
    }
}

/// The table that the following lines belong to.
#[derive(Clone, Copy)]
enum Section {
    Chests,
    Mythic,
    Other,
}

/// The values read so far of one `[[mythics]]` table.
#[derive(Default)]
struct FindDraft {
    name: Option<String>,
    chest_count: Option<u32>,
    dry_streak: Option<u32>,
    timestamp_s: Option<u64>,
}

impl FindDraft {
    fn set(&mut self, key: &str, value: &str) {
        match key {
            "name" => self.name = unquote(value),
            "chest_count" => self.chest_count = parse_int(value),
            "dry_streak" => self.dry_streak = parse_int(value),
            "timestamp" => self.timestamp_s = parse_int(value),
            _ => {}
        }
    }

    fn finish(self) -> Option<MythicFind> {
        Some(MythicFind {
            name: self.name?,
            chest_count: self.chest_count?,
            dry_streak: self.dry_streak.unwrap_or(0),
            timestamp_s: self.timestamp_s.unwrap_or(0),
        })
    }
}

/// An unsigned integer, possibly followed by a comment.
fn parse_int<T: std::str::FromStr>(value: &str) -> Option<T> {
    value.split('#').next()?.trim().parse().ok()
}

/// A TOML basic string.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Reads a string written by [`quote`], possibly followed by a comment.
fn unquote(value: &str) -> Option<String> {
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => out.push(match chars.next()? {
                c @ ('"' | '\\') => c,
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                }
                _ => return None,
            }),
            c => out.push(c),
        }
    }
    let rest = chars.as_str().trim_start();
    (rest.is_empty() || rest.starts_with('#')).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(stats: &mut ChestStats, tier: ChestTier, times: u32) {
        for _ in 0..times {
            stats.record_chest(tier);
        }
    }

    #[test]
    fn chests_count_per_tier_and_extend_the_dry_streak() {
        let mut stats = ChestStats::default();
        for (times, tier) in (1..).zip(ChestTier::ALL) {
            open(&mut stats, tier, times);
        }
        assert_eq!(
            ChestTier::ALL.map(|tier| stats.count(tier)),
            [1, 2, 3, 4, 5]
        );
        assert_eq!(stats.total_chests(), 15);
        assert_eq!(stats.dry_streak(), 15);
        assert_eq!(stats.best_dry_streak(), None);
        assert_eq!(stats.worst_dry_streak(), None);
    }

    #[test]
    fn mythics_end_streaks_and_keep_their_history() {
        let mut stats = ChestStats::default();
        open(&mut stats, ChestTier::Tier3, 5);
        stats.record_mythic("Warp", 100);
        assert_eq!(stats.dry_streak(), 0);
        open(&mut stats, ChestTier::Tier4, 2);
        stats.record_mythic("Idol", 200);
        open(&mut stats, ChestTier::RewardChest, 9);

        assert_eq!(
            stats.mythics()[1],
            MythicFind {
                name: "Idol".into(),
                chest_count: 7,
                dry_streak: 2,
                timestamp_s: 200,
            }
        );
        assert_eq!(stats.dry_streak(), 9);
        assert_eq!(stats.best_dry_streak(), Some(2));
        assert_eq!(stats.worst_dry_streak(), Some(5));
    }

    #[test]
    fn a_second_mythic_from_one_chest_is_not_a_streak() {
        let mut stats = ChestStats::default();
        open(&mut stats, ChestTier::Tier4, 3);
        stats.record_mythic("Warp", 1);
        stats.record_mythic("Idol", 1);
        assert_eq!(stats.mythics().len(), 2);
        assert_eq!(stats.best_dry_streak(), Some(3));
    }

    #[test]
    fn counts_saturate() {
        let mut stats = ChestStats::from_toml("[chests]\ntier1 = 4294967295\ntier2 = 1\n");
        stats.record_chest(ChestTier::Tier1);
        assert_eq!(stats.count(ChestTier::Tier1), u32::MAX);
        assert_eq!(stats.total_chests(), u32::MAX);
    }

    #[test]
    fn stats_survive_a_round_trip() {
        let mut stats = ChestStats::default();
        for tier in ChestTier::ALL {
            open(&mut stats, tier, 2);
        }
        stats.record_mythic("A \"quoted\" \\ # = [name]\n\u{7f} ✫", u64::MAX);
        stats.record_chest(ChestTier::Tier2);
        assert_eq!(ChestStats::from_toml(&stats.to_toml()), stats);

        let empty = ChestStats::default();
        assert_eq!(ChestStats::from_toml(&empty.to_toml()), empty);
    }

    #[test]
    fn malformed_input_is_skipped() {
        let stats = ChestStats::from_toml(
            "\u{FEFF}[chests] # counts\r\n\
             tier1 = 3 # three\r\n\
             tier2 = -1\n\
             nonsense\n\
             [other]\n\
             tier3 = 9\n\
             [[mythics]]\n\
             name = \"Unfinished\n\
             chest_count = 1\n\
             [[mythics]]\n\
             name = \"No count\"\n\
             [[mythics]]\n\
             name = \"Warp\" # kept\n\
             chest_count = 3\n",
        );
        assert_eq!(stats.count(ChestTier::Tier1), 3);
        assert_eq!(stats.total_chests(), 3);
        assert_eq!(stats.mythics().len(), 1);
        assert_eq!(stats.mythics()[0].name, "Warp");
        assert_eq!(stats.best_dry_streak(), None);
    }
}
