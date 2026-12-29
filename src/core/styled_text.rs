//! Server text with its styles. Wynncraft uses the same private-use codepoints in several fonts and
//! tells menus, channels and tooltip sections apart by font and colour, which plain text loses.

use std::fmt::Write as _;

use super::dump::format_rust_literal;
use super::text_strip;

/// The 16 named colours, in the order of their legacy codes `§0` to `§f`.
const NAMED_COLORS: [(&str, u32); 16] = [
    ("black", 0x00_0000),
    ("dark_blue", 0x00_00AA),
    ("dark_green", 0x00_AA00),
    ("dark_aqua", 0x00_AAAA),
    ("dark_red", 0xAA_0000),
    ("dark_purple", 0xAA_00AA),
    ("gold", 0xFF_AA00),
    ("gray", 0xAA_AAAA),
    ("dark_gray", 0x55_5555),
    ("blue", 0x55_55FF),
    ("green", 0x55_FF55),
    ("aqua", 0x55_FFFF),
    ("red", 0xFF_5555),
    ("light_purple", 0xFF_55FF),
    ("yellow", 0xFF_FF55),
    ("white", 0xFF_FFFF),
];

/// Reads a component's colour, a name or `#RRGGBB`, as `0xRRGGBB`.
pub fn parse_color(color: &str) -> Option<u32> {
    if let Some(hex) = color.strip_prefix('#') {
        return u32::from_str_radix(hex, 16)
            .ok()
            .filter(|&rgb| rgb <= 0xFF_FFFF);
    }
    let found = NAMED_COLORS.iter().find(|(name, _)| *name == color);
    found.map(|&(_, rgb)| rgb)
}

/// How a run of text is drawn, with everything it inherits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PartStyle {
    /// `0xRRGGBB`; `None` is the default of wherever the text is shown.
    pub color: Option<u32>,
    /// Font identifier, like `minecraft:tooltip/divider`; `None` is the default font.
    pub font: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underlined: bool,
    pub strikethrough: bool,
    pub obfuscated: bool,
}

impl PartStyle {
    /// A colour code also ends the decorations, but not the font.
    fn recolored(self, rgb: u32) -> Self {
        Self {
            color: Some(rgb),
            font: self.font,
            ..Self::default()
        }
    }

    /// The style after the legacy code `code`; `base` is what `§r` goes back to. An unknown code
    /// changes nothing.
    fn after_code(mut self, code: char, base: &Self) -> Self {
        match code.to_ascii_lowercase() {
            'k' => self.obfuscated = true,
            'l' => self.bold = true,
            'm' => self.strikethrough = true,
            'n' => self.underlined = true,
            'o' => self.italic = true,
            'r' => return base.clone(),
            c => {
                if let Some(index) = c.to_digit(16) {
                    return self.recolored(NAMED_COLORS[index as usize].1);
                }
            }
        }
        self
    }

    fn uses_font(&self, wanted: &str) -> bool {
        self.font
            .as_deref()
            .is_some_and(|font| font_matches(font, wanted))
    }
}

/// Whether `wanted` is the identifier `font`, or its last path segments.
fn font_matches(font: &str, wanted: &str) -> bool {
    let font = short_font(font);
    let wanted = short_font(wanted);
    !wanted.is_empty()
        && font
            .strip_suffix(wanted)
            .is_some_and(|before| before.is_empty() || before.ends_with([':', '/']))
}

/// `font` without the default namespace.
fn short_font(font: &str) -> &str {
    font.strip_prefix("minecraft:").unwrap_or(font)
}

/// A run of text in one style.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StyledPart {
    pub text: String,
    pub style: PartStyle,
}

/// Text as runs of different styles: no run is empty, and neighbours never share a style.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct StyledText {
    parts: Vec<StyledPart>,
}

impl StyledText {
    /// `text` as it is, codes included, in the default style.
    pub fn from_plain(text: &str) -> Self {
        let mut out = Self::default();
        out.push(text, &PartStyle::default());
        out
    }

