//! The look every Wynntils Horizon panel and screen shares: dark wood, parchment, bronze and gold.
//!
//! The helpers only use `DrawContext::fill` and `text_scaled`, and allocate nothing, so they can
//! run every frame. Rectangles are `[x, y, width, height]` in GUI pixels and colors 0xAARRGGBB.
#![allow(dead_code)] // The palette and widgets are shared: the screens adopt them one by one.

use mod_api::DrawContext;

/// Behind a whole screen, under its panels.
pub const BG_DARK: u32 = 0xF012_0C08;
/// A screen's panel.
pub const BG_PANEL: u32 = 0xE824_190F;
/// A card on a panel, or over the world.
pub const BG_CARD: u32 = 0xC81C_130C;
pub const BG_CARD_HOVER: u32 = 0xE03A_2818;
pub const BG_HEADER: u32 = 0xF033_2213;
/// The empty part of a progress bar or a text field.
pub const BG_TROUGH: u32 = 0xE00E_0906;

pub const BORDER_GOLD: u32 = 0xFFD9_A441;
pub const BORDER_BRONZE: u32 = 0xFF8A_6233;
pub const BORDER_DARK: u32 = 0xFF0D_0805;
/// The light a bevel catches along its top.
pub const HIGHLIGHT: u32 = 0x28FF_E9BF;
/// The shine on the upper half of a bar.
pub const SHINE: u32 = 0x38FF_FFFF;

/// Parchment.
pub const TEXT_PRIMARY: u32 = 0xFFF4_E8CF;
pub const TEXT_GOLD: u32 = 0xFFFF_D479;
pub const TEXT_MUTED: u32 = 0xFFB0_9C7E;
pub const TEXT_SUCCESS: u32 = 0xFFB8_E08A;
pub const TEXT_INFO: u32 = 0xFF9A_D6E8;
pub const TEXT_ALERT: u32 = 0xFFFF_7A66;

pub const PILL_ACTIVE_BG: u32 = 0xF05A_7A2C;
pub const PILL_INACTIVE_BG: u32 = 0xE02B_2019;
pub const PILL_LABEL_BG: u32 = 0xC814_0D08;

pub const BAR_HEALTH: u32 = 0xFFB9_3A32;
pub const BAR_MANA: u32 = 0xFF3A_7FC0;

/// The height of a glyph, without the space below it.
pub const TEXT_HEIGHT: f32 = 8.0;
pub const HEADER_HEIGHT: f32 = 18.0;
/// The height of a pill at scale 1.
pub const PILL_HEIGHT: f32 = 13.0;
const PILL_PADDING: f32 = 5.0;

/// `argb` with its alpha multiplied by `opacity`.
pub fn fade(argb: u32, opacity: f32) -> u32 {
    let alpha = ((argb >> 24) as f32 * opacity.clamp(0.0, 1.0)).round() as u32;
    (alpha << 24) | (argb & 0x00FF_FFFF)
}

/// `rect` made smaller by `by` on every side.
pub fn inset([x, y, w, h]: [f32; 4], by: f32) -> [f32; 4] {
    [
        x + by,
        y + by,
        (w - by * 2.0).max(0.0),
        (h - by * 2.0).max(0.0),
    ]
}

/// A one pixel border just inside `rect`. No pixel is drawn twice, so it can be translucent.
pub fn draw_outline(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], argb: u32) {
    if w < 2.0 || h < 2.0 {
        return;
    }
    draw.fill([x, y, w, 1.0], argb);
    draw.fill([x, y + h - 1.0, w, 1.0], argb);
    draw.fill([x, y + 1.0, 1.0, h - 2.0], argb);
    draw.fill([x + w - 1.0, y + 1.0, 1.0, h - 2.0], argb);
}

