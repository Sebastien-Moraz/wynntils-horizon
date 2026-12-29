//! The HUD: health and mana bars, the spell being cast, the world and quest, and the lootrun or
//! raid tracker, in one panel ([`draw`]) or one per overlay of a layout ([`draw_with_layout`]).

use mod_api::{DrawContext, GuiLayerPlacement, HudElement};

use crate::core::overlay_layout::{self, OverlaySpec};
use crate::core::state::{Bar, HudView};

pub const ELEMENT: &str = "wynntils_horizon:status";
/// The panel shows with the hotbar, so F1 and hidden HUDs hide it too.
const PARENT: &str = "minecraft:hotbar";

const MARGIN: f32 = 4.0;
/// Clear of Horizon's FPS counter in the top left corner.
const TOP_MARGIN: f32 = 18.0;
const PADDING: f32 = 3.0;
const BAR_WIDTH: f32 = 110.0;
const BAR_HEIGHT: f32 = 11.0;
const LINE_HEIGHT: f32 = 10.0;
const GAP: f32 = 2.0;

const BACKGROUND: u32 = 0x7800_0000;
const TRACK: u32 = 0xA018_1818;
const HEALTH: u32 = 0xFFC8_2F36;
const MANA: u32 = 0xFF2F_7FD0;
const TEXT: u32 = 0xFFFF_FFFF;
const SPELL_TEXT: u32 = 0xFFFF_E070;
const BADGE_TEXT: u32 = 0xFFB8_E8B0;
const TRACKER_TEXT: u32 = 0xFF80_D8FF;

/// Vanilla HUD layers that can be hidden when the Wynntils HUD replaces them.
const VANILLA_LAYERS: [&str; 5] = [
    "minecraft:player_health",
    "minecraft:food_level",
    "minecraft:armor_level",
    "minecraft:experience_bar",
    "minecraft:experience_level",
];

/// Whether a vanilla GUI layer should be suppressed (P2-9).
pub fn should_hide_vanilla(
    layer: &str,
    hide_vanilla: bool,
    on_wynncraft: bool,
    hud_enabled: bool,
) -> bool {
    hide_vanilla && on_wynncraft && hud_enabled && VANILLA_LAYERS.contains(&layer)
}

pub fn element() -> HudElement {
    HudElement::new(ELEMENT, GuiLayerPlacement::Above(PARENT.into()), PARENT)
}

/// One row of a panel, with its color.
#[derive(Clone, Copy)]
enum Row<'a> {
    Bar(&'a Bar, u32),
    Line(&'a str, u32),
}

impl Row<'_> {
    fn size(&self, draw: &dyn DrawContext) -> [f32; 2] {
        match self {
            Self::Bar(..) => [BAR_WIDTH, BAR_HEIGHT],
            Self::Line(line, _) => [draw.text_width(line), LINE_HEIGHT],
        }
    }
}

/// Draws the panel in the top left corner, as tall as what it shows.
#[cfg_attr(not(test), allow(dead_code))] // The game draws by layout.
pub fn draw(draw: &mut dyn DrawContext, view: &HudView) {
    let mut rows = status_rows(view);
    rows.extend(
        view.badge
            .as_deref()
            .map(|line| Row::Line(line, BADGE_TEXT)),
    );
    let tracker = view.tracker.as_deref();
    rows.extend(tracker.map(|line| Row::Line(line, TRACKER_TEXT)));

    let [width, height] = content_size(draw, &rows);
    // A long quest name is cut at the screen's middle, clear of the boss bars.
    let room = (draw.size()[0] / 2.0 - MARGIN - PADDING * 2.0).max(BAR_WIDTH);
    let width = width.max(BAR_WIDTH).min(room);
    let panel = [
        MARGIN,
        TOP_MARGIN,
        width + PADDING * 2.0,
        height + PADDING * 2.0,
    ];
    draw_panel(draw, panel, &rows, 1.0, 1.0);
}

/// Draws each enabled overlay of `layout` that has something to show, in the order of the layout.
///
/// A panel is only as large as its content, against the side of its box the overlay is anchored
/// to. Lines too long for the box are wrapped, and what still doesn't fit is cut. Overlays the
/// view has no data for, such as the buffs for now, draw nothing.
pub fn draw_with_layout(draw: &mut dyn DrawContext, view: &HudView, layout: &[OverlaySpec]) {
    let viewport = draw.size();
    for spec in layout.iter().filter(|spec| spec.enabled) {
        let opacity = finite_or_one(spec.opacity).clamp(0.0, 1.0);
        let rows = overlay_rows(view, &spec.id);
        if rows.is_empty() || opacity == 0.0 {
            continue;
        }
        // The same scale as in `resolve_rect`.
        let scale =
            finite_or_one(spec.scale).clamp(overlay_layout::MIN_SCALE, overlay_layout::MAX_SCALE);
        let [x, y, box_width, box_height] = spec.resolve_rect(viewport);
        let rows = wrap_rows(draw, rows, box_width / scale - PADDING * 2.0);

        let [width, height] = content_size(draw, &rows);
        let width = ((width + PADDING * 2.0) * scale).min(box_width);
        let height = ((height + PADDING * 2.0) * scale).min(box_height);
        // Anchors go row by row through the 3×3 grid: 0, 1 and 2 are start, middle and end.
        let cell = spec.anchor as usize;
        let align = |slack: f32, step: usize| slack * step as f32 / 2.0;
        let panel = [
            (x + align(box_width - width, cell % 3)).floor(),
            (y + align(box_height - height, cell / 3)).floor(),
            width,
            height,
        ];
        draw_panel(draw, panel, &rows, scale, opacity);
    }
}

