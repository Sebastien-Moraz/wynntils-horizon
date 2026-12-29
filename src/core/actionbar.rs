//! The action bar: health, mana, coordinates and the spell being cast.
//!
//! Two forms are read. The classic one is text: `❤ 1500/2000   12 NE -340   ✺ 80/100`, with a
//! spell as `L-R-?`. The current one draws digits and clicks with glyphs of the resource pack's
//! font, so they must be decoded before anything strips private-use codepoints.

use super::text_strip::{clean, strip_codes};

/// A value out of its maximum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gauge {
    pub current: u32,
    pub max: u32,
}

impl Gauge {
    /// How full it is, from 0 to 1. Overhealing counts as full, and a zero maximum as empty.
    pub fn fraction(self) -> f32 {
        if self.max == 0 {
            return 0.0;
        }
        (self.current as f32 / self.max as f32).min(1.0)
    }
}

/// Where the action bar says the player is. The classic form gives no height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coordinates {
    pub x: i32,
    pub y: Option<i32>,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
}

/// The three clicks of a spell; `None` is one not made yet, shown as `?`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellCast(pub [Option<Click>; 3]);

impl std::fmt::Display for SpellCast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, click) in self.0.iter().enumerate() {
            let letter = match click {
                Some(Click::Left) => "L",
                Some(Click::Right) => "R",
                None => "?",
            };
            write!(f, "{}{letter}", if i == 0 { "" } else { "-" })?;
        }
        Ok(())
    }
}

/// What one action bar line told; `None` for what it didn't mention.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionBar {
    pub health: Option<Gauge>,
    pub mana: Option<Gauge>,
    pub coordinates: Option<Coordinates>,
    pub spell: Option<SpellCast>,
}

/// Reads an action bar line as the server sent it, codes and glyphs included.
pub fn parse(raw: &str) -> ActionBar {
    let glyphs = strip_codes(raw);
    let text = clean(raw);
    let (glyph_health, glyph_mana) = glyph_gauges(&glyphs);
    let (text_health, text_mana) = text_gauges(&text);
    ActionBar {
        health: glyph_health.or(text_health),
        mana: glyph_mana.or(text_mana),
        coordinates: glyph_coordinates(&glyphs).or_else(|| coordinates(&text)),
        spell: glyph_spell(&glyphs).or_else(|| text_spell(&text)),
    }
}

// The resource pack's glyphs.

/// `0`-`9`, the magnitudes, the dot and the slash, from U+E010 on.
const DISPLAY_CHARS: &[u8; 16] = b"0123456789kmbt./";
const GLYPH_SPELL_ARROW: char = '\u{E106}';

fn display_char(c: char) -> Option<char> {
    let index = u32::from(c).checked_sub(0xE010)?;
    let byte = DISPLAY_CHARS.get(usize::try_from(index).ok()?)?;
    Some(char::from(*byte))
}

/// Which way a spacing glyph moves: they count from U+D0000, back below it and forward above.
fn spacing(c: char) -> Option<std::cmp::Ordering> {
    let code = u32::from(c);
    (0xC_FC00..=0xD_03FF)
        .contains(&code)
        .then(|| code.cmp(&0xD_0000))
}

/// The `current/max` values drawn in glyphs. Nothing but the spacing around them says which is
/// which: health is entered with a backward space and left with a forward one, mana the reverse.
fn glyph_gauges(text: &str) -> (Option<Gauge>, Option<Gauge>) {
    use std::cmp::Ordering::{Greater, Less};

    let chars: Vec<char> = text.chars().collect();
    let (mut health, mut mana) = (None, None);
    let mut at = 0;
    while at < chars.len() {
        if display_char(chars[at]).is_none() {
            at += 1;
            continue;
        }
        // One value: its display characters, with the thin spaces between them.
        let start = at;
        let mut end = at;
        let mut value = String::new();
        while let Some(&c) = chars.get(at) {
            if let Some(shown) = display_char(c) {
                value.push(shown);
                end = at;
            } else if !matches!(c, '\u{CFFFF}' | '\u{D0002}') {
                break;
            }
            at += 1;
        }
        let before = start.checked_sub(1).and_then(|i| spacing(chars[i]));
        let after = chars.get(end + 1).copied().and_then(spacing);
        match (before, after) {
            (Some(Less), Some(Greater)) => health = health.or_else(|| gauge(&value)),
            (Some(Greater), Some(Less)) => mana = mana.or_else(|| gauge(&value)),
            _ => {}
        }
    }
    (health, mana)
}

