//! Container item search: query parser and matcher, and the text box that edits a query.
//!
//! Queries combine optional rarity filters (`@mythic`, `rarity:legendary`) with free-text terms.
//! All terms must appear case-insensitively in the item's cleaned name or lore.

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
}