fn status_rows(view: &HudView) -> Vec<Row<'_>> {
    let bars = [(&view.health, HEALTH), (&view.mana, MANA)];
    let bars = bars
        .into_iter()
        .filter_map(|(bar, color)| Some(Row::Bar(bar.as_ref()?, color)));
    let spell = view.spell.as_deref();
    bars.chain(spell.map(|line| Row::Line(line, SPELL_TEXT)))
        .collect()
}

/// What the overlay `id` shows; empty if it has nothing to show or isn't drawn here.
fn overlay_rows<'a>(view: &'a HudView, id: &str) -> Vec<Row<'a>> {
    // The view has one tracker line for both, and a lootrun's always starts with this.
    let tracker = |lootrun: bool| {
        view.tracker
            .as_deref()
            .filter(|line| line.starts_with("Lootrun ") == lootrun)
            .map(|line| Row::Line(line, TRACKER_TEXT))
    };
    let row = match id {
        overlay_layout::STATUS => return status_rows(view),
        overlay_layout::QUEST => view
            .badge
            .as_deref()
            .map(|line| Row::Line(line, BADGE_TEXT)),
        overlay_layout::LOOTRUN => tracker(true),
        overlay_layout::RAID => tracker(false),
        _ => None,
    };
    row.into_iter().collect()
}

/// Breaks lines wider than `room` at spaces. A single word that is too wide stays whole.
fn wrap_rows<'a>(draw: &dyn DrawContext, rows: Vec<Row<'a>>, room: f32) -> Vec<Row<'a>> {
    let mut wrapped = Vec::with_capacity(rows.len());
    for row in rows {
        let Row::Line(line, color) = row else {
            wrapped.push(row);
            continue;
        };
        // `end` is the last break that fits in the row begun at `start`.
        let (mut start, mut end) = (0, 0);
        let breaks = line.match_indices(' ').map(|(at, _)| at);
        for at in breaks.chain([line.len()]) {
            if end > start && draw.text_width(&line[start..at]) > room {
                wrapped.push(Row::Line(&line[start..end], color));
                start = end + 1;
            }
            end = at;
        }
        wrapped.push(Row::Line(&line[start..], color));
    }
    wrapped
}

