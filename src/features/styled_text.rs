//! Reads the game's components into [`StyledText`].

use mod_api::Text;
use mod_api::text::{TextContent, TextStyle};

use crate::core::styled_text::{PartStyle, StyledText, parse_color};

/// Flattens `text`: each component's own characters, then its children, in the style they inherit.
/// `§` codes inside a component become styles too, up to its end: its children don't inherit them.
///
/// The characters are those of [`Text::plain`], less the codes. Like it, this has no language to
/// translate with, and nothing for inline objects, scores and NBT.
pub fn from_mod_text(text: &Text) -> StyledText {
    enum Work<'a> {
        Text(&'a Text, PartStyle),
        Str(&'a str, PartStyle),
    }
    let mut out = StyledText::default();
    // Components nest up to 512 deep, so this has its own stack, last first.
    let mut pending = vec![Work::Text(text, PartStyle::default())];
    while let Some(work) = pending.pop() {
        let (text, inherited) = match work {
            Work::Str(piece, style) => {
                out.push_legacy(piece, &style);
                continue;
            }
            Work::Text(text, inherited) => (text, inherited),
        };
        let style = inherit(inherited, &text.style);
        let mut ahead = Vec::new();
        match &text.content {
            TextContent::Literal(value) => out.push_legacy(value, &style),
            TextContent::Translatable {
                fallback: Some(template),
                arguments,
                ..
            } => {
                let mut arguments = arguments.iter();
                let mut pieces = template.split("%s");
                ahead.extend(pieces.next().map(|piece| Work::Str(piece, style.clone())));
                for piece in pieces {
                    let argument = arguments.next();
                    ahead.extend(argument.map(|text| Work::Text(text, style.clone())));
                    ahead.push(Work::Str(piece, style.clone()));
                }
            }
            TextContent::Translatable { key, .. } => out.push_legacy(key, &style),
            TextContent::Keybind(name) => out.push_legacy(name, &style),
            TextContent::Selector { pattern, .. } => out.push_legacy(pattern, &style),
            TextContent::Score { .. } | TextContent::Nbt { .. } | TextContent::Object(_) => {}
        }
        let children = text.children.iter().rev();
        pending.extend(children.map(|child| Work::Text(child, style.clone())));
        pending.extend(ahead.into_iter().rev());
    }
    out
}

/// What `style` sets, over `parent`. A colour that can't be read leaves the parent's.
fn inherit(parent: PartStyle, style: &TextStyle) -> PartStyle {
    let color = style.color.as_deref().and_then(parse_color);
    PartStyle {
        color: color.or(parent.color),
        font: style.font.clone().or(parent.font),
        bold: style.bold.unwrap_or(parent.bold),
        italic: style.italic.unwrap_or(parent.italic),
        underlined: style.underlined.unwrap_or(parent.underlined),
        strikethrough: style.strikethrough.unwrap_or(parent.strikethrough),
        obfuscated: style.obfuscated.unwrap_or(parent.obfuscated),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::text_strip::strip_codes;

    fn styled(text: Text, set: impl FnOnce(&mut TextStyle)) -> Text {
        let mut style = TextStyle::default();
        set(&mut style);
        text.with_style(style)
    }

    fn parts(text: &Text) -> Vec<(String, PartStyle)> {
        let parts = from_mod_text(text).parts().to_vec();
        parts.into_iter().map(|p| (p.text, p.style)).collect()
    }

    #[test]
    fn children_inherit_what_they_dont_set() {
        let grandchild = styled(Text::literal("c"), |style| {
            style.bold = Some(false);
            style.font = Some("minecraft:tooltip/divider".to_owned());
        });
        let child = styled(Text::literal("b"), |style| {
            style.color = Some("#D9822B".to_owned());
        });
        let root = styled(Text::literal("a"), |style| {
            style.color = Some("red".to_owned());
            style.font = Some("minecraft:hud".to_owned());
            style.bold = Some(true);
            style.italic = Some(true);
            style.underlined = Some(true);
            style.strikethrough = Some(true);
            style.obfuscated = Some(true);
        })
        .append(child.append(grandchild))
        .append(Text::literal("d"));

        let base = PartStyle {
            color: Some(0xFF_5555),
            font: Some("minecraft:hud".to_owned()),
            bold: true,
            italic: true,
            underlined: true,
            strikethrough: true,
            obfuscated: true,
        };
        let orange = PartStyle {
            color: Some(0xD9_822B),
            ..base.clone()
        };
        let divider = PartStyle {
            bold: false,
            font: Some("minecraft:tooltip/divider".to_owned()),
            ..orange.clone()
        };
        assert_eq!(
            parts(&root),
            [
                ("a".to_owned(), base.clone()),
                ("b".to_owned(), orange),
                ("c".to_owned(), divider),
                ("d".to_owned(), base),
            ]
        );
    }

    #[test]
    fn codes_end_with_their_component() {
        let gray = |text: &str| {
            styled(Text::literal(text), |style| {
                style.color = Some("gray".to_owned());
            })
        };
        let text = gray("a§lb§cc§rd").append(Text::literal("e"));
        let runs = from_mod_text(&text).debug_runs();
        assert_eq!(
            runs,
            r##"{#AAAAAA}"a" {#AAAAAA bold}"b" {#FF5555}"c" {#AAAAAA}"de""##
        );
        let text = gray("a§c").append(Text::literal("b"));
        assert_eq!(from_mod_text(&text).debug_runs(), r##"{#AAAAAA}"ab""##);
    }

    #[test]
    fn wrong_colors_are_not_set() {
        let text = styled(Text::literal("a"), |style| {
            style.color = Some("reddish".to_owned());
        });
        assert_eq!(parts(&text), [("a".to_owned(), PartStyle::default())]);
    }

    #[test]
    fn reads_the_characters_plain_does() {
        let argument = |text| {
            styled(Text::literal(text), |style| {
                style.color = Some("gold".to_owned());
            })
        };
        let translated = Text::translate_with_fallback(
            "key",
            "%s has §c%s%s of %%",
            vec![argument("x"), argument("§ay")],
        )
        .append(Text::literal("!"));
        for text in [
            translated,
            Text::translate("item.minecraft.stick", vec![argument("x")]),
            Text::new(TextContent::Keybind("key.drop".to_owned())),
            Text::new(TextContent::Selector {
                pattern: "@a".to_owned(),
                separator: None,
            }),
            Text::new(TextContent::Score {
                name: "a".to_owned(),
                objective: "b".to_owned(),
            }),
            Text::literal("\u{CFFF0}\u{E00F}"),
        ] {
            assert_eq!(from_mod_text(&text).plain(), strip_codes(&text.plain()));
        }
    }

    #[test]
    fn deep_nesting_is_read() {
        let deep = (0..500).fold(Text::literal("end"), |child, _| {
            Text::literal("").append(child)
        });
        assert_eq!(from_mod_text(&deep), StyledText::from_plain("end"));
    }
}
