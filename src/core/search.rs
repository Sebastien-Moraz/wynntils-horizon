//! Container item search: query parser and matcher, and the text box that edits a query.
//!
//! Queries combine optional rarity filters (`@mythic`, `rarity:legendary`) with free-text terms.
//! All terms must appear case-insensitively in the item's cleaned name or lore.
//!
//! [`ItemFilterQuery`] is the richer language, on parsed items: typed `key:value` filters and
//! sorting.

use std::cmp::Ordering;
use std::ops::{Bound, RangeBounds};

use crate::core::items::{IdentifiedStat, ItemKind, Rarity, StatUnit, WynnItem};
use crate::core::text_strip::clean;

/// A parsed container search query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    raw: String,
    rarities: Vec<String>,
    terms: Vec<String>,
}

impl SearchQuery {
    /// Parses a user query string into rarity filters and search terms.
    ///
    /// Tokens starting with `@` or `rarity:` filter by rarity word (case-insensitive).
    /// All remaining whitespace-separated tokens are required substring terms.
    pub fn parse(raw: &str) -> Self {
        let mut rarities = Vec::new();
        let mut terms = Vec::new();

        for token in raw.split_whitespace() {
            let lower = token.to_lowercase();
            if let Some(rarity) = lower.strip_prefix('@') {
                if !rarity.is_empty() {
                    rarities.push(rarity.to_owned());
                }
            } else if let Some(rarity) = lower.strip_prefix("rarity:") {
                if !rarity.is_empty() {
                    rarities.push(rarity.to_owned());
                }
            } else {
                terms.push(lower);
            }
        }

        Self {
            raw: raw.to_owned(),
            rarities,
            terms,
        }
    }

    /// Whether the query has no active rarity filters or search terms.
    pub fn is_empty(&self) -> bool {
        self.rarities.is_empty() && self.terms.is_empty()
    }

    /// The original unparsed query string.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Whether an item with the given raw display `name` and `lore` lines matches this query.
    pub fn matches<S: AsRef<str>>(&self, name: &str, lore: &[S]) -> bool {
        if self.is_empty() {
            return true;
        }

        let name_clean = clean(name).to_lowercase();
        let lore_clean: Vec<String> = lore
            .iter()
            .map(|line| clean(line.as_ref()).to_lowercase())
            .collect();

        if !self.rarities.is_empty()
            && !self.rarities.iter().any(|rarity| {
                has_word(&name_clean, rarity)
                    || lore_clean.iter().any(|line| has_word(line, rarity))
            })
        {
            return false;
        }

        self.terms.iter().all(|term| {
            name_clean.contains(term.as_str())
                || lore_clean.iter().any(|line| line.contains(term.as_str()))
        })
    }
}

/// Whether `word` appears as a whole alphanumeric token in `text`.
fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|part| part == word)
}

/// A typed item query: the search and sort language of Wynntils, with negation added.
///
/// Whitespace separates tokens, so a value spells its spaces `_`. Case never matters.
///
/// - `key:value` keeps the items whose `key` has that value. Different keys must all match; the
///   values of one key, separated by `,` or `|` or given by repeating it, are alternatives.
/// - `!key:value` and `-key:value` keep the items `key:value` rejects, including those that have
///   no such key. Each one applies, even when a key is repeated.
/// - `sort:key,^key` sorts by the largest value first, or the smallest with `^`.
/// - `@mythic` is short for `rarity:mythic`.
/// - Anything else is text that the item's name must contain.
///
/// | Keys | Values |
/// |---|---|
/// | `name`, `rarity`, `type` or `kind` | `text` it contains, `"text"` it is, `te*t` pattern |
/// | `level` or `lvl`, `tier`, `rerolls`, `powders`, `powderSlots` | `N`, `A-B`, `<N`, `<=N`, `>N`, `>=N` |
/// | `overall` | the same, with an optional `%` and decimals |
/// | `unidentified` | `true`, `false` |
/// | `stat` | a stat the item has, `mr`, or has within bounds, `mr>=5` |
/// | any stat, like `walkSpeed`, `walk_speed`, `ws` or `*damage` | numbers |
///
/// `*` is any value, as long as there is one. Values that make no sense for their key are left out
/// of the query and reported by [`errors`](Self::errors), so that a query filters sensibly while
/// it is being typed. Stats have no fixed list: a misspelt one is a stat that no item has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemFilterQuery {
    filters: Vec<Filter>,
    /// Lowercase.
    terms: Vec<String>,
    sorts: Vec<Sort>,
    errors: Vec<String>,
}

impl ItemFilterQuery {
    pub fn parse(raw: &str) -> Self {
        let mut query = Self::default();
        for token in raw.split_whitespace() {
            query.read_token(token);
        }
        query
    }