/// The wood, the dark edge, the metal bevel inside it, and the light along its top.
fn draw_frame(draw: &mut dyn DrawContext, rect: [f32; 4], fill: u32, bevel: u32, opacity: f32) {
    draw.fill(rect, fade(fill, opacity));
    draw_outline(draw, rect, fade(BORDER_DARK, opacity));
    draw_outline(draw, inset(rect, 1.0), fade(bevel, opacity));
    let [x, y, w, h] = inset(rect, 2.0);
    if w > 0.0 && h >= 1.0 {
        draw.fill([x, y, w, 1.0], fade(HIGHLIGHT, opacity));
    }
}

/// The gold-edged panel of a screen or a dialog.
pub fn draw_ornate_panel(draw: &mut dyn DrawContext, rect: [f32; 4]) {
    draw_frame(draw, rect, BG_PANEL, BORDER_GOLD, 1.0);
}

/// A bronze-edged card. Its frame takes two pixels on every side.
pub fn draw_card(draw: &mut dyn DrawContext, rect: [f32; 4]) {
    draw_card_faded(draw, rect, 1.0);
}

/// [`draw_card`], with an `opacity` from 0 to 1.
pub fn draw_card_faded(draw: &mut dyn DrawContext, rect: [f32; 4], opacity: f32) {
    draw_frame(draw, rect, BG_CARD, BORDER_BRONZE, opacity);
}

/// A title bar, underlined in gold.
pub fn draw_header_bar(draw: &mut dyn DrawContext, rect: [f32; 4], title: &str) {
    let [x, y, w, h] = rect;
    draw.fill(rect, BG_HEADER);
    draw.fill([x, y, w, 1.0], HIGHLIGHT);
    draw.fill([x, y + h - 2.0, w, 1.0], BORDER_GOLD);
    draw.fill([x, y + h - 1.0, w, 1.0], BORDER_DARK);
    draw_centered(draw, [x, y, w, h - 2.0], title, TEXT_GOLD, 1.0);
}

/// A button: gold-edged under the pointer, dimmed when it isn't `enabled`.
pub fn draw_button(
    draw: &mut dyn DrawContext,
    rect: [f32; 4],
    label: &str,
    hovered: bool,
    enabled: bool,
) {
    let (fill, bevel, text) = match (enabled, hovered) {
        (false, _) => (PILL_INACTIVE_BG, BORDER_DARK, TEXT_MUTED),
        (true, true) => (BG_CARD_HOVER, BORDER_GOLD, TEXT_GOLD),
        (true, false) => (BG_HEADER, BORDER_BRONZE, TEXT_PRIMARY),
    };
    draw_frame(draw, rect, fill, bevel, 1.0);
    draw_centered(draw, rect, label, text, 1.0);
}

/// A toggle or tab: green when `active`, gold-edged when active or under the pointer.
pub fn draw_toggle_pill(
    draw: &mut dyn DrawContext,
    rect: [f32; 4],
    label: &str,
    active: bool,
    hovered: bool,
) {
    let fill = if active {
        PILL_ACTIVE_BG
    } else {
        PILL_INACTIVE_BG
    };
    let edge = if active || hovered {
        BORDER_GOLD
    } else {
        BORDER_BRONZE
    };
    let text = if active || hovered {
        TEXT_PRIMARY
    } else {
        TEXT_MUTED
    };
    draw_rounded(draw, rect, fill, edge);
    draw_centered(draw, rect, label, text, 1.0);
}

/// What a progress bar shows.
#[derive(Clone, Copy, Debug)]
pub struct Progress<'a> {
    /// From 0 to 1.
    pub fraction: f32,
    pub color: u32,
    /// Centered on the bar; empty for none.
    pub label: &'a str,
}