/// The size of `rows` before scaling, without the padding around them.
fn content_size(draw: &dyn DrawContext, rows: &[Row<'_>]) -> [f32; 2] {
    rows.iter().fold([0.0, -GAP], |[width, height], row| {
        let [row_width, row_height] = row.size(draw);
        [width.max(row_width), height + row_height + GAP]
    })
}

/// Draws `rows` from the top of `panel`, cut to it.
fn draw_panel(
    draw: &mut dyn DrawContext,
    panel: [f32; 4],
    rows: &[Row<'_>],
    scale: f32,
    opacity: f32,
) {
    draw.fill(panel, fade(BACKGROUND, opacity));
    if draw.push_clip(panel).is_err() {
        return;
    }
    let x = panel[0] + PADDING * scale;
    let mut y = panel[1] + PADDING * scale;
    for row in rows {
        match *row {
            Row::Bar(bar, color) => draw_bar(draw, bar, [x, y], color, scale, opacity),
            Row::Line(line, color) => {
                draw.text_scaled(line, [x, y + scale], fade(color, opacity), true, scale);
            }
        }
        y += (row.size(draw)[1] + GAP) * scale;
    }
    // Only fails when no clip is open, and ours is.
    let _ = draw.pop_clip();
}

fn draw_bar(
    draw: &mut dyn DrawContext,
    bar: &Bar,
    [x, y]: [f32; 2],
    color: u32,
    scale: f32,
    opacity: f32,
) {
    let [width, height] = [BAR_WIDTH * scale, BAR_HEIGHT * scale];
    draw.fill([x, y, width, height], fade(TRACK, opacity));
    draw.fill([x, y, width * bar.fraction, height], fade(color, opacity));
    let label_x = x + ((width - draw.text_width(&bar.label) * scale) / 2.0).floor();
    let label_at = [label_x, y + 2.0 * scale];
    draw.text_scaled(&bar.label, label_at, fade(TEXT, opacity), true, scale);
}

/// `argb` with its alpha multiplied by `opacity`.
fn fade(argb: u32, opacity: f32) -> u32 {
    let alpha = ((argb >> 24) as f32 * opacity).round() as u32;
    (alpha << 24) | (argb & 0x00FF_FFFF)
}

fn finite_or_one(value: f32) -> f32 {
    if value.is_finite() { value } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use mod_api::GuiClipRefusal;

    use super::*;
    use crate::core::overlay_layout::{Anchor, default_layout};

    /// Keeps what was drawn; every character is 6 pixels wide.
    struct Recorder {
        size: [f32; 2],
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<(String, [f32; 2])>,
        clips: i32,
    }

    impl Default for Recorder {
        fn default() -> Self {
            Self {
                size: [480.0, 270.0],
                fills: Vec::new(),
                texts: Vec::new(),
                clips: 0,
            }
        }
    }

    impl Recorder {
        /// The backgrounds of the panels, in drawing order.
        fn panels(&self) -> Vec<[f32; 4]> {
            let panels = self.fills.iter().filter(|(_, c)| c << 8 == BACKGROUND << 8);
            panels.map(|(rect, _)| *rect).collect()
        }
    }

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            self.size
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text_scaled(&mut self, text: &str, at: [f32; 2], _: u32, _: bool, _: f32) {
            self.texts.push((text.to_owned(), at));
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
        fn push_clip(&mut self, _: [f32; 4]) -> Result<(), GuiClipRefusal> {
            self.clips += 1;
            Ok(())
        }
        fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
            self.clips -= 1;
            Ok(())
        }
    }

    #[test]
    fn full_panel_holds_everything_it_draws() {
        let mut recorder = Recorder::default();
        let view = HudView {
            health: Some(Bar {
                label: "50/100".into(),
                fraction: 0.5,
            }),
            mana: Some(Bar {
                label: "0/100".into(),
                fraction: 0.0,
            }),
            spell: Some("R-L-?".into()),
            badge: Some("WC12 | A quest with quite a long name".into()),
            tracker: None,
            ..HudView::default()
        };
        draw(&mut recorder, &view);
        let [px, py, pw, ph] = recorder.fills[0].0;
        for ([x, y, w, h], _) in &recorder.fills {
            assert!(*x >= px && *y >= py && x + w <= px + pw && y + h <= py + ph);
        }
        for (_, [x, y]) in &recorder.texts {
            assert!(*x >= px && *y >= py && y + 9.0 <= py + ph);
        }
        assert_eq!(recorder.texts.len(), 4);
        assert_eq!(recorder.clips, 0);
        let health = recorder.fills.iter().find(|(_, c)| *c == HEALTH).unwrap();
        assert_eq!(health.0[2], 55.0);
    }

    #[test]
    fn panel_shrinks_and_never_passes_the_middle() {
        let (mut small, mut wide) = (Recorder::default(), Recorder::default());
        let badge = |text: String| HudView {
            badge: Some(text),
            ..HudView::default()
        };
        draw(&mut small, &badge("WC1".into()));
        draw(&mut wide, &badge("x".repeat(500)));
        assert_eq!(small.fills[0].0, [4.0, 18.0, 116.0, 16.0]);
        assert_eq!(wide.fills[0].0[0] + wide.fills[0].0[2], 240.0);
    }

    fn full_view(tracker: &str) -> HudView {
        let bar = || Bar {
            label: "50/100".into(),
            fraction: 0.5,
        };
        HudView {
            health: Some(bar()),
            mana: Some(bar()),
            spell: Some("R-L-?".into()),
            badge: Some("WC12 | A quest with quite a long name".into()),
            tracker: Some(tracker.into()),
            ..HudView::default()
        }
    }

    fn drawn(view: &HudView, layout: &[OverlaySpec]) -> Recorder {
        let mut recorder = Recorder::default();
        draw_with_layout(&mut recorder, view, layout);
        assert_eq!(recorder.clips, 0);
        recorder
    }

    fn holds([x, y, w, h]: [f32; 4], [ix, iy, iw, ih]: [f32; 4]) -> bool {
        ix >= x && iy >= y && ix + iw <= x + w && iy + ih <= y + h
    }

    #[test]
    fn combined_panel_stacks_every_row() {
        let mut recorder = Recorder::default();
        draw(&mut recorder, &full_view("Lootrun 3/10"));
        // 37 characters of quest, two bars and three lines, below the FPS counter.
        assert_eq!(recorder.panels(), [[4.0, 18.0, 228.0, 66.0]]);
        let ys: Vec<f32> = recorder.texts.iter().map(|(_, at)| at[1]).collect();
        assert_eq!(ys, [23.0, 36.0, 48.0, 60.0, 72.0]);
    }

    #[test]
    fn layout_sections_stay_in_their_boxes_without_overlap() {
        let layout = default_layout();
        let trackers = [
            ("Lootrun 3/10 | 2 pulls | 4:32", overlay_layout::LOOTRUN),
            ("Nest of the Grootslangs | Room 2", overlay_layout::RAID),
        ];
        for (tracker, id) in trackers {
            for size in [[480.0, 270.0], [640.0, 360.0], [853.0, 480.0]] {
                let mut recorder = Recorder {
                    size,
                    ..Recorder::default()
                };
                draw_with_layout(&mut recorder, &full_view(tracker), &layout);
                let panels = recorder.panels();
                assert_eq!(panels.len(), 3);
                let ids = [overlay_layout::STATUS, overlay_layout::QUEST, id];
                for (panel, id) in panels.iter().zip(ids) {
                    let spec = layout.iter().find(|spec| spec.id == id).unwrap();
                    let [x, y, w, h] = spec.resolve_rect(size);
                    // Panels start on whole pixels.
                    let area = [x.floor(), y.floor(), w + 1.0, h + 1.0];
                    assert!(holds(area, *panel), "{id}: {panel:?} not in {area:?}");
                }
                for (i, a) in panels.iter().enumerate() {
                    for b in &panels[i + 1..] {
                        let apart = |k: usize| a[k] + a[k + 2] <= b[k] || b[k] + b[k + 2] <= a[k];
                        assert!(apart(0) || apart(1), "{a:?} overlaps {b:?}");
                    }
                }
                for (text, [x, y]) in &recorder.texts {
                    let area = [*x, *y, recorder.text_width(text), 9.0];
                    assert!(panels.iter().any(|panel| holds(*panel, area)), "{text}");
                }
            }
        }
    }

    #[test]
    fn panels_sit_against_their_anchor() {
        let view = HudView {
            badge: Some("WC1".into()),
            ..HudView::default()
        };
        let at = |anchor| {
            let spec = OverlaySpec::new(overlay_layout::QUEST, anchor, [0.0; 2], [100.0, 40.0]);
            drawn(&view, &[spec]).panels()[0]
        };
        assert_eq!(at(Anchor::TopLeft), [0.0, 0.0, 24.0, 16.0]);
        assert_eq!(at(Anchor::Center), [228.0, 127.0, 24.0, 16.0]);
        assert_eq!(at(Anchor::BottomRight), [456.0, 254.0, 24.0, 16.0]);
    }

    #[test]
    fn empty_and_disabled_overlays_draw_nothing() {
        let mut layout = default_layout();
        assert!(drawn(&HudView::default(), &layout).fills.is_empty());

        let view = HudView {
            badge: Some("WC1".into()),
            ..HudView::default()
        };
        assert_eq!(drawn(&view, &layout).fills.len(), 1);
        layout.iter_mut().for_each(|spec| spec.enabled = false);
        assert!(drawn(&view, &layout).fills.is_empty());
        layout.iter_mut().for_each(|spec| {
            spec.enabled = true;
            spec.opacity = 0.0;
        });
        assert!(drawn(&view, &layout).fills.is_empty());
    }

    #[test]
    fn scale_opacity_and_viewport_apply() {
        let view = HudView {
            health: full_view("").health,
            ..HudView::default()
        };
        let mut spec = OverlaySpec::new(
            overlay_layout::STATUS,
            Anchor::BottomRight,
            [500.0, 500.0],
            [116.0, 17.0],
        );
        spec.scale = 2.0;
        spec.opacity = 0.5;
        let recorder = drawn(&view, &[spec]);
        // Pushed back in the screen.
        assert_eq!(
            recorder.fills[0],
            ([248.0, 236.0, 232.0, 34.0], 0x3C00_0000)
        );
        assert_eq!(recorder.fills[2].0, [254.0, 242.0, 110.0, 22.0]);
        assert_eq!(recorder.texts[0].1, [328.0, 246.0]);
    }

    #[test]
    fn long_lines_wrap_at_spaces() {
        let recorder = Recorder::default();
        let wrap = |text: &'static str| -> Vec<&str> {
            let rows = wrap_rows(&recorder, vec![Row::Line(text, TEXT)], 60.0);
            let lines = rows.into_iter().map(|row| match row {
                Row::Line(line, _) => line,
                Row::Bar(..) => unreachable!(),
            });
            lines.collect()
        };
        assert_eq!(wrap("short"), ["short"]);
        assert_eq!(wrap("exactly 10"), ["exactly 10"]);
        assert_eq!(wrap("one two three four"), ["one two", "three four"]);
        assert_eq!(wrap("a unbreakableword é"), ["a", "unbreakableword", "é"]);
    }
}