    /// Whether every item matches. The query may still sort them.
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty() && self.terms.is_empty()
    }

    pub fn has_sort(&self) -> bool {
        !self.sorts.is_empty()
    }

    /// The tokens with something left out of the query, as typed.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Whether the query finds `item`, whose overall roll is `overall`, from 0 to 100, if known.
    pub fn matches_item(&self, item: &WynnItem, overall: Option<f32>) -> bool {
        if !self.filters.iter().all(|f| f.matches(item, overall)) {
            return false;
        }
        if self.terms.is_empty() {
            return true;
        }
        let name = item.name.to_lowercase();
        self.terms.iter().all(|term| name.contains(term.as_str()))
    }

    /// The order of two items and their overall rolls: `Less` puts `a` first. Items without a
    /// value to sort by come last, in either direction, and without a sort all are equal.
    pub fn compare_items(
        &self,
        a: &WynnItem,
        a_overall: Option<f32>,
        b: &WynnItem,
        b_overall: Option<f32>,
    ) -> Ordering {
        self.sorts
            .iter()
            .map(|sort| sort.compare((a, a_overall), (b, b_overall)))
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    }

    fn read_token(&mut self, token: &str) {
        let lower = token.to_lowercase();
        let (negated, body) = match lower.strip_prefix(['!', '-']) {
            Some(rest) => (true, rest),
            None => (false, lower.as_str()),
        };
        let filter = match body.strip_prefix('@') {
            Some(rarity) => Some(("rarity", rarity)),
            None => body.split_once(':'),
        };
        // Without a letter in the key, as in "12:30", it's only text.
        let Some((key, values)) = filter.filter(|(key, _)| key.contains(char::is_alphabetic))
        else {
            self.terms.push(lower);
            return;
        };

        let values = values.split([',', '|']).filter(|value| !value.is_empty());
        let mut valid = true;
        if key == "sort" {
            for value in values {
                match Sort::parse(value).filter(|_| !negated) {
                    Some(sort) => self.sorts.push(sort),
                    None => valid = false,
                }
            }
        } else {
            let key = Key::parse(key);
            let mut tests = Vec::new();
            for value in values {
                match key.parse_test(value) {
                    Some(test) => tests.push(test),
                    None => valid = false,
                }
            }
            self.add_filter(key, tests, negated);
        }
        if !valid {
            self.errors.push(token.to_owned());
        }
    }

    fn add_filter(&mut self, key: Key, tests: Vec<Test>, negated: bool) {
        if tests.is_empty() {
            return;
        }
        let same_key = |filter: &&mut Filter| !negated && !filter.negated && filter.key == key;
        if let Some(filter) = self.filters.iter_mut().find(same_key) {
            filter.tests.extend(tests);
        } else {
            self.filters.push(Filter {
                key,
                tests,
                negated,
            });
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Filter {
    key: Key,
    /// Never empty; one has to pass.
    tests: Vec<Test>,
    negated: bool,
}

impl Filter {
    fn matches(&self, item: &WynnItem, overall: Option<f32>) -> bool {
        let passes = self.tests.iter().any(|t| self.key.passes(t, item, overall));
        passes != self.negated
    }
}

/// What a filter looks at.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Key {
    Name,
    Rarity,
    Kind,
    Level,
    Tier,
    Unidentified,
    Overall,
    Rerolls,
    Powders,
    PowderSlots,
    /// The `stat` key itself, whose values name the stats.
    Stats,
    Stat(StatKey),
}

impl Key {
    /// Reads a lowercase key; those that are nothing else are stats.
    fn parse(key: &str) -> Self {
        let key = normalize(key);
        match key.as_str() {
            "name" => Self::Name,
            "rarity" => Self::Rarity,
            "type" | "kind" => Self::Kind,
            "level" | "lvl" => Self::Level,
            "tier" => Self::Tier,
            "unidentified" => Self::Unidentified,
            "overall" => Self::Overall,
            "rerolls" => Self::Rerolls,
            "powders" => Self::Powders,
            "powderslots" => Self::PowderSlots,
            "stat" => Self::Stats,
            _ => Self::Stat(StatKey::new(key)),
        }
    }

    fn parse_test(&self, value: &str) -> Option<Test> {
        match self {
            Self::Name | Self::Rarity | Self::Kind => parse_text(value),
            _ if value == "*" && *self != Self::Stats => Some(Test::Any),
            Self::Unidentified => value.parse().ok().map(Test::Flag),
            Self::Stats => {
                let end = value.find([':', '<', '>']).unwrap_or(value.len());
                let (name, bounds) = value.split_at(end);
                if name != "*" && !name.contains(char::is_alphabetic) {
                    return None;
                }
                let test = match bounds.strip_prefix(':').unwrap_or(bounds) {
                    "" | "*" => Test::Any,
                    bounds => parse_numbers(bounds, false)?,
                };
                Some(Test::Stat(StatKey::new(normalize(name)), Box::new(test)))
            }
            Self::Overall => parse_numbers(value, true),
            _ => parse_numbers(value, false),
        }
    }

    fn passes(&self, test: &Test, item: &WynnItem, overall: Option<f32>) -> bool {
        match (self, test) {
            (Self::Stats, Test::Stat(stat, test)) => stat.passes(test, item),
            (Self::Stat(stat), _) => stat.passes(test, item),
            (Self::Name, _) => test.passes_text(&item.name.to_lowercase()),
            (Self::Rarity, _) => test.passes_text(&item.rarity.name().to_lowercase()),
            (Self::Kind, _) => kind_words(&item.kind)
                .into_iter()
                .any(|word| test.passes_text(&word.to_lowercase())),
            (Self::Unidentified, Test::Flag(wanted)) => *wanted != item.identified,
            _ => self
                .number(item, overall)
                .is_some_and(|number| test.passes_number(number)),
        }
    }

    /// The value of a key that has numbers, or that sorts like one.
    fn number(&self, item: &WynnItem, overall: Option<f32>) -> Option<f64> {
        match self {
            Self::Rarity => Some(rarity_rank(item.rarity).into()),
            Self::Level => item.combat_level.map(f64::from),
            Self::Tier => match item.kind {
                ItemKind::Powder { tier, .. } | ItemKind::EmeraldPouch { tier } => {
                    Some(tier.into())
                }
                _ => None,
            },
            Self::Unidentified => Some(f64::from(u8::from(!item.identified))),
            Self::Overall => overall.filter(|percent| percent.is_finite()).map(f64::from),
            Self::Rerolls => item
                .rerolls
                .or_else(|| can_reroll(item).then_some(0))
                .map(f64::from),
            Self::Powders => item.powder_slots.map(|(used, _)| used.into()),
            Self::PowderSlots => item.powder_slots.map(|(_, total)| total.into()),
            Self::Stat(stat) => stat.value(item).map(f64::from),
            Self::Name | Self::Kind | Self::Stats => None,
        }
    }
}

/// A condition on a key's value.
#[derive(Clone, Debug, PartialEq)]
enum Test {
    /// There is a value.
    Any,
    Contains(String),
    Is(String),
    /// Text with a `*` for any part of it.
    Pattern(String),
    Within(Bound<f64>, Bound<f64>),
    Flag(bool),
    /// A condition on a stat, for the `stat` key.
    Stat(StatKey, Box<Test>),
}

impl Test {
    fn passes_text(&self, text: &str) -> bool {
        match self {
            Self::Contains(part) => text.contains(part.as_str()),
            Self::Is(whole) => text == whole,
            Self::Pattern(pattern) => fits_pattern(text, pattern),
            _ => false,
        }
    }

    fn passes_number(&self, number: f64) -> bool {
        match *self {
            Self::Any => true,
            Self::Within(min, max) => (min, max).contains(&number),
            _ => false,
        }
    }
}

/// A stat, as named in a query.
///
/// Tooltips name a percentage and a raw amount alike. `rawSpellDamage` is only ever the latter,
/// while `spellDamage` prefers the percentage of an item that has both.
#[derive(Clone, Debug, PartialEq, Eq)]
struct StatKey {
    /// Every [`normalize`]d name it goes by, any of which may be a pattern.
    names: Vec<String>,
    raw: bool,
}

/// Names of one stat: tooltip names, API names and usual abbreviations.
const STAT_SYNONYMS: [&[&str]; 23] = [
    &["manaregen", "mr"],
    &["manasteal", "ms"],
    &["maxmana", "mm"],
    &["health", "hp"],
    &["healthregen", "hr"],
    &["lifesteal", "ls"],
    &["walkspeed", "ws"],
    &["attackspeed", "atkspd"],
    &["jumpheight", "jh"],
    &["spelldamage", "sd"],
    &["mainattackdamage", "md", "mad"],
    &["criticaldamage", "criticaldamagebonus", "crit"],
    &["strength", "str"],
    &["dexterity", "dex"],
    &["intelligence", "int"],
    &["defence", "def"],
    &["agility", "agi"],
    &["combatexperience", "combatxpbonus", "xpbonus", "xp"],
    &["loot", "lootbonus", "lb"],
    &["lootquality", "lq"],
    &["gatheringexperience", "gatherxpbonus", "gxp"],
    &["gatheringspeed", "gatherspeed"],
    &["stealing", "steal"],
];

impl StatKey {
    /// `name` is [`normalize`]d.
    fn new(name: String) -> Self {
        // Tooltips have the British spelling.
        let name = match name.as_str() {
            "hrr" => "rawhealthregen".to_owned(),
            "rsd" => "rawspelldamage".to_owned(),
            "rmd" => "rawmainattackdamage".to_owned(),
            _ => name.replace("defense", "defence"),
        };
        let without_raw = name
            .strip_prefix("raw")
            .or_else(|| name.strip_suffix("raw"))
            .filter(|rest| !rest.is_empty());
        let base = without_raw.unwrap_or(&name);
        let names = STAT_SYNONYMS
            .iter()
            .find(|names| names.contains(&base))
            .map_or_else(
                || vec![base.to_owned()],
                |names| names.iter().map(|&name| name.to_owned()).collect(),
            );
        Self {
            names,
            raw: without_raw.is_some(),
        }
    }

    fn is_pattern(&self) -> bool {
        self.names.iter().any(|name| name.contains('*'))
    }

    fn passes(&self, test: &Test, item: &WynnItem) -> bool {
        if self.is_pattern() {
            self.stats(item)
                .any(|stat| test.passes_number(stat.value.into()))
        } else {
            self.value(item)
                .is_some_and(|value| test.passes_number(value.into()))
        }
    }

    fn value(&self, item: &WynnItem) -> Option<i32> {
        self.stats(item)
            .find(|stat| stat.unit == StatUnit::Percent)
            .or_else(|| self.stats(item).next())
            .map(|stat| stat.value)
    }

    fn stats<'a>(&'a self, item: &'a WynnItem) -> impl Iterator<Item = &'a IdentifiedStat> {
        item.stats.iter().filter(|stat| {
            !(self.raw && stat.unit == StatUnit::Percent)
                && self.names.iter().any(|name| {
                    if name.contains('*') {
                        fits_pattern(&normalize(&stat.name), name)
                    } else {
                        // Items are matched every frame, so without allocating.
                        normalized(&stat.name).eq(name.chars())
                    }
                })
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Sort {
    key: Key,
    ascending: bool,
}

impl Sort {
    fn parse(value: &str) -> Option<Self> {
        let (ascending, key) = match value.strip_prefix('^') {
            Some(key) => (true, key),
            None => (false, value),
        };
        let is_key = key.contains(char::is_alphabetic) && !key.contains(['*', ':', '<', '>']);
        let key = Some(Key::parse(key)).filter(|key| is_key && *key != Key::Stats)?;
        Some(Self { key, ascending })
    }

    fn compare(&self, a: (&WynnItem, Option<f32>), b: (&WynnItem, Option<f32>)) -> Ordering {
        let order = match self.key {
            Key::Name => a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()),
            Key::Kind => kind_words(&a.0.kind).cmp(&kind_words(&b.0.kind)),
            _ => match (self.key.number(a.0, a.1), self.key.number(b.0, b.1)) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                // Whatever the direction, those without a value go last.
                (a, b) => return b.is_some().cmp(&a.is_some()),
            },
        };
        if self.ascending {
            order
        } else {
            order.reverse()
        }
    }
}

/// The words that `type` finds a kind by.
fn kind_words(kind: &ItemKind) -> [&str; 2] {
    match kind {
        ItemKind::Weapon => ["Weapon"; 2],
        ItemKind::Armour => ["Armour", "Armor"],
        ItemKind::Accessory => ["Accessory"; 2],
        ItemKind::Ingredient => ["Ingredient"; 2],
        ItemKind::Powder { element, .. } => ["Powder", element],
        ItemKind::Tome => ["Tome"; 2],
        ItemKind::Charm => ["Charm"; 2],
        ItemKind::Crafted => ["Crafted"; 2],
        ItemKind::EmeraldPouch { .. } => ["Emerald Pouch", "EmeraldPouch"],
        ItemKind::Unidentified => ["Unidentified"; 2],
        ItemKind::Unknown => ["Unknown"; 2],
    }
}

/// Wynntils' order of rarities, for sorting.
fn rarity_rank(rarity: Rarity) -> u8 {
    match rarity {
        Rarity::Normal => 0,
        Rarity::Unique => 1,
        Rarity::Rare => 2,
        Rarity::Set => 3,
        Rarity::Legendary => 4,
        Rarity::Fabled => 5,
        Rarity::Mythic => 6,
        Rarity::Crafted => 7,
    }
}

/// Whether an item states its rerolls once it has some.
fn can_reroll(item: &WynnItem) -> bool {
    matches!(
        item.kind,
        ItemKind::Weapon
            | ItemKind::Armour
            | ItemKind::Accessory
            | ItemKind::Tome
            | ItemKind::Charm
    )
}

/// `name` in lowercase, without what separates its words.
fn normalized(name: &str) -> impl Iterator<Item = char> {
    name.chars()
        .filter(|&c| c.is_alphanumeric() || c == '*')
        .flat_map(char::to_lowercase)
}

fn normalize(name: &str) -> String {
    normalized(name).collect()
}

fn parse_text(value: &str) -> Option<Test> {
    let text = value.replace('_', " ");
    if let Some(whole) = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return (!whole.is_empty()).then(|| Test::Is(whole.to_owned()));
    }
    // The closing quote may not be typed yet.
    let text = text.trim_start_matches('"');
    if text.is_empty() || text.starts_with(['<', '>']) {
        None
    } else if text.contains('*') {
        Some(Test::Pattern(text.to_owned()))
    } else {
        Some(Test::Contains(text.to_owned()))
    }
}

/// Reads `5`, `1-5`, `<5`, `<=5`, `>5` or `>=5`. Percentages may have a `%` and decimals.
fn parse_numbers(value: &str, percent: bool) -> Option<Test> {
    use Bound::{Excluded, Included, Unbounded};

    let number = |text| parse_number(text, percent);
    let (min, max) = if let Some(max) = value.strip_prefix("<=") {
        (Unbounded, Included(number(max)?))
    } else if let Some(max) = value.strip_prefix('<') {
        (Unbounded, Excluded(number(max)?))
    } else if let Some(min) = value.strip_prefix(">=") {
        (Included(number(min)?), Unbounded)
    } else if let Some(min) = value.strip_prefix('>') {
        (Excluded(number(min)?), Unbounded)
    } else if let Some(exact) = number(value) {
        if percent && !value.contains('.') {
            // Rolls are hardly ever whole: 85% includes 85.4%.
            (Included(exact), Excluded(exact + 1.0))
        } else {
            (Included(exact), Included(exact))
        }
    } else {
        // The first dash may be a sign, as in `-10--5`.
        let (dash, _) = value.char_indices().skip(1).find(|&(_, c)| c == '-')?;
        let (a, b) = (number(&value[..dash])?, number(&value[dash + 1..])?);
        (Included(a.min(b)), Included(a.max(b)))
    };
    Some(Test::Within(min, max))
}

fn parse_number(text: &str, percent: bool) -> Option<f64> {
    if percent {
        let text = text.strip_suffix('%').unwrap_or(text);
        // Not everything a float can be, like `inf` and `1e5`.
        let is_plain = text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'));
        text.parse().ok().filter(|_| is_plain)
    } else {
        text.parse::<i32>().ok().map(f64::from)
    }
}

/// Whether `pattern`, where each `*` is any text or none, describes the whole of `text`.
fn fits_pattern(text: &str, pattern: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return text == pattern;
    };
    let (middle, end) = rest.rsplit_once('*').unwrap_or(("", rest));
    let Some(mut text) = text
        .strip_prefix(start)
        .and_then(|text| text.strip_suffix(end))
    else {
        return false;
    };
    middle.split('*').all(|part| match text.split_once(part) {
        _ if part.is_empty() => true,
        Some((_, after)) => {
            text = after;
            true
        }
        None => false,
    })
}

/// The longest text a [`SearchBox`] holds, in characters.
const MAX_CHARS: usize = 256;

/// An editable line of text and the query it spells, always in sync.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchBox {
    text: String,
    /// In characters, from 0 to the text's length.
    cursor: usize,
    focused: bool,
    /// The whole text is selected: the next edit replaces it.
    selected: bool,
    query: SearchQuery,
}