/// A bronze-edged trough filled up to `progress`.
pub fn draw_progress_bar(
    draw: &mut dyn DrawContext,
    rect: [f32; 4],
    progress: Progress<'_>,
    opacity: f32,
) {
    draw.fill(rect, fade(BG_TROUGH, opacity));
    draw_outline(draw, rect, fade(BORDER_BRONZE, opacity));
    let [x, y, w, h] = inset(rect, 1.0);
    let filled = w * progress.fraction.clamp(0.0, 1.0);
    // False for NaN, which shows an empty bar.
    if filled > 0.0 {
        draw.fill([x, y, filled, h], fade(progress.color, opacity));
        draw.fill([x, y, filled, (h / 3.0).floor()], fade(SHINE, opacity));
    }
    draw_centered(draw, rect, progress.label, TEXT_PRIMARY, opacity);
}

/// The size of the pill [`draw_pill`] draws around `text`.
pub fn pill_size(draw: &dyn DrawContext, text: &str) -> [f32; 2] {
    [
        draw.text_width(text).ceil() + PILL_PADDING * 2.0,
        PILL_HEIGHT,
    ]
}

/// A gold-edged badge with its top left corner at `at`, as large as [`pill_size`].
pub fn draw_pill(draw: &mut dyn DrawContext, at: [f32; 2], text: &str, color: u32) {
    let [w, h] = pill_size(draw, text);
    let rect = [at[0], at[1], w, h];
    draw_rounded(draw, rect, PILL_LABEL_BG, BORDER_GOLD);
    draw_centered(draw, rect, text, color, 1.0);
}

/// A gold rule in a bronze one, fading out at its ends.
pub fn draw_divider(draw: &mut dyn DrawContext, [x, y]: [f32; 2], width: f32) {
    draw.fill([x, y, width, 1.0], fade(BORDER_BRONZE, 0.6));
    let middle = (width * 0.6).floor();
    let left = x + ((width - middle) / 2.0).floor();
    draw.fill([left, y, middle, 1.0], BORDER_GOLD);
}

/// A bordered box without its four corner pixels.
fn draw_rounded(draw: &mut dyn DrawContext, rect: [f32; 4], fill: u32, edge: u32) {
    let [x, y, w, h] = rect;
    draw.fill(inset(rect, 1.0), fill);
    draw.fill([x + 1.0, y, w - 2.0, 1.0], edge);
    draw.fill([x + 1.0, y + h - 1.0, w - 2.0, 1.0], edge);
    draw.fill([x, y + 1.0, 1.0, h - 2.0], edge);
    draw.fill([x + w - 1.0, y + 1.0, 1.0, h - 2.0], edge);
    draw.fill([x + 2.0, y + 1.0, w - 4.0, 1.0], HIGHLIGHT);
}

/// One line in the middle of `rect`, shrunk if it is too long or tall for it.
fn draw_centered(
    draw: &mut dyn DrawContext,
    [x, y, w, h]: [f32; 4],
    text: &str,
    color: u32,
    opacity: f32,
) {
    let width = draw.text_width(text);
    if width <= 0.0 {
        return;
    }
    // The text grows with a bar taller than usual, as when an overlay is scaled up.
    let tall = (h / (TEXT_HEIGHT + 3.0)).max(1.0).floor();
    let scale = tall
        .min((w - 4.0) / width)
        .min((h - 2.0) / TEXT_HEIGHT)
        .max(0.0);
    let at = [
        x + ((w - width * scale) / 2.0).floor(),
        y + ((h - TEXT_HEIGHT * scale) / 2.0).ceil(),
    ];
    draw.text_scaled(text, at, fade(color, opacity), true, scale);
}

/// The lines of `text` no wider than `room`, as `measure` tells their width.
///
/// Lines break at spaces and line feeds; a word that is too wide alone is split between two
/// characters. Nothing is left out but the spaces at the breaks. There is always a line, and each
/// has a character even where none fits.
pub fn wrap_text(
    text: &str,
    room: f32,
    measure: impl Fn(&str) -> f32,
) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let text = rest?;
        let (line, tail) = match text.split_once('\n') {
            Some((line, tail)) => (line, Some(tail)),
            None => (text, None),
        };
        if measure(line) <= room {
            rest = tail;
            return Some(line);
        }
        let end = break_at(line, room, &measure);
        let after = text[end..].trim_start_matches(' ');
        // Only spaces were left of this line: what follows is the next one.
        rest = match after.strip_prefix('\n') {
            Some(tail) => Some(tail),
            None => Some(after).filter(|after| !after.is_empty()),
        };
        Some(line[..end].trim_end_matches(' '))
    })
}

