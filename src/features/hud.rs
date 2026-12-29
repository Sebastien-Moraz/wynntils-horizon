//! The HUD panel: health and mana bars, the spell being cast, and the world and quest.

use mod_api::{DrawContext, GuiLayerPlacement, HudElement};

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

/// Draws the panel in the top left corner, as tall as what it shows.
pub fn draw(draw: &mut dyn DrawContext, view: &HudView) {
    let bars = [(&view.health, HEALTH), (&view.mana, MANA)];
    let lines = [
        (&view.spell, SPELL_TEXT),
        (&view.badge, BADGE_TEXT),
        (&view.tracker, TRACKER_TEXT),
    ];

    let mut width = BAR_WIDTH;
    let mut height = PADDING * 2.0 - GAP;
    for _ in bars.iter().filter(|(bar, _)| bar.is_some()) {
        height += BAR_HEIGHT + GAP;
    }
    for line in lines.iter().filter_map(|(line, _)| line.as_ref()) {
        height += LINE_HEIGHT + GAP;
        width = width.max(draw.text_width(line));
    }
    // A long quest name is cut at the screen's middle, clear of the boss bars.
    let room = (draw.size()[0] / 2.0 - MARGIN - PADDING * 2.0).max(BAR_WIDTH);
    let width = width.min(room);

    let panel = [MARGIN, TOP_MARGIN, width + PADDING * 2.0, height];
    draw.fill(panel, BACKGROUND);
    if draw.push_clip(panel).is_err() {
        return;
    }
    let x = MARGIN + PADDING;
    let mut y = TOP_MARGIN + PADDING;
    for (bar, color) in bars {
        if let Some(bar) = bar {
            draw_bar(draw, bar, [x, y], color);
            y += BAR_HEIGHT + GAP;
        }
    }
    for (line, color) in lines {
        if let Some(line) = line {
            draw.text(line, [x, y + 1.0], color, true);
            y += LINE_HEIGHT + GAP;
        }
    }
    // Only fails when no clip is open, and ours is.
    let _ = draw.pop_clip();
}

fn draw_bar(draw: &mut dyn DrawContext, bar: &Bar, [x, y]: [f32; 2], color: u32) {
    draw.fill([x, y, BAR_WIDTH, BAR_HEIGHT], TRACK);
    draw.fill([x, y, BAR_WIDTH * bar.fraction, BAR_HEIGHT], color);
    let label_x = x + ((BAR_WIDTH - draw.text_width(&bar.label)) / 2.0).floor();
    draw.text(&bar.label, [label_x, y + 2.0], TEXT, true);
}

#[cfg(test)]
mod tests {
    use mod_api::GuiClipRefusal;

    use super::*;

    /// Keeps what was drawn; every character is 6 pixels wide.
    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<(String, [f32; 2])>,
        clips: i32,
    }

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            [480.0, 270.0]
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text(&mut self, text: &str, at: [f32; 2], _: u32, _: bool) {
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
}