/// `x DIRECTION z` in the coordinates banner: digits from U+E020 and letters from U+E000, with
/// U+E063 as the minus sign and U+E061 between the fields, from U+E060 to U+E064.
fn glyph_coordinates(text: &str) -> Option<Coordinates> {
    let (_, banner) = text.split_once('\u{E060}')?;
    let (banner, _) = banner.split_once('\u{E064}')?;
    let decoded: String = banner
        .chars()
        .filter(|&c| spacing(c).is_none())
        .map(|c| match u32::from(c) {
            code @ 0xE000..=0xE019 => char::from_u32(code - 0xE000 + u32::from('A')),
            code @ 0xE020..=0xE029 => char::from_u32(code - 0xE020 + u32::from('0')),
            0xE061 => Some(' '),
            0xE063 => Some('-'),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let mut words = decoded.split_whitespace();
    let (x, facing, z) = (words.next()?, words.next()?, words.next()?);
    if !is_compass(facing) || words.next().is_some() {
        return None;
    }
    Some(Coordinates {
        x: x.parse().ok()?,
        y: None,
        z: z.parse().ok()?,
    })
}

/// Three click glyphs with arrows between them.
fn glyph_spell(text: &str) -> Option<SpellCast> {
    let shown: Vec<char> = text
        .chars()
        .filter(|&c| !c.is_whitespace() && spacing(c).is_none())
        .collect();
    shown.windows(5).find_map(|w| {
        if w[1] != GLYPH_SPELL_ARROW || w[3] != GLYPH_SPELL_ARROW {
            return None;
        }
        let click = |c| match c {
            '\u{E100}' | '\u{E103}' => Some(Some(Click::Left)),
            '\u{E101}' | '\u{E104}' => Some(Some(Click::Right)),
            '\u{E102}' | '\u{E105}' => Some(None),
            _ => None,
        };
        started([click(w[0])?, click(w[2])?, click(w[4])?])
    })
}

// The classic text.

const HEALTH_ICON: char = '❤';
const MANA_ICON: char = '✺';

struct Fraction {
    start: usize,
    end: usize,
    gauge: Gauge,
}

/// The `current/max` values of `text`, with where they stand.
fn fractions(text: &str) -> Vec<Fraction> {
    let in_value =
        |c: char| c.is_ascii_digit() || matches!(c, '/' | '.' | ',' | 'k' | 'm' | 'b' | 't');
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(offset) = text[at..].find(|c: char| c.is_ascii_digit()) {
        let start = at + offset;
        let end = text[start..]
            .find(|c| !in_value(c))
            .map_or(text.len(), |len| start + len);
        if let Some(gauge) = gauge(&text[start..end]) {
            found.push(Fraction { start, end, gauge });
        }
        at = end;
    }
    found
}

fn text_gauges(text: &str) -> (Option<Gauge>, Option<Gauge>) {
    let fractions = fractions(text);
    let is_icon = |c| c == HEALTH_ICON || c == MANA_ICON;
    let Some(first_icon) = text.find(is_icon) else {
        // The icons were cleaned away: health is on the left and mana on the right, but only
        // when the line holds nothing else that two values could belong to.
        return match fractions.as_slice() {
            [health, mana] if only_status_words(text) => (Some(health.gauge), Some(mana.gauge)),
            _ => (None, None),
        };
    };
    // Icons stand all before their values or all after them.
    let icon_leads = fractions.first().is_none_or(|f| first_icon < f.start);
    let value_of = |icon: char| {
        let at = text.find(icon)?;
        let after = at + icon.len_utf8();
        let found = if icon_leads {
            let limit = text[after..]
                .find(is_icon)
                .map_or(text.len(), |i| after + i);
            fractions
                .iter()
                .find(|f| f.start >= after && f.end <= limit)
        } else {
            let limit = text[..at].rfind(is_icon).unwrap_or(0);
            fractions.iter().rfind(|f| f.start >= limit && f.end <= at)
        };
        found.map(|f| f.gauge)
    };
    (value_of(HEALTH_ICON), value_of(MANA_ICON))
}

/// Whether every word of `text` is a compass point, a spell click or a magnitude.
fn only_status_words(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .all(|word| {
            is_compass(word) || click_word(word).is_some() || matches!(word, "k" | "m" | "b" | "t")
        })
}

fn is_compass(word: &str) -> bool {
    matches!(word, "N" | "NE" | "E" | "SE" | "S" | "SW" | "W" | "NW")
}

/// `x FACING z`, or `x, y, z`.
fn coordinates(text: &str) -> Option<Coordinates> {
    let words: Vec<&str> = text.split(' ').collect();
    words.windows(3).find_map(|w| {
        if is_compass(w[1]) {
            return Some(Coordinates {
                x: w[0].parse().ok()?,
                y: None,
                z: w[2].parse().ok()?,
            });
        }
        let x = w[0].trim_start_matches(['[', '(']).strip_suffix(',')?;
        let y = w[1].strip_suffix(',')?;
        let z = w[2].trim_end_matches([']', ')']);
        Some(Coordinates {
            x: x.parse().ok()?,
            y: Some(y.parse().ok()?),
            z: z.parse().ok()?,
        })
    })
}

fn click_word(word: &str) -> Option<Option<Click>> {
    match word {
        "L" | "Left" => Some(Some(Click::Left)),
        "R" | "Right" => Some(Some(Click::Right)),
        "?" => Some(None),
        _ => None,
    }
}

/// `L-R-?`, `Left-Right-?`, with or without spaces around the dashes.
fn text_spell(text: &str) -> Option<SpellCast> {
    let joined = text.replace(" - ", "-");
    joined.split(' ').find_map(|word| {
        let mut clicks = word.split('-').map(click_word);
        let spell = [clicks.next()??, clicks.next()??, clicks.next()??];
        clicks.next().is_none().then(|| started(spell))?
    })
}

/// A spell, once its first click is made.
fn started(clicks: [Option<Click>; 3]) -> Option<SpellCast> {
    clicks[0].map(|_| SpellCast(clicks))
}

// Numbers.

/// `current/max`, each as [`number`] reads it.
fn gauge(value: &str) -> Option<Gauge> {
    let (current, max) = value.split_once('/')?;
    Some(Gauge {
        current: number(current)?,
        max: number(max)?,
    })
}

/// `1234`, `1,234`, `12k` or `1.5m`. None when it is malformed or doesn't fit.
fn number(text: &str) -> Option<u32> {
    let (digits, scale) = match text.as_bytes().last()? {
        b'k' => (&text[..text.len() - 1], 1_000),
        b'm' => (&text[..text.len() - 1], 1_000_000),
        b'b' => (&text[..text.len() - 1], 1_000_000_000),
        b't' => (&text[..text.len() - 1], 1_000_000_000_000),
        _ => (text, 1_u64),
    };
    let digits = digits.replace(',', "");
    let (whole, decimals) = digits.split_once('.').unwrap_or((&digits, ""));
    let mut value = whole.parse::<u64>().ok()?.checked_mul(scale)?;
    let mut unit = scale;
    for digit in decimals.chars() {
        unit /= 10;
        value = value.checked_add(u64::from(digit.to_digit(10)?) * unit)?;
    }
    u32::try_from(value).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::text_strip::live_dump;

    const L: Option<Click> = Some(Click::Left);
    const R: Option<Click> = Some(Click::Right);

    fn gauge_of(current: u32, max: u32) -> Option<Gauge> {
        Some(Gauge { current, max })
    }

    /// `value` in the resource pack's digits, thin spaces between them.
    fn drawn(value: &str) -> String {
        let mut out = String::new();
        for c in value.chars() {
            let index = "0123456789kmbt./".find(c).unwrap();
            if !out.is_empty() {
                out.push('\u{CFFFF}');
            }
            out.push(char::from_u32(0xE010 + index as u32).unwrap());
        }
        out
    }

    #[test]
    fn classic_line() {
        let bar = parse("§c❤ 1500/2000§0    §7-1234 §fNE§7 567    §b✺ 80/100");
        assert_eq!(bar.health, gauge_of(1500, 2000));
        assert_eq!(bar.mana, gauge_of(80, 100));
        assert_eq!(
            bar.coordinates,
            Some(Coordinates {
                x: -1234,
                y: None,
                z: 567
            })
        );
        assert_eq!(bar.spell, None);
    }

    #[test]
    fn icons_after_their_values() {
        let bar = parse("1500/2000 ❤   80/100 ✺");
        assert_eq!(bar.health, gauge_of(1500, 2000));
        assert_eq!(bar.mana, gauge_of(80, 100));
    }

    #[test]
    fn one_icon_never_takes_the_other_value() {
        let bar = parse("❤  ✺ 80/100");
        assert_eq!((bar.health, bar.mana), (None, gauge_of(80, 100)));
        let bar = parse("❤ 15/20");
        assert_eq!((bar.health, bar.mana), (gauge_of(15, 20), None));
    }

    #[test]
    fn cleaned_line_reads_by_position() {
        let bar = parse("1500/2000  L-R-?  80/100");
        assert_eq!(bar.health, gauge_of(1500, 2000));
        assert_eq!(bar.mana, gauge_of(80, 100));
        assert_eq!(bar.spell, Some(SpellCast([L, R, None])));
        // Two values in a sentence are not health and mana.
        let bar = parse("Stage 1/3, kills 4/10");
        assert_eq!((bar.health, bar.mana), (None, None));
        assert_eq!(parse("Progress 4/10").health, None);
    }

    #[test]
    fn glyph_line() {
        let line = format!(
            "\u{CFF98}\u{E00A}\u{CFFFF}\u{CFF98}\u{CFFC0}{}\u{D0040} \u{D0030}{}\u{CFFA0}",
            drawn("12k/13k"),
            drawn("98/120"),
        );
        let bar = parse(&line);
        assert_eq!(bar.health, gauge_of(12_000, 13_000));
        assert_eq!(bar.mana, gauge_of(98, 120));
    }

    #[test]
    fn glyph_value_without_telling_spaces_is_left_out() {
        let bar = parse(&drawn("98/120"));
        assert_eq!((bar.health, bar.mana), (None, None));
    }

    #[test]
    fn glyph_spell_clicks() {
        let spell = |s: &str| parse(s).spell;
        assert_eq!(
            spell("\u{CFFE0}\u{E101} \u{E106} \u{E100} \u{E106} \u{E102}\u{CFFE0}"),
            Some(SpellCast([R, L, None]))
        );
        assert_eq!(
            spell("\u{E104} \u{E106} \u{E103} \u{E106} \u{E104}"),
            Some(SpellCast([R, L, R]))
        );
        assert_eq!(spell("\u{E102} \u{E106} \u{E102} \u{E106} \u{E102}"), None);
    }

    #[test]
    fn text_spell_clicks() {
        assert_eq!(
            parse("§aL§7-§aR§7-§r§7?").spell,
            Some(SpellCast([L, R, None]))
        );
        assert_eq!(
            parse("Right - Left - Right").spell,
            Some(SpellCast([R, L, R]))
        );
        assert_eq!(parse("?-?-?").spell, None);
        assert_eq!(parse("L-R-L-R").spell, None);
        assert_eq!(parse("L-R").spell, None);
        assert_eq!(SpellCast([R, L, None]).to_string(), "R-L-?");
    }

    #[test]
    fn coordinates_with_height() {
        assert_eq!(
            parse("[12, 64, -340]").coordinates,
            Some(Coordinates {
                x: 12,
                y: Some(64),
                z: -340
            })
        );
        assert_eq!(parse("a N 3").coordinates, None);
    }

    #[test]
    fn numbers() {
        assert_eq!(number("1,234"), Some(1234));
        assert_eq!(number("1.5k"), Some(1500));
        assert_eq!(number("2.25m"), Some(2_250_000));
        assert_eq!(number("5b"), None);
        assert_eq!(number("99999999999999999999t"), None);
        assert_eq!(number("k"), None);
        assert_eq!(number(""), None);
        assert_eq!(number("1.2345k"), Some(1234));
    }

    #[test]
    fn malformed_lines_do_not_panic() {
        for line in [
            "",
            "§",
            "❤",
            "✺❤",
            "❤ /",
            "❤ 1/",
            "❤ 1/2/3",
            "/",
            "1/",
            "N N N",
            "-",
            "--",
            "- - -",
            "❤é1/2é✺",
            "\u{E01F}",
            "\u{CFFFF}\u{E01F}\u{D0002}",
            "\u{E106}\u{E106}",
        ] {
            let _ = parse(line);
        }
        assert_eq!(parse("❤ 1/2/3").health, None);
    }

    #[test]
    fn gauge_fraction_stays_in_range() {
        assert_eq!(Gauge { current: 5, max: 0 }.fraction(), 0.0);
        assert_eq!(
            Gauge {
                current: 30,
                max: 20
            }
            .fraction(),
            1.0
        );
        assert_eq!(
            Gauge {
                current: 5,
                max: 20
            }
            .fraction(),
            0.25
        );
    }

    #[test]
    fn live_capture() {
        let bar = parse(&live_dump::value("action_bar").unwrap());
        assert_eq!(bar.health, gauge_of(22722, 22722));
        assert_eq!(bar.mana, gauge_of(134, 134));
        assert_eq!(
            bar.coordinates,
            Some(Coordinates {
                x: -1718,
                y: None,
                z: -5536,
            })
        );
        assert_eq!(bar.spell, None);
    }
}
