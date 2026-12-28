//! Container item search query parser and matcher.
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
}