    /// Reads `§` codes into styles.
    pub fn from_legacy(text: &str) -> Self {
        let mut out = Self::default();
        out.push_legacy(text, &PartStyle::default());
        out
    }

    /// Appends `text` as it is, to the last run if it has the same style.
    pub fn push(&mut self, text: &str, style: &PartStyle) {
        if text.is_empty() {
            return;
        }
        match self.parts.last_mut() {
            Some(last) if last.style == *style => last.text.push_str(text),
            _ => self.parts.push(StyledPart {
                text: text.to_owned(),
                style: style.clone(),
            }),
        }
    }

    /// Appends `text`, whose `§` codes start from `base` and return to it at `§r`. Besides the
    /// codes the game draws, reads the colours `§#rrggbbaa`, whose alpha is dropped, and
    /// `§x§r§r§g§g§b§b`. Takes out the same characters as [`text_strip::strip_codes`].
    pub fn push_legacy(&mut self, text: &str, base: &PartStyle) {
        let mut style = base.clone();
        let mut rest = text;
        while let Some((run, after)) = rest.split_once('§') {
            self.push(run, &style);
            let mut chars = after.chars();
            let Some(code) = chars.next() else {
                return;
            };
            rest = chars.as_str();
            match code {
                '#' => {
                    let digits = rest
                        .bytes()
                        .take(8)
                        .take_while(u8::is_ascii_hexdigit)
                        .count();
                    let rgb = rest[..digits].get(..6).and_then(parse_hex);
                    if let Some(rgb) = rgb {
                        style = style.recolored(rgb);
                    }
                    rest = &rest[digits..];
                }
                'x' | 'X' => {
                    if let Some((rgb, after)) = split_spread_hex(rest) {
                        style = style.recolored(rgb);
                        rest = after;
                    }
                }
                _ => style = style.after_code(code, base),
            }
        }
        self.push(rest, &style);
    }

    /// The characters without their styles, icons and spacers included.
    pub fn plain(&self) -> String {
        self.parts.iter().map(|part| part.text.as_str()).collect()
    }

    /// The readable characters: no codes, icons or spacers, and single spaces.
    pub fn clean(&self) -> String {
        text_strip::clean(&self.plain())
    }

