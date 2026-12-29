//! Class and combat trackers: Shaman mask and totems, shields, Mage distortion, Archer beasts,
//! powder special charge, ability cooldowns and dungeon tokens.
//!
//! Wynntils reads most of these from entity labels, boss bars, subtitles and the tab list footer,
//! so there is one entry point per source. Shields have no known text: Wynntils counts their
//! entities. [`ClassTrackers::set_shield`] takes such a count, and the line patterns here are a
//! guess to be checked in game.
//!
//! Every `now_ms` is from one monotonic origin.

use crate::core::actionbar::{self, Element};
use crate::core::styled_text::StyledText;
use crate::core::text_strip::{clean, strip_codes};

const MAX_TOTEMS: usize = 4;

/// A label not sent again within this time is of a beast that is gone.
const BEAST_STALE_MS: u64 = 1_500;

/// The powder special stays on the action bar while held, so it is dropped this long after.
const POWDER_STALE_MS: u64 = 3_000;

/// The subtitle's arrow, shown when a mask is put on.
const MASK_ARROW: char = '➤';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShamanMask {
    Awakened,
    Coward,
    Fanatic,
    Heretic,
    Lunatic,
}

impl ShamanMask {
    const ALL: [Self; 5] = [
        Self::Awakened,
        Self::Coward,
        Self::Fanatic,
        Self::Heretic,
        Self::Lunatic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Awakened => "Awakened",
            Self::Coward => "Coward",
            Self::Fanatic => "Fanatic",
            Self::Heretic => "Heretic",
            Self::Lunatic => "Lunatic",
        }
    }

    /// The glyph and colour Wynntils tells the mask by in the subtitle.
    fn glyph(self) -> Option<(char, u32)> {
        match self {
            Self::Lunatic => Some(('\u{E024}', 0xF4_557D)),
            Self::Heretic => Some(('\u{E022}', 0x99_E9FF)),
            Self::Fanatic => Some(('\u{E023}', 0xFF_C251)),
            Self::Awakened | Self::Coward => None,
        }
    }

    /// A whole line `Mask of the Coward` or `Coward Mask`, so chatter about masks is not one.
    fn from_line(line: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mask| {
            line.strip_prefix("Mask of the ") == Some(mask.name())
                || line.strip_suffix(" Mask") == Some(mask.name())
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TotemTimer {
    /// 1 to 4.
    pub slot: u8,
    pub remaining_secs: u32,
    pub position: Option<[f64; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Totem {
    entity_id: i32,
    ends_at_ms: u64,
    position: Option<[f64; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldState {
    ArrowShield(u8),
    MantleShield(u8),
    GuardianAngels(u8),
}

impl ShieldState {
    pub fn name(self) -> &'static str {
        match self {
            Self::ArrowShield(_) => "Arrow Shield",
            Self::MantleShield(_) => "Mantle Shield",
            Self::GuardianAngels(_) => "Guardian Angels",
        }
    }

    pub fn charges(self) -> u8 {
        match self {
            Self::ArrowShield(n) | Self::MantleShield(n) | Self::GuardianAngels(n) => n,
        }
    }

    /// `Arrow Shield: 3` or `Mantle Shield: ⯃ ⯃`, as the whole line.
    fn parse(line: &str) -> Option<Self> {
        let (name, value) = line.split_once(':')?;
        let make: fn(u8) -> Self = match name {
            "Arrow Shield" => Self::ArrowShield,
            "Mantle Shield" => Self::MantleShield,
            "Guardian Angels" => Self::GuardianAngels,
            _ => return None,
        };
        let value = value.trim();
        let count = value.parse().ok().or_else(|| {
            let symbols = value.chars().filter(|c| !c.is_whitespace());
            let all = symbols.clone().all(|c| matches!(c, '⬈' | '⯃' | '🏹'));
            u8::try_from(symbols.count()).ok().filter(|_| all)
        })?;
        Some(make(count))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowderSpecialState {
    /// Empty when the bar is shown with no charge.
    pub element: String,
    pub charge_pct: u8,
    pub ready: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityCooldown {
    pub name: String,
    pub ends_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beast {
    Hound,
    Crow,
    Snake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BeastSeen {
    entity_id: i32,
    kind: Beast,
    ends_at_ms: u64,
    seen_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenProgress {
    pub collected: u32,
    pub required: u32,
    pub label: String,
}

impl TokenProgress {
    pub fn is_complete(&self) -> bool {
        self.required > 0 && self.collected >= self.required
    }

    /// `Tokens: 3/5` or `Air Catalyst III: 5/5`, as the whole line. A player's message has their
    /// name and a colon first, so it is never one.
    fn parse(line: &str) -> Option<Self> {
        let (label, count) = line.rsplit_once(':')?;
        let named = ["Token", "Shard", "Catalyst"]
            .iter()
            .any(|word| label.contains(word));
        if !named || label.contains(':') {
            return None;
        }
        let (collected, required) = count.trim().split_once('/')?;
        Some(Self {
            collected: collected.parse().ok()?,
            required: required.parse().ok().filter(|&n| n > 0)?,
            label: label.to_owned(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassTrackers {
    mask: Option<ShamanMask>,
    totems: [Option<Totem>; MAX_TOTEMS],
    /// The slot to reuse when all are taken.
    next_slot: usize,
    shields: Vec<ShieldState>,
    powder: Option<PowderSpecialState>,
    powder_seen_ms: u64,
    cooldowns: Vec<AbilityCooldown>,
    distortion: Option<u32>,
    beasts: Vec<BeastSeen>,
    tokens: Vec<TokenProgress>,
}

impl ClassTrackers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets everything, on a world or class change.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    #[cfg(test)]
    fn mask(&self) -> Option<ShamanMask> {
        self.mask
    }

    pub fn totems(&self, now_ms: u64) -> Vec<TotemTimer> {
        (1u8..)
            .zip(&self.totems)
            .filter_map(|(slot, totem)| {
                let totem = totem.filter(|t| t.ends_at_ms > now_ms)?;
                Some(TotemTimer {
                    slot,
                    remaining_secs: secs_left(totem.ends_at_ms, now_ms),
                    position: totem.position,
                })
            })
            .collect()
    }

    #[cfg(test)]
    fn shields(&self) -> &[ShieldState] {
        &self.shields
    }

    #[cfg(test)]
    fn powder(&self) -> Option<&PowderSpecialState> {
        self.powder.as_ref()
    }

    #[cfg(test)]
    fn cooldowns(&self) -> &[AbilityCooldown] {
        &self.cooldowns
    }

    #[cfg(test)]
    fn distortion(&self) -> Option<u32> {
        self.distortion
    }

    #[cfg(test)]
    fn tokens(&self) -> &[TokenProgress] {
        &self.tokens
    }

    /// Reads a chat line, and returns an alert when it completes a token count.
    pub fn observe_chat(&mut self, plain: &str, now_ms: u64) -> Option<String> {
        self.prune(now_ms);
        let line = clean(plain);
        if let Some(name) = line
            .strip_prefix("[⬤] ")
            .and_then(|rest| rest.strip_suffix(" has been refreshed!"))
        {
            self.cooldowns.retain(|c| c.name != name);
        } else if let Some(mask) = ShamanMask::from_line(&line) {
            self.mask = Some(mask);
        } else if let Some(shield) = ShieldState::parse(&line) {
            self.set_shield(shield);
        } else if let Some(token) = TokenProgress::parse(&line) {
            return self.set_token(token);
        }
        None
    }

    /// Reads the action bar, with its glyphs: the powder special, and shield or mask text.
    pub fn observe_actionbar(&mut self, plain: &str, now_ms: u64) {
        self.prune(now_ms);
        let read = actionbar::parse_styled(&StyledText::from_plain(plain));
        if let Some(charge) = read.powder {
            self.powder = Some(PowderSpecialState {
                element: charge.element.map_or("", element_name).to_owned(),
                charge_pct: charge.percent,
                ready: charge.percent >= 100,
            });
            self.powder_seen_ms = now_ms;
        }
        // Text sits between wide gaps, next to the health and mana.
        for segment in strip_codes(plain).split("  ") {
            let segment = clean(segment);
            if let Some(shield) = ShieldState::parse(&segment) {
                self.set_shield(shield);
            } else if let Some(mask) = ShamanMask::from_line(&segment) {
                self.mask = Some(mask);
            }
        }
    }

    /// Reads the subtitle a mask change shows, with its `§` colour codes: the glyph in the mask's
    /// own colour is the one worn. A subtitle without the arrow is ignored.
    pub fn observe_subtitle(&mut self, styled: &StyledText) {
        if !styled.plain().contains(MASK_ARROW) {
            return;
        }
        let by_glyph = ShamanMask::ALL.into_iter().find(|mask| {
            mask.glyph().is_some_and(|(glyph, color)| {
                styled
                    .parts()
                    .iter()
                    .any(|p| p.style.color == Some(color) && p.text.contains(glyph))
            })
        });
        let text = styled.clean();
        self.mask = by_glyph.or_else(|| {
            ShamanMask::ALL
                .into_iter()
                .find(|mask| text.contains(mask.name()))
        });
    }

    /// Reads a boss bar's name: `Distortion: 50`.
    pub fn observe_bossbar(&mut self, name: &str) {
        if let Some(value) = clean(name).strip_prefix("Distortion: ") {
            self.distortion = value.parse().ok();
        }
    }

    pub fn clear_distortion(&mut self) {
        self.distortion = None;
    }

    /// Reads an entity's label, and keeps the totem or beast it shows if it is `player`'s.
    #[allow(dead_code)] // Entity labels aren't read yet, only tests call it.
    pub fn observe_label(
        &mut self,
        entity_id: i32,
        label: &str,
        player: &str,
        position: Option<[f64; 3]>,
        now_ms: u64,
    ) {
        self.prune(now_ms);
        let text = strip_codes(label);
        let Some((title, timers)) = text.split_once('\n') else {
            return;
        };
        let Some(kind) = title
            .strip_prefix(player)
            .and_then(|rest| rest.strip_prefix("'s ").or(rest.strip_prefix("' ")))
        else {
            return;
        };
        // The time left is the last number with an `s`.
        let Some(secs) = clean(timers)
            .split_whitespace()
            .next_back()
            .and_then(|word| word.strip_suffix('s')?.parse::<u64>().ok())
        else {
            return;
        };
        let ends_at_ms = now_ms.saturating_add(secs.saturating_mul(1_000));
        let kind = match kind {
            "Totem" => {
                self.set_totem(Totem {
                    entity_id,
                    ends_at_ms,
                    position,
                });
                return;
            }
            "Hound" => Beast::Hound,
            "Crow" => Beast::Crow,
            "Snake" => Beast::Snake,
            _ => return,
        };
        self.beasts.retain(|b| b.entity_id != entity_id);
        self.beasts.push(BeastSeen {
            entity_id,
            kind,
            ends_at_ms,
            seen_at_ms: now_ms,
        });
    }

    /// Drops the totem or beast of a removed entity.
    #[allow(dead_code)] // Entity labels aren't read yet, only tests call it.
    pub fn remove_entity(&mut self, entity_id: i32) {
        for slot in &mut self.totems {
            if slot.is_some_and(|t| t.entity_id == entity_id) {
                *slot = None;
            }
        }
        self.beasts.retain(|b| b.entity_id != entity_id);
    }

    /// Replaces the cooldowns with the `⬤ Name (00:05)` effects of a status effects footer. An
    /// empty footer has none; another one is ignored.
    pub fn observe_status_footer(&mut self, footer: &str, now_ms: u64) {
        let text = strip_codes(footer);
        if !text.trim().is_empty() && !text.trim_start().starts_with("Status Effects") {
            return;
        }
        self.cooldowns = text
            .split('\n')
            .flat_map(|line| line.split("  "))
            .filter_map(|effect| parse_cooldown(effect, now_ms))
            .collect();
    }

    /// Sets a shield's charges; none left removes it. Arrow Shield and Guardian Angels replace
    /// each other.
    pub fn set_shield(&mut self, shield: ShieldState) {
        use ShieldState::{ArrowShield, GuardianAngels};
        self.shields.retain(|old| {
            old.name() != shield.name()
                && !matches!(
                    (old, shield),
                    (ArrowShield(_), GuardianAngels(1..)) | (GuardianAngels(_), ArrowShield(1..))
                )
        });
        if shield.charges() > 0 {
            self.shields.push(shield);
        }
    }

    /// Updates the count of `token.label`, and returns an alert when it becomes complete.
    pub fn set_token(&mut self, token: TokenProgress) -> Option<String> {
        let known = self.tokens.iter().position(|t| t.label == token.label);
        let was_complete = known.is_some_and(|i| self.tokens[i].is_complete());
        let alert = (token.is_complete() && !was_complete).then(|| {
            format!(
                "{} complete ({}/{})",
                token.label, token.collected, token.required
            )
        });
        match known {
            Some(i) => self.tokens[i] = token,
            None => self.tokens.push(token),
        }
        alert
    }

    /// Drops what has run out.
    pub fn prune(&mut self, now_ms: u64) {
        for slot in &mut self.totems {
            if slot.is_some_and(|t| t.ends_at_ms <= now_ms) {
                *slot = None;
            }
        }
        self.cooldowns.retain(|c| c.ends_at_ms > now_ms);
        self.beasts.retain(|b| {
            b.ends_at_ms > now_ms && now_ms.saturating_sub(b.seen_at_ms) < BEAST_STALE_MS
        });
        if now_ms.saturating_sub(self.powder_seen_ms) >= POWDER_STALE_MS {
            self.powder = None;
        }
    }

    /// The lines for the HUD. Only what is active is shown.
    pub fn hud_lines(&self, now_ms: u64) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(mask) = self.mask {
            lines.push(format!("{} mask", mask.name()));
        }
        for totem in self.totems(now_ms) {
            let at = totem.position.map_or(String::new(), |[x, y, z]| {
                format!(" [{x:.0}, {y:.0}, {z:.0}]")
            });
            lines.push(format!(
                "Totem {} ({}s){at}",
                totem.slot, totem.remaining_secs
            ));
        }
        for shield in &self.shields {
            lines.push(format!("{}: {}", shield.name(), shield.charges()));
        }
        if let Some(value) = self.distortion {
            lines.push(format!("Distortion: {value}"));
        }
        self.beast_lines(now_ms, &mut lines);
        if let Some(powder) = &self.powder
            && now_ms.saturating_sub(self.powder_seen_ms) < POWDER_STALE_MS
            && !powder.element.is_empty()
        {
            let ready = if powder.ready { " READY" } else { "" };
            lines.push(format!(
                "{} special: {}%{ready}",
                powder.element, powder.charge_pct
            ));
        }
        for cooldown in self.cooldowns.iter().filter(|c| c.ends_at_ms > now_ms) {
            let secs = secs_left(cooldown.ends_at_ms, now_ms);
            lines.push(format!("{} ({secs}s)", cooldown.name));
        }
        for token in &self.tokens {
            lines.push(format!(
                "{}: {}/{}",
                token.label, token.collected, token.required
            ));
        }
        lines
    }

    /// The answer to `/wynn class`.
    pub fn format_status(&self, now_ms: u64) -> Vec<String> {
        let mut lines = self.hud_lines(now_ms);
        if lines.is_empty() {
            lines.push("No class or combat tracker is active.".to_owned());
        } else {
            lines.insert(0, "Class trackers:".to_owned());
        }
        lines
    }

    /// Updates a totem by its entity, or gives it a free slot, else the oldest one in turn.
    fn set_totem(&mut self, totem: Totem) {
        let known = self
            .totems
            .iter()
            .position(|t| t.is_some_and(|t| t.entity_id == totem.entity_id));
        let slot = known
            .or_else(|| self.totems.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                let slot = self.next_slot;
                self.next_slot = (slot + 1) % MAX_TOTEMS;
                slot
            });
        self.totems[slot] = Some(totem);
    }

    fn beast_lines(&self, now_ms: u64, lines: &mut Vec<String>) {
        let alive = |kind| {
            self.beasts.iter().filter(move |b| {
                b.kind == kind
                    && b.ends_at_ms > now_ms
                    && now_ms.saturating_sub(b.seen_at_ms) < BEAST_STALE_MS
            })
        };
        if let Some(end) = alive(Beast::Hound).map(|b| b.ends_at_ms).max() {
            lines.push(format!("Hounds: {}s", secs_left(end, now_ms)));
        }
        for (name, kind) in [("Crows", Beast::Crow), ("Snakes", Beast::Snake)] {
            let count = alive(kind).count();
            if count > 0 {
                lines.push(format!("{name}: {count}"));
            }
        }
    }
}

/// Whole seconds left, rounded up.
fn secs_left(ends_at_ms: u64, now_ms: u64) -> u32 {
    u32::try_from(ends_at_ms.saturating_sub(now_ms).div_ceil(1_000)).unwrap_or(u32::MAX)
}

fn element_name(element: Element) -> &'static str {
    match element {
        Element::Air => "Air",
        Element::Earth => "Earth",
        Element::Fire => "Fire",
        Element::Thunder => "Thunder",
        Element::Water => "Water",
    }
}

/// `⬤ Vanish (00:05)`. The server shows `00:00` through the last second, so one is added.
fn parse_cooldown(effect: &str, now_ms: u64) -> Option<AbilityCooldown> {
    let (name, time) = effect
        .trim()
        .strip_prefix('⬤')?
        .strip_suffix(')')?
        .rsplit_once('(')?;
    let (minutes, seconds) = time.split_once(':')?;
    let secs =
        u64::from(minutes.parse::<u16>().ok()?) * 60 + u64::from(seconds.parse::<u16>().ok()?);
    let name = clean(name);
    (!name.is_empty()).then(|| AbilityCooldown {
        name,
        ends_at_ms: now_ms.saturating_add((secs + 1) * 1_000),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn totem(trackers: &mut ClassTrackers, id: i32, secs: u32, now_ms: u64) {
        let label = format!("§bBob's §7Totem\n§c+5❤§7/s §d\u{E01F} §7{secs}s");
        trackers.observe_label(id, &label, "Bob", Some([1.0, 2.0, 3.0]), now_ms);
    }

    fn slots(trackers: &ClassTrackers, now_ms: u64) -> Vec<(u8, u32)> {
        trackers
            .totems(now_ms)
            .iter()
            .map(|t| (t.slot, t.remaining_secs))
            .collect()
    }

    #[test]
    fn mask_from_lines() {
        let mut t = ClassTrackers::new();
        for (line, mask) in [
            ("§cMask of the Lunatic", ShamanMask::Lunatic),
            ("Mask of the Coward", ShamanMask::Coward),
            ("Awakened Mask", ShamanMask::Awakened),
            ("Fanatic Mask", ShamanMask::Fanatic),
        ] {
            t.observe_chat(line, 0);
            assert_eq!(t.mask(), Some(mask), "{line}");
        }
        t.observe_chat("Bob: get a Lunatic Mask", 0);
        assert_eq!(t.mask(), Some(ShamanMask::Fanatic));
    }

    #[test]
    fn mask_from_subtitle() {
        let mut t = ClassTrackers::new();
        let title = "§7\u{E024} §#ffc251ff\u{E023} §7➤";
        t.observe_subtitle(&StyledText::from_legacy(title));
        assert_eq!(t.mask(), Some(ShamanMask::Fanatic));
        t.observe_subtitle(&StyledText::from_legacy("Level up!"));
        assert_eq!(t.mask(), Some(ShamanMask::Fanatic));
        t.observe_subtitle(&StyledText::from_legacy("➤ None"));
        assert_eq!(t.mask(), None);
    }

    #[test]
    fn totems_take_slots_and_expire() {
        let mut t = ClassTrackers::new();
        totem(&mut t, 10, 30, 0);
        totem(&mut t, 11, 5, 0);
        totem(&mut t, 10, 29, 1_000);
        assert_eq!(slots(&t, 1_000), [(1, 29), (2, 4)]);
        t.prune(5_000);
        assert_eq!(slots(&t, 5_000), [(1, 25)]);
        t.remove_entity(10);
        assert!(t.totems(5_000).is_empty());
    }

    #[test]
    fn a_fifth_totem_replaces_the_first() {
        let mut t = ClassTrackers::new();
        for id in 1..=5 {
            totem(&mut t, id, 10 * id.unsigned_abs(), 0);
        }
        assert_eq!(slots(&t, 0), [(1, 50), (2, 20), (3, 30), (4, 40)]);
    }

    #[test]
    fn another_players_totem_is_ignored() {
        let mut t = ClassTrackers::new();
        t.observe_label(1, "Bobby's Totem\n10s", "Bob", None, 0);
        assert!(t.totems(0).is_empty());
    }

    #[test]
    fn beasts_are_counted_until_their_labels_stop() {
        let mut t = ClassTrackers::new();
        t.observe_label(1, "Bob's Hound\n17s", "Bob", None, 0);
        t.observe_label(2, "Bob's Crow\n9s", "Bob", None, 0);
        t.observe_label(3, "Bob's Crow\n9s", "Bob", None, 0);
        t.observe_label(4, "Bob's Snake\n9s", "Bob", None, 0);
        assert_eq!(t.hud_lines(0), ["Hounds: 17s", "Crows: 2", "Snakes: 1"]);
        assert!(t.hud_lines(BEAST_STALE_MS).is_empty());
    }

    #[test]
    fn shields() {
        let mut t = ClassTrackers::new();
        t.observe_chat("Arrow Shield: ⬈ ⬈ ⬈", 0);
        t.observe_actionbar("§c❤ 10/10    §9Mantle Shield: 2", 0);
        assert_eq!(
            t.shields(),
            [ShieldState::ArrowShield(3), ShieldState::MantleShield(2)]
        );
        t.observe_chat("Guardian Angels: 2", 0);
        assert_eq!(
            t.shields(),
            [ShieldState::MantleShield(2), ShieldState::GuardianAngels(2)]
        );
        t.observe_chat("Mantle Shield: 0", 0);
        t.observe_chat("Bob: Guardian Angels: 9", 0);
        assert_eq!(t.shields(), [ShieldState::GuardianAngels(2)]);
    }

    #[test]
    fn distortion_from_the_boss_bar() {
        let mut t = ClassTrackers::new();
        t.observe_bossbar("§#d599ffff\u{E035} Distortion: §b42");
        assert_eq!(t.distortion(), Some(42));
        t.clear_distortion();
        assert_eq!(t.distortion(), None);
    }

    #[test]
    fn powder_special_charge() {
        let mut t = ClassTrackers::new();
        t.observe_actionbar("\u{CFFF0}\u{E044}\u{CFFEF}", 0);
        assert_eq!(t.hud_lines(0), ["Fire special: 50%"]);
        t.observe_actionbar("\u{CFFF0}\u{E069}\u{CFFEF}", 100);
        let powder = t.powder().unwrap();
        assert_eq!(
            (powder.element.as_str(), powder.charge_pct, powder.ready),
            ("Water", 100, true)
        );
        assert_eq!(t.hud_lines(100), ["Water special: 100% READY"]);
        t.prune(100 + POWDER_STALE_MS);
        assert_eq!(t.powder(), None);
    }

    #[test]
    fn cooldowns_expire_and_refresh() {
        let mut t = ClassTrackers::new();
        let footer = "§d§lStatus Effects\n§8⬤§7 Vanish §f(00:04)  §8⬤§7 Leap §f(01:00)  \
                      Ⓔ +40% Spell Damage (03:28)";
        t.observe_status_footer(footer, 1_000);
        assert_eq!(t.hud_lines(1_000), ["Vanish (5s)", "Leap (61s)"]);
        t.observe_status_footer("Some other footer", 1_000);
        t.prune(6_000);
        assert_eq!(t.cooldowns().len(), 1);
        t.observe_chat("[⬤] Leap has been refreshed!", 6_000);
        assert!(t.cooldowns().is_empty());
        t.observe_status_footer(footer, 7_000);
        t.observe_status_footer("", 7_000);
        assert!(t.cooldowns().is_empty());
    }

    #[test]
    fn a_completed_token_count_alerts_once() {
        let mut t = ClassTrackers::new();
        assert_eq!(t.observe_chat("Air Catalyst III: 3/5", 0), None);
        assert_eq!(
            t.observe_chat("§aAir Catalyst III: 5/5", 0).as_deref(),
            Some("Air Catalyst III complete (5/5)")
        );
        assert!(t.tokens()[0].is_complete());
        assert_eq!(t.observe_chat("Air Catalyst III: 5/5", 0), None);
        assert_eq!(t.observe_chat("Bob: Tokens: 5/5", 0), None);
        assert_eq!(t.observe_chat("Tokens: 1/0", 0), None);
        assert_eq!(t.tokens().len(), 1);
    }

    #[test]
    fn status_formatting() {
        let mut t = ClassTrackers::new();
        assert_eq!(
            t.format_status(0),
            ["No class or combat tracker is active."]
        );
        t.observe_chat("Coward Mask", 0);
        totem(&mut t, 1, 10, 0);
        t.set_shield(ShieldState::ArrowShield(2));
        t.observe_chat("Tokens: 1/5", 0);
        assert_eq!(
            t.format_status(500),
            [
                "Class trackers:",
                "Coward mask",
                "Totem 1 (10s) [1, 2, 3]",
                "Arrow Shield: 2",
                "Tokens: 1/5",
            ]
        );
        t.clear();
        assert!(t.hud_lines(500).is_empty());
    }
}