/// Where to break `line`, which is wider than `room`: at the last space that fits, or else after
/// the last character that does.
fn break_at(line: &str, room: f32, measure: &impl Fn(&str) -> f32) -> usize {
    let fits = |end: &usize| measure(&line[..*end]) <= room;
    let indent = line.len() - line.trim_start_matches(' ').len();
    let spaces = line.match_indices(' ').map(|(at, _)| at);
    if let Some(end) = spaces.filter(|&at| at > indent).take_while(fits).last() {
        return end;
    }
    let ends = line.char_indices().map(|(at, c)| at + c.len_utf8());
    let first = line.chars().next().map_or(0, char::len_utf8);
    ends.take_while(fits).last().unwrap_or(first)
}

/// `rect` moved, not resized, to stay `margin` pixels inside `viewport`. One too large for it
/// starts at the margin, and so does one at a position that isn't a number.
pub fn clamp_screen_rect([x, y, w, h]: [f32; 4], viewport: [f32; 2], margin: f32) -> [f32; 4] {
    let along = |at: f32, length: f32, screen: f32| at.min(screen - margin - length).max(margin);
    let x = if x.is_nan() { margin } else { x };
    let y = if y.is_nan() { margin } else { y };
    [along(x, w, viewport[0]), along(y, h, viewport[1]), w, h]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keeps what was drawn; every character is 6 pixels wide.
    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<(String, [f32; 2], f32)>,
    }

    impl DrawContext for Recorder {
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text_scaled(&mut self, text: &str, at: [f32; 2], _: u32, _: bool, scale: f32) {
            self.texts.push((text.to_owned(), at, scale));
        }
        fn text_width(&self, text: &str) -> f32 {
            width(text)
        }
    }

    fn width(text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }

    fn wrap(text: &str, room: f32) -> Vec<&str> {
        wrap_text(text, room, width).collect()
    }

    #[test]
    fn text_wraps_at_spaces() {
        assert_eq!(wrap("short", 60.0), ["short"]);
        assert_eq!(wrap("exactly 10", 60.0), ["exactly 10"]);
        assert_eq!(wrap("one two three four", 60.0), ["one two", "three four"]);
        assert_eq!(wrap("one two   three", 48.0), ["one two", "three"]);
        assert_eq!(wrap("trailing    ", 48.0), ["trailing"]);
        assert_eq!(wrap("", 60.0), [""]);
    }

    #[test]
    fn long_words_are_split_and_nothing_is_lost() {
        assert_eq!(
            wrap("a unbreakableword é", 60.0),
            ["a", "unbreakabl", "eword é"]
        );
        // Between characters, not bytes.
        assert_eq!(wrap("éèà", 12.0), ["éè", "à"]);
        for room in [0.0, -5.0, f32::NAN] {
            assert_eq!(wrap("éa b", room), ["é", "a", "b"], "{room}");
        }
        let text = "Talk to the Archaeologist at [-1234, 56, 7890] to continue";
        for room in 1..60 {
            let lines = wrap(text, room as f32 * 6.0);
            assert!(lines.iter().all(|line| width(line) <= room as f32 * 6.0));
            assert_eq!(lines.concat().replace(' ', ""), text.replace(' ', ""));
        }
    }

    #[test]
    fn line_feeds_break_lines() {
        assert_eq!(wrap("one\ntwo\n\nthree", 60.0), ["one", "two", "", "three"]);
        assert_eq!(wrap("one two \nthree", 42.0), ["one two", "three"]);
    }

    #[test]
    fn rects_are_kept_inside_the_margin() {
        let view = [480.0, 270.0];
        let clamp = |x, y| clamp_screen_rect([x, y, 100.0, 20.0], view, 4.0);
        assert_eq!(clamp(50.0, 60.0), [50.0, 60.0, 100.0, 20.0]);
        assert_eq!(clamp(-90.0, -1.0), [4.0, 4.0, 100.0, 20.0]);
        assert_eq!(clamp(470.0, 900.0), [376.0, 246.0, 100.0, 20.0]);
        assert_eq!(clamp(f32::INFINITY, f32::NAN), [376.0, 4.0, 100.0, 20.0]);
        let large = clamp_screen_rect([50.0, 50.0, 900.0, 20.0], view, 4.0);
        assert_eq!(large, [4.0, 50.0, 900.0, 20.0]);
    }

    #[test]
    fn every_widget_stays_in_its_rect() {
        let rect = [10.0, 20.0, 80.0, 16.0];
        let long = "A label far too long for its button";
        let progress = Progress {
            fraction: 7.0,
            color: BAR_MANA,
            label: long,
        };
        let widgets: [&dyn Fn(&mut Recorder); 6] = [
            &|draw| draw_ornate_panel(draw, rect),
            &|draw| draw_card(draw, rect),
            &|draw| draw_header_bar(draw, rect, long),
            &|draw| draw_button(draw, rect, long, true, true),
            &|draw| draw_toggle_pill(draw, rect, long, true, false),
            &|draw| draw_progress_bar(draw, rect, progress, 1.0),
        ];
        for (index, widget) in widgets.into_iter().enumerate() {
            let mut draw = Recorder::default();
            widget(&mut draw);
            for ([x, y, w, h], _) in &draw.fills {
                let inside = *x >= 10.0 && *y >= 20.0 && x + w <= 90.0 && y + h <= 36.0;
                assert!(inside && *w >= 0.0 && *h >= 0.0, "widget {index}");
            }
            for (text, [x, y], scale) in &draw.texts {
                let inside = *x >= 10.0 && x + width(text) * scale <= 90.0;
                assert!(inside && *y >= 20.0 && y + 8.0 * scale <= 36.0);
            }
        }
    }

    #[test]
    fn states_look_different() {
        let looks = |widget: &dyn Fn(&mut Recorder)| {
            let mut draw = Recorder::default();
            widget(&mut draw);
            draw.fills
        };
        let rect = [0.0, 0.0, 60.0, 16.0];
        let button = |hovered, enabled| {
            looks(&|draw: &mut Recorder| draw_button(draw, rect, "OK", hovered, enabled))
        };
        assert_ne!(button(false, true), button(true, true));
        assert_ne!(button(false, true), button(false, false));
        let pill = |active, hovered| {
            looks(&|draw: &mut Recorder| draw_toggle_pill(draw, rect, "On", active, hovered))
        };
        assert_ne!(pill(true, false), pill(false, false));
        assert_ne!(pill(false, true), pill(false, false));
    }

    #[test]
    fn bars_fill_by_their_fraction() {
        let filled = |fraction| {
            let progress = Progress {
                fraction,
                color: BAR_HEALTH,
                label: "",
            };
            let mut draw = Recorder::default();
            draw_progress_bar(&mut draw, [0.0, 0.0, 102.0, 11.0], progress, 1.0);
            let bar = draw.fills.iter().find(|(_, color)| *color == BAR_HEALTH);
            bar.map_or(0.0, |(rect, _)| rect[2])
        };
        assert_eq!(filled(0.5), 50.0);
        assert_eq!(filled(2.0), 100.0);
        assert_eq!(filled(-1.0), 0.0);
        assert_eq!(filled(f32::NAN), 0.0);
    }

    #[test]
    fn fading_scales_the_alpha() {
        assert_eq!(fade(0x8012_3456, 0.5), 0x4012_3456);
        assert_eq!(fade(TEXT_GOLD, 1.0), TEXT_GOLD);
    }
}
