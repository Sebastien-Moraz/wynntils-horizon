//! Cleaning of server text: legacy `§` codes, and the codepoints Wynncraft's resource pack draws
//! as icons and spacing.

/// Whether Wynncraft's fonts use `c` as an icon or a spacer: the private-use areas, and the
/// unassigned planes 4 to 13, where its spacing glyphs live (around U+D0000).
pub fn is_font_glyph(c: char) -> bool {
    matches!(u32::from(c), 0xE000..=0xF8FF | 0x4_0000..=0xD_FFFF | 0xF_0000..=0x10_FFFF)
}

/// Removes formatting codes: `§` with the character after it, as vanilla skips them, and the
/// `§#rrggbbaa` colour form.
pub fn strip_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '§' {
            out.push(c);
        } else if chars.next() == Some('#') {
            for _ in 0..8 {
                if chars.next_if(char::is_ascii_hexdigit).is_none() {
                    break;
                }
            }
        }
    }
    out
}

/// Removes formatting codes and font glyphs, and collapses whitespace to single spaces. A glyph
/// between two words counts as a space, so they don't run together.
pub fn clean(text: &str) -> String {
    let spaced = strip_codes(text).replace(is_font_glyph, " ");
    let mut out = String::with_capacity(spaced.len());
    for word in spaced.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Reads values of the live capture kept in `tests/fixtures`, for the parsers' tests.
#[cfg(test)]
pub(crate) mod live_dump {
    const DUMP: &str = include_str!("../../tests/fixtures/wynncraft_dump_2026_12_29.txt");

    /// The value of `key`, with its `\u{XXXX}` escapes decoded.
    pub(crate) fn value(key: &str) -> Option<String> {
        let literal = DUMP.lines().find_map(|line| {
            let (found, literal) = line.split_once(": \"")?;
            (found == key).then(|| literal.strip_suffix('"'))?
        })?;
        let mut parts = literal.split("\\u{");
        let mut out = parts.next()?.to_owned();
        for part in parts {
            let (code, rest) = part.split_once('}')?;
            out.push(char::from_u32(u32::from_str_radix(code, 16).ok()?)?);
            out.push_str(rest);
        }
        Some(out)
    }

    /// The held item's lore. Lines the capture didn't keep are empty.
    pub(crate) fn lore() -> Vec<String> {
        (0..=24)
            .map(|i| value(&format!("held_item.lore[{i}]")).unwrap_or_default())
            .collect()
    }

    pub(crate) fn sidebar() -> Vec<String> {
        (0..)
            .map_while(|i| value(&format!("sidebar[{i}]")))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_legacy_and_hex_codes() {
        assert_eq!(strip_codes("§c❤ §l12§r/34"), "❤ 12/34");
        assert_eq!(strip_codes("§#d9822bffBovine Barn"), "Bovine Barn");
        assert_eq!(strip_codes("§x§f§f§0§0§0§0red"), "red");
    }

    #[test]
    fn a_dangling_code_is_dropped() {
        assert_eq!(strip_codes("end§"), "end");
        assert_eq!(strip_codes("§#"), "");
        assert_eq!(strip_codes("§"), "");
    }

    #[test]
    fn clean_drops_glyphs_and_collapses_spaces() {
        assert_eq!(
            clean("§f\u{E006}\u{CFFFF} Combat Level\u{D008C}§796"),
            "Combat Level 96"
        );
        assert_eq!(clean("  \u{F0000}\u{10FFFD} "), "");
    }

    #[test]
    fn ordinary_unicode_survives() {
        assert_eq!(clean("❤ ✺ é 日本 😀"), "❤ ✺ é 日本 😀");
    }
}