impl SearchBox {
    pub fn focus(&mut self) {
        self.focused = true;
    }

    pub fn unfocus(&mut self) {
        self.focused = false;
        self.selected = false;
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The caret's position, in characters.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether the whole text is selected.
    pub fn is_all_selected(&self) -> bool {
        self.selected
    }

    pub fn query(&self) -> &SearchQuery {
        &self.query
    }

    /// Replaces the text and puts the caret at its end.
    pub fn set_text(&mut self, text: &str) {
        self.text = text
            .chars()
            .filter(|&c| is_typable(c))
            .take(MAX_CHARS)
            .collect();
        self.cursor = self.len();
        self.edited();
    }

    /// Empties the text; the focus stays as it is.
    pub fn clear(&mut self) {
        self.set_text("");
    }

    /// Types `c` at the caret. Control characters and the section sign are ignored.
    pub fn insert_char(&mut self, c: char) {
        if !is_typable(c) {
            return;
        }
        self.delete_selection();
        if self.len() < MAX_CHARS {
            self.text.insert(self.byte_index(self.cursor), c);
            self.cursor += 1;
            self.edited();
        }
    }

    /// Deletes the character before the caret.
    pub fn backspace(&mut self) {
        if !self.delete_selection() && self.cursor > 0 {
            self.delete_back_to(self.cursor - 1);
        }
    }

    /// Deletes the character after the caret.
    pub fn delete(&mut self) {
        if !self.delete_selection() && self.cursor < self.len() {
            self.text.remove(self.byte_index(self.cursor));
            self.edited();
        }
    }

    /// Deletes the word before the caret, with the spaces between them.
    pub fn backspace_word(&mut self) {
        if self.delete_selection() {
            return;
        }
        let before = &self.text[..self.byte_index(self.cursor)];
        let kept = before
            .trim_end()
            .trim_end_matches(|c: char| !c.is_whitespace());
        self.delete_back_to(kept.chars().count());
    }

    /// Selects the whole text, for the next edit to replace.
    pub fn select_all(&mut self) {
        self.move_end();
        self.selected = !self.text.is_empty();
    }

    pub fn move_left(&mut self) {
        // From a selection, the caret goes to its near side, as in other text boxes.
        if self.selected {
            self.move_home();
        } else {
            self.cursor = self.cursor.saturating_sub(1);
        }
    }

    pub fn move_right(&mut self) {
        self.selected = false;
        self.cursor = (self.cursor + 1).min(self.len());
    }

    pub fn move_home(&mut self) {
        self.selected = false;
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.selected = false;
        self.cursor = self.len();
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte_index(&self, chars: usize) -> usize {
        self.text
            .char_indices()
            .nth(chars)
            .map_or(self.text.len(), |(index, _)| index)
    }

    /// Deletes from the character position `start` to the caret.
    fn delete_back_to(&mut self, start: usize) {
        let range = self.byte_index(start)..self.byte_index(self.cursor);
        self.text.replace_range(range, "");
        self.cursor = start;
        self.edited();
    }

    /// Whether there was a selection to delete.
    fn delete_selection(&mut self) -> bool {
        let selected = self.selected;
        if selected {
            self.clear();
        }
        selected
    }

    fn edited(&mut self) {
        self.selected = false;
        self.query = SearchQuery::parse(&self.text);
    }
}

/// The section sign would start a formatting code, which no cleaned item text contains.
fn is_typable(c: char) -> bool {
    !c.is_control() && c != '§'
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_LORE: [&str; 0] = [];

    #[test]
    fn empty_and_whitespace_queries() {
        for raw in ["", "   ", "@", "rarity:", "  @  rarity:  "] {
            let q = SearchQuery::parse(raw);
            assert!(q.is_empty(), "{raw:?}");
            assert_eq!(q.raw(), raw);
            assert!(q.matches("§5Warp", &["§5Mythic Wand"]));
        }
    }

    #[test]
    fn matches_name_and_lore_case_insensitively() {
        let q = SearchQuery::parse("warp");
        assert!(!q.is_empty());
        assert_eq!(q.raw(), "warp");
        assert!(q.matches("§5Warp", &NO_LORE));
        assert!(q.matches("§5\u{E006}WARP", &NO_LORE));
        assert!(!q.matches("§bMorph-Stardust", &["§bLegendary Helmet"]));
    }

    #[test]
    fn all_terms_must_match_across_name_and_lore() {
        let q = SearchQuery::parse("warp walk speed");
        let lore = ["§a+150% Walk Speed", "§c-40% Health Regen", "§5Mythic Wand"];
        assert!(q.matches("§5Warp", &lore));
        assert!(!q.matches("§5Warp", &["§a+150% Walk", "§5Mythic Wand"]));
        assert!(!q.matches("§5Spring", &lore));
    }

    #[test]
    fn at_prefix_rarity_filter() {
        let q = SearchQuery::parse("@mythic walk speed");
        assert!(q.matches("§5Warp", &["§a+180% Walk Speed", "§5Mythic Wand"]));
        assert!(!q.matches("§bStrati-clone", &["§a+180% Walk Speed", "§bLegendary Bow"]));
    }

    #[test]
    fn rarity_prefix_filter_is_case_insensitive() {
        let q = SearchQuery::parse("RARITY:Legendary mana");
        assert!(q.matches(
            "§bMorph-Stardust",
            &["§a+2/5s Mana Regen", "§bLegendary Helmet"]
        ));
        assert!(!q.matches("§dThird Eye", &["§a+2/5s Mana Regen", "§dRare Helmet"]));
    }

    #[test]
    fn rarity_matches_whole_word_only() {
        let q = SearchQuery::parse("@set");
        assert!(q.matches("§aMorph-Emerald", &["§aSet Ring"]));
        assert!(!q.matches("§7Skill Reset Scroll", &["§7Resets skill points"]));
    }

    #[test]
    fn multiple_rarity_filters_match_any() {
        let q = SearchQuery::parse("@mythic @fabled");
        assert!(q.matches("§5Warp", &["§5Mythic Wand"]));
        assert!(q.matches("§cStardew", &["§cFabled Boots"]));
        assert!(!q.matches("§bMorph-Stardust", &["§bLegendary Helmet"]));
    }

    #[test]
    fn substring_term_matches_unidentified_items() {
        let q = SearchQuery::parse("unid");
        assert!(q.matches("§5Unidentified Wand", &["§7Right-click to identify"]));
        assert!(!q.matches("§5Warp", &["§5Mythic Wand"]));
    }

    /// Every edit must keep the caret in the text and the query in sync.
    fn check(input: &SearchBox, text: &str, cursor: usize) {
        assert_eq!((input.text(), input.cursor()), (text, cursor));
        assert_eq!(*input.query(), SearchQuery::parse(text));
    }

    fn filled(text: &str) -> SearchBox {
        let mut input = SearchBox::default();
        input.set_text(text);
        input
    }

    #[test]
    fn focus_keeps_the_text() {
        let mut input = filled("warp");
        assert!(!input.is_focused());
        input.focus();
        assert!(input.is_focused());
        input.clear();
        assert!(input.is_focused());
        check(&input, "", 0);
        input.set_text("warp");
        input.unfocus();
        assert!(!input.is_focused());
        check(&input, "warp", 4);
    }

    #[test]
    fn edits_multibyte_text_at_the_caret() {
        let mut input = SearchBox::default();
        for c in "é✫𝄞".chars() {
            input.insert_char(c);
        }
        check(&input, "é✫𝄞", 3);
        input.move_left();
        input.insert_char('ñ');
        check(&input, "é✫ñ𝄞", 3);
        input.backspace();
        check(&input, "é✫𝄞", 2);
        input.delete();
        check(&input, "é✫", 2);
        input.move_home();
        input.delete();
        check(&input, "✫", 0);
    }

    #[test]
    fn caret_stays_in_bounds() {
        let mut input = SearchBox::default();
        for edit in [
            SearchBox::backspace,
            SearchBox::delete,
            SearchBox::backspace_word,
            SearchBox::move_left,
            SearchBox::move_right,
            SearchBox::move_home,
            SearchBox::move_end,
            SearchBox::select_all,
        ] {
            edit(&mut input);
            check(&input, "", 0);
            assert!(!input.is_all_selected());
        }
        input.set_text("ab");
        input.move_right();
        input.delete();
        check(&input, "ab", 2);
        input.move_home();
        input.move_left();
        input.backspace();
        input.backspace_word();
        check(&input, "ab", 0);
        input.move_right();
        check(&input, "ab", 1);
        input.move_end();
        check(&input, "ab", 2);
    }

    #[test]
    fn word_delete_stops_at_the_word_before() {
        let mut input = filled("@mythic épée  été ");
        input.backspace_word();
        check(&input, "@mythic épée  ", 14);
        input.backspace_word();
        check(&input, "@mythic ", 8);
        input.set_text("walk speed");
        input.move_left();
        input.move_left();
        input.backspace_word();
        check(&input, "walk ed", 5);
    }

    #[test]
    fn edits_replace_a_selection() {
        let selected = || {
            let mut input = filled("warp");
            input.select_all();
            assert!(input.is_all_selected());
            input
        };
        let mut input = selected();
        input.insert_char('x');
        check(&input, "x", 1);
        for edit in [
            SearchBox::backspace,
            SearchBox::delete,
            SearchBox::backspace_word,
        ] {
            let mut input = selected();
            edit(&mut input);
            check(&input, "", 0);
        }
        for (step, cursor) in [
            (SearchBox::move_left as fn(&mut SearchBox), 0),
            (SearchBox::move_right, 4),
            (SearchBox::unfocus, 4),
        ] {
            let mut input = selected();
            step(&mut input);
            assert!(!input.is_all_selected());
            check(&input, "warp", cursor);
        }
    }

    #[test]
    fn refuses_untypable_characters_and_overlong_text() {
        let mut input = filled("a§b\n");
        check(&input, "ab", 2);
        input.insert_char('\u{8}');
        input.insert_char('§');
        check(&input, "ab", 2);
        input.set_text(&"é".repeat(MAX_CHARS + 5));
        input.insert_char('x');
        check(&input, &"é".repeat(MAX_CHARS), MAX_CHARS);
    }

    fn stat(name: &str, value: i32, unit: StatUnit) -> IdentifiedStat {
        IdentifiedStat {
            name: name.to_owned(),
            value,
            unit,
            stars: 0,
            gauge: None,
            line_index: 0,
        }
    }

    fn parsed(name: &str, lore: &[&str]) -> WynnItem {
        crate::core::items::parse(name, lore).unwrap()
    }

    /// A mythic weapon with 3 rerolls, 1 of 2 powders, and stats of every sort.
    fn warp() -> WynnItem {
        let mut item = parsed(
            "§5Warp [3]",
            &["Combat Lv. Min: 99", "[1/2] Powder Slots", "§5Mythic Wand"],
        );
        item.stats = vec![
            stat("Health Regen", -780, StatUnit::Raw),
            stat("Health Regen", -150, StatUnit::Percent),
            stat("Walk Speed", 180, StatUnit::Percent),
            stat("Mana Regen", 5, StatUnit::Per5s),
            stat("Attack Speed", 1, StatUnit::Tier),
            stat("1st Spell Cost", -7, StatUnit::Raw),
            stat("Fire Defence", 20, StatUnit::Percent),
            stat("Combat Experience", 10, StatUnit::Percent),
            stat("Agility", 25, StatUnit::Raw),
        ];
        item
    }

    fn helmet() -> WynnItem {
        parsed(
            "§bMorph-Stardust",
            &[
                "Combat Lv. Min: 80",
                "§a+20% Walk Speed",
                "§bLegendary Helmet",
            ],
        )
    }

    fn powder() -> WynnItem {
        parsed("§2✤ Earth Powder IV", &[])
    }

    fn sealed() -> WynnItem {
        parsed("§5Unidentified Wand", &["Combat Lv. Min: 90"])
    }

    /// Checks which queries find `item`, all of them being valid.
    fn check_item(item: &WynnItem, overall: Option<f32>, found: &[&str], rejected: &[&str]) {
        for (queries, expected) in [(found, true), (rejected, false)] {
            for raw in queries {
                let query = ItemFilterQuery::parse(raw);
                assert_eq!(query.errors(), NO_LORE, "{raw}");
                assert_eq!(query.matches_item(item, overall), expected, "{raw}");
            }
        }
    }

    #[test]
    fn unfiltered_queries_find_everything() {
        for raw in [
            "",
            "  ",
            "level:",
            "!name:",
            "@",
            "-@",
            "rarity:,|",
            "sort:",
        ] {
            let query = ItemFilterQuery::parse(raw);
            assert!(query.is_empty(), "{raw}");
            assert!(!query.has_sort(), "{raw}");
            assert_eq!(query.errors(), NO_LORE, "{raw}");
            assert!(query.matches_item(&powder(), None), "{raw}");
        }
    }

    #[test]
    fn filters_text_keys() {
        check_item(
            &helmet(),
            None,
            &[
                "morph",
                "STAR morph",
                "name:Stardust",
                r#"name:"morph-stardust""#,
                r#"name:"morph"#,
                "name:morph*",
                "name:*dust",
                "name:m*ph*st*t",
                "name:*",
                "rarity:LEGENDARY",
                "rarity:leg",
                "@legendary",
                "type:armour",
                "kind:armor",
            ],
            &[
                "morph warp",
                "legendary",
                r#"name:"morph""#,
                "name:star*",
                "name:*morph",
                "name:m*star*star*",
                "rarity:mythic",
                r#"rarity:"leg""#,
                "@mythic",
                "type:weapon",
            ],
        );
        let powder = powder();
        check_item(
            &powder,
            None,
            &["type:powder", "type:earth", "name:earth_powder"],
            &["type:fire", "name:earth_powder_v"],
        );
    }

    #[test]
    fn patterns_do_not_overlap() {
        assert!(fits_pattern("aba", "a*a"));
        assert!(fits_pattern("aa", "a*a"));
        assert!(!fits_pattern("a", "a*a"));
        assert!(fits_pattern("", "**"));
        assert!(fits_pattern("éxé", "*x*"));
        assert!(!fits_pattern("ab", "*b*b*"));
    }

    #[test]
    fn filters_numbers_with_every_operator() {
        check_item(
            &helmet(),
            None,
            &[
                "level:80",
                "lvl:80",
                "LEVEL:80",
                "level:>=80",
                "level:<=80",
                "level:>79",
                "level:<81",
                "level:80-90",
                "level:70-80",
                "level:90-70",
                "level:*",
            ],
            &[
                "level:8",
                "level:>80",
                "level:<80",
                "level:>=81",
                "level:<=79",
                "level:81-90",
            ],
        );
    }

    #[test]
    fn filters_the_other_keys() {
        check_item(
            &warp(),
            None,
            &[
                "rerolls:3",
                "powders:1",
                "powderSlots:2",
                "unidentified:false",
                "unidentified:*",
            ],
            &["rerolls:<3", "powders:>1", "unidentified:true", "tier:*"],
        );
        // Not stated until there is one.
        check_item(&helmet(), None, &["rerolls:0"], &["powders:*"]);
        check_item(
            &powder(),
            None,
            &["tier:4", "tier:>=4"],
            &["tier:5", "level:*", "rerolls:0"],
        );
        check_item(
            &parsed("Emerald Pouch [Tier VII]", &[]),
            None,
            &["tier:7", "type:pouch", "type:emerald_pouch"],
            &["tier:<7"],
        );
        check_item(
            &sealed(),
            None,
            &["unidentified:true", "type:unidentified"],
            &["unidentified:false", "rerolls:*"],
        );
    }

    #[test]
    fn filters_the_overall_roll() {
        check_item(
            &warp(),
            Some(85.4),
            &[
                "overall:>=85%",
                "overall:>=85",
                "overall:>85",
                "overall:85%",
                "overall:>=85.3%",
                "overall:80-90%",
                "overall:80%-90%",
                "overall:<86%",
                "overall:*",
            ],
            &[
                "overall:>=86%",
                "overall:<=85%",
                "overall:84",
                "overall:86",
                "overall:85.5",
            ],
        );
        check_item(&warp(), Some(0.0), &["overall:<1%", "overall:0"], &[]);
        for unknown in [None, Some(f32::NAN)] {
            check_item(
                &warp(),
                unknown,
                &["!overall:>=0"],
                &["overall:*", "overall:<=100"],
            );
        }
    }

    #[test]
    fn filters_stats_by_any_of_their_names() {
        check_item(
            &warp(),
            None,
            &[
                "mr:>=5",
                "manaRegen:5",
                "mana_regen:5",
                "ws:>20",
                "walkSpeed:180",
                "1stSpellCost:-7",
                "raw1stSpellCost:-10--5",
                "1stSpellCost:<-5",
                "fireDefense:20",
                "rawAttackSpeed:1",
                "xpBonus:10",
                "rawAgility:25",
                "agi:+25",
                "*speed:180",
                "*speed:1",
            ],
            &[
                "mr:>5",
                "ms:*",
                "defence:*",
                "speed:*",
                "rawWalkSpeed:*",
                "*damage:*",
            ],
        );
    }

    #[test]
    fn tells_raw_stats_from_percentages() {
        check_item(
            &warp(),
            None,
            &[
                "hr:-150",
                "hrr:-780",
                "rawHealthRegen:-780",
                "healthRegenRaw:-780",
            ],
            &["hr:-780", "hrr:-150"],
        );
    }

    #[test]
    fn filters_with_the_stat_key() {
        check_item(
            &warp(),
            None,
            &[
                "stat:mr",
                "stat:walk_speed",
                "stat:mr>=5",
                "stat:mr:>=5",
                "stat:mr:5",
                "stat:ms,mr",
                "stat:ms|ws>20",
                "stat:*regen",
                "stat:*speed<5",
                "stat:*",
                "!stat:ms",
            ],
            &["stat:ms", "stat:mr<5", "stat:*steal", "stat:ws:<20"],
        );
        check_item(&powder(), None, &[], &["stat:*"]);
    }

    #[test]
    fn keys_add_up_and_values_are_alternatives() {
        check_item(
            &helmet(),
            None,
            &[
                "rarity:mythic,legendary",
                "rarity:mythic|legendary",
                "rarity:mythic rarity:legendary",
                "@mythic @legendary",
                "level:1-10,75-85 type:armour ws:>10 morph",
                "level:>=200 lvl:80",
                "ws:5 walkSpeed:20",
            ],
            &[
                "rarity:mythic,fabled",
                "rarity:legendary level:>80",
                "level:80 type:weapon",
                "level:80 warp",
            ],
        );
    }

    #[test]
    fn negation_rejects_every_value() {
        check_item(
            &helmet(),
            None,
            &[
                "!rarity:mythic",
                "-rarity:mythic",
                "!@mythic",
                "!rarity:mythic,fabled",
                "rarity:legendary !level:>80",
                "!name:warp*",
                // It has none.
                "!mr:>=5",
            ],
            &[
                "!rarity:legendary",
                "-@legendary",
                "!rarity:mythic,legendary",
                "!rarity:mythic !rarity:legendary",
                "rarity:legendary !rarity:legendary",
                "!level:*",
                "!ws:20",
            ],
        );
    }

    #[test]
    fn only_filters_can_be_negated() {
        check_item(&helmet(), None, &["-star"], &["!morph", "12:30", ":80"]);
    }

    #[test]
    fn invalid_values_are_reported_and_left_out() {
        for raw in [
            "level:abc",
            "level:>",
            "level:>=",
            "level:5-",
            "level:-",
            "level:é-5",
            "level:1.5",
            "level:80%",
            "level:99999999999",
            "ws:>=80%",
            "overall:inf",
            "overall:1e1",
            "overall:%",
            "Unidentified:maybe",
            "rarity:>=rare",
            r#"name:"""#,
            "mr:fast",
            "stat:5",
            "stat:mr>x",
            "sort:^",
            "sort:stat",
            "sort:*speed",
            "!sort:level",
        ] {
            let query = ItemFilterQuery::parse(raw);
            assert_eq!(query.errors(), [raw]);
            assert!(query.is_empty() && !query.has_sort(), "{raw}");
        }
        let query = ItemFilterQuery::parse("level:x,80 rarity:legendary sort:^,level");
        assert_eq!(query.errors(), ["level:x,80", "sort:^,level"]);
        assert!(query.has_sort());
        assert!(query.matches_item(&helmet(), None));
        assert!(!query.matches_item(&sealed(), None));
    }

    /// The names of the sample items in the order of a query.
    fn sorted(raw: &str) -> Vec<String> {
        let query = ItemFilterQuery::parse(raw);
        let mut items = [
            (powder(), None),
            (helmet(), Some(50.2)),
            (warp(), Some(50.9)),
            (sealed(), None),
        ];
        items.sort_by(|(a, a_overall), (b, b_overall)| {
            let order = query.compare_items(a, *a_overall, b, *b_overall);
            let opposite = query.compare_items(b, *b_overall, a, *a_overall);
            assert_eq!(order, opposite.reverse(), "{raw}");
            order
        });
        items.into_iter().map(|(item, _)| item.name).collect()
    }

    #[test]
    fn sorts_items() {
        const POWDER: &str = "Earth Powder IV";
        const HELMET: &str = "Morph-Stardust";
        for (raw, expected) in [
            // Untouched.
            ("", [POWDER, HELMET, "Warp", "Wand"]),
            ("level:>5", [POWDER, HELMET, "Warp", "Wand"]),
            ("sort:level", ["Warp", "Wand", HELMET, POWDER]),
            ("sort:^level", [HELMET, "Wand", "Warp", POWDER]),
            ("sort:overall", ["Warp", HELMET, POWDER, "Wand"]),
            ("sort:^overall", [HELMET, "Warp", POWDER, "Wand"]),
            ("sort:walkSpeed", ["Warp", HELMET, POWDER, "Wand"]),
            ("sort:^ws", [HELMET, "Warp", POWDER, "Wand"]),
            ("sort:^name", [POWDER, HELMET, "Wand", "Warp"]),
            ("sort:name", ["Warp", "Wand", HELMET, POWDER]),
            ("sort:^type", [HELMET, POWDER, "Wand", "Warp"]),
            ("sort:tier", [POWDER, HELMET, "Warp", "Wand"]),
            ("sort:unidentified", ["Wand", POWDER, HELMET, "Warp"]),
            ("sort:rarity", ["Warp", "Wand", HELMET, POWDER]),
            ("sort:rarity,^level", ["Wand", "Warp", HELMET, POWDER]),
            ("sort:rarity sort:^level", ["Wand", "Warp", HELMET, POWDER]),
        ] {
            assert_eq!(sorted(raw), expected, "{raw}");
        }
    }

    #[test]
    fn set_items_sort_between_rare_and_legendary() {
        let query = ItemFilterQuery::parse("sort:rarity");
        let of = |rarity| WynnItem { rarity, ..warp() };
        let compare = |a, b| query.compare_items(&of(a), None, &of(b), None);
        assert_eq!(compare(Rarity::Mythic, Rarity::Set), Ordering::Less);
        assert_eq!(compare(Rarity::Legendary, Rarity::Set), Ordering::Less);
        assert_eq!(compare(Rarity::Set, Rarity::Rare), Ordering::Less);
        assert_eq!(compare(Rarity::Set, Rarity::Set), Ordering::Equal);
    }
}