    pub fn parts(&self) -> &[StyledPart] {
        &self.parts
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The colour of the first run that has one, as `0xRRGGBB`.
    pub fn first_color(&self) -> Option<u32> {
        self.parts.iter().find_map(|part| part.style.color)
    }

    /// Whether a run is in `font`, given as an identifier or its end, like `tooltip/divider`.
    pub fn has_font(&self, font: &str) -> bool {
        self.parts_with_font(font).next().is_some()
    }

    /// The runs in `font`, given as in [`Self::has_font`].
    pub fn parts_with_font<'a>(&'a self, font: &'a str) -> impl Iterator<Item = &'a StyledPart> {
        self.parts
            .iter()
            .filter(move |part| part.style.uses_font(font))
    }

    /// What is between the runs in `font`, given as in [`Self::has_font`]. As with `str::split`,
    /// the runs themselves are left out, and a section with nothing in it is empty.
    pub fn split_by_font(&self, font: &str) -> Vec<Self> {
        self.parts
            .split(|part| part.style.uses_font(font))
            // Neighbours stay neighbours, so there is nothing to merge.
            .map(|parts| Self {
                parts: parts.to_vec(),
            })
            .collect()
    }

    /// Every run after its style, as in `{hud/top #FF5555 bold}"\u{E010}" {}" 12"`, for
    /// `/wynn dump`. The `minecraft:` of fonts is left out.
    pub fn debug_runs(&self) -> String {
        let mut out = String::new();
        for StyledPart { text, style } in &self.parts {
            let mut words = Vec::new();
            words.extend(style.font.as_deref().map(|f| short_font(f).to_owned()));
            words.extend(style.color.map(|rgb| format!("#{rgb:06X}")));
            for (set, word) in [
                (style.bold, "bold"),
                (style.italic, "italic"),
                (style.underlined, "underlined"),
                (style.strikethrough, "strikethrough"),
                (style.obfuscated, "obfuscated"),
            ] {
                words.extend(set.then(|| word.to_owned()));
            }
            if !out.is_empty() {
                out.push(' ');
            }
            let _ = write!(out, "{{{}}}{}", words.join(" "), format_rust_literal(text));
        }
        out
    }
}

fn parse_hex(digits: &str) -> Option<u32> {
    u32::from_str_radix(digits, 16).ok()
}

/// Reads the six `§` and digit pairs that follow a `§x`, and returns what comes after them.
fn split_spread_hex(text: &str) -> Option<(u32, &str)> {
    let mut rgb = 0;
    let mut chars = text.chars();
    for _ in 0..6 {
        if chars.next() != Some('§') {
            return None;
        }
        rgb = rgb << 4 | chars.next()?.to_digit(16)?;
    }
    Some((rgb, chars.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIVIDER: &str = "minecraft:tooltip/divider";

    fn colored(rgb: u32) -> PartStyle {
        PartStyle {
            color: Some(rgb),
            ..PartStyle::default()
        }
    }

    fn in_font(font: &str) -> PartStyle {
        PartStyle {
            font: Some(font.to_owned()),
            ..PartStyle::default()
        }
    }

    fn text(parts: &[(&str, PartStyle)]) -> StyledText {
        let mut out = StyledText::default();
        for (text, style) in parts {
            out.push(text, style);
        }
        out
    }

    #[test]
    fn colors_are_names_or_hex() {
        assert_eq!(parse_color("gold"), Some(0xFF_AA00));
        assert_eq!(parse_color("#d9822B"), Some(0xD9_822B));
        for wrong in ["", "#", "Gold", "#1000000", "#zz", "123456"] {
            assert_eq!(parse_color(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn plain_text_keeps_its_codes() {
        let plain = StyledText::from_plain("§cred");
        assert_eq!(plain.parts().len(), 1);
        assert_eq!(plain.plain(), "§cred");
        assert_eq!(plain.clean(), "red");
        assert!(StyledText::from_plain("").is_empty());
    }

    #[test]
    fn neighbours_of_one_style_are_merged() {
        let merged = text(&[
            ("a", colored(1)),
            ("", colored(2)),
            ("b", colored(1)),
            ("c", colored(2)),
        ]);
        assert_eq!(merged, text(&[("ab", colored(1)), ("c", colored(2))]));
        assert_eq!(merged.parts().len(), 2);
        assert_eq!(StyledText::from_legacy("§ca§cb§r§cc").parts().len(), 1);
    }

    #[test]
    fn colors_end_decorations_and_reset_ends_all() {
        let bold_red = PartStyle {
            bold: true,
            ..colored(0xFF_5555)
        };
        assert_eq!(
            StyledText::from_legacy("a§c§lb§9c§od§re"),
            text(&[
                ("a", PartStyle::default()),
                ("b", bold_red),
                ("c", colored(0x55_55FF)),
                (
                    "d",
                    PartStyle {
                        italic: true,
                        ..colored(0x55_55FF)
                    }
                ),
                ("e", PartStyle::default()),
            ])
        );
        let all = StyledText::from_legacy("§K§l§M§n§oa");
        assert_eq!(
            all.parts()[0].style,
            PartStyle {
                bold: true,
                italic: true,
                underlined: true,
                strikethrough: true,
                obfuscated: true,
                ..PartStyle::default()
            }
        );
    }

    #[test]
    fn hex_codes() {
        for (legacy, rgb) in [
            ("§#d9822bffBarn", 0xD9_822B),
            ("§#d9822bBarn", 0xD9_822B),
            ("§x§D§9§8§2§2§bBarn", 0xD9_822B),
        ] {
            // The second one's `Ba` are digits too, as they are to `strip_codes`.
            let parsed = StyledText::from_legacy(legacy);
            assert_eq!(parsed.first_color(), Some(rgb), "{legacy}");
            assert_eq!(parsed.plain(), text_strip::strip_codes(legacy));
        }
        assert_eq!(StyledText::from_legacy("§#12 x").first_color(), None);
    }

    #[test]
    fn takes_out_what_strip_codes_does() {
        for legacy in [
            "end§",
            "§",
            "§#",
            "§é§zok",
            "§§cx",
            "§x§1§2x",
            "§x§é§1§1§1§1§1a",
            "§#12é",
            "§#1234567é",
            "\u{E010}§c❤§l 12",
        ] {
            let parsed = StyledText::from_legacy(legacy);
            assert_eq!(parsed.plain(), text_strip::strip_codes(legacy), "{legacy}");
        }
    }

    #[test]
    fn codes_start_from_the_base_and_keep_its_font() {
        let base = PartStyle {
            bold: true,
            font: Some(DIVIDER.to_owned()),
            ..colored(1)
        };
        let mut out = StyledText::default();
        out.push_legacy("a§cb§rc", &base);
        assert_eq!(out.parts()[0].style, base);
        assert_eq!(
            out.parts()[1].style,
            PartStyle {
                font: base.font.clone(),
                ..colored(0xFF_5555)
            }
        );
        assert_eq!(out.parts()[2].style, base);
    }

    #[test]
    fn first_color_skips_runs_without_one() {
        assert_eq!(
            StyledText::from_legacy("a§6b§cc").first_color(),
            Some(0xFF_AA00)
        );
        assert_eq!(StyledText::from_plain("a").first_color(), None);
    }

    #[test]
    fn fonts_are_found_by_identifier_or_end() {
        let divider = text(&[("-", in_font(DIVIDER))]);
        for font in [
            DIVIDER,
            "tooltip/divider",
            "divider",
            "minecraft:tooltip/divider",
        ] {
            assert!(divider.has_font(font), "{font}");
        }
        for font in ["", "ivider", "tooltip", "wynntils:tooltip/divider"] {
            assert!(!divider.has_font(font), "{font}");
        }
        assert!(text(&[("-", in_font("wynntils:tooltip/divider"))]).has_font("tooltip/divider"));
        assert!(text(&[("-", in_font("tooltip/divider"))]).has_font(DIVIDER));
        assert!(!StyledText::from_plain("-").has_font("default"));
    }

    #[test]
    fn splits_at_a_font() {
        let lore = text(&[
            ("Warp", colored(1)),
            (" Wand", colored(2)),
            ("\u{E000}", in_font(DIVIDER)),
            ("Stats", colored(1)),
            ("\u{E000}", in_font("tooltip/divider")),
        ]);
        assert_eq!(lore.parts_with_font("tooltip/divider").count(), 2);
        assert_eq!(
            lore.split_by_font("tooltip/divider"),
            [
                text(&[("Warp", colored(1)), (" Wand", colored(2))]),
                text(&[("Stats", colored(1))]),
                StyledText::default(),
            ]
        );
        assert_eq!(lore.split_by_font("space"), std::slice::from_ref(&lore));
    }

    #[test]
    fn debug_runs_show_each_style() {
        let runs = text(&[
            (
                "\u{E010}",
                PartStyle {
                    font: Some("minecraft:hud/top".to_owned()),
                    bold: true,
                    ..colored(0x0F_5555)
                },
            ),
            (" 1\"2", PartStyle::default()),
            ("x", in_font("wynn:y")),
        ]);
        assert_eq!(
            runs.debug_runs(),
            r#"{hud/top #0F5555 bold}"\u{E010}" {}" 1\"2" {wynn:y}"x""#
        );
        assert_eq!(StyledText::default().debug_runs(), "");
    }
}
