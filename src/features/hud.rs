//! The HUD: health and mana bars, the spell being cast, the world and quest, and the lootrun or
//! raid tracker, in one panel ([`draw`]) or one per overlay of a layout ([`draw_with_layout`]).
//! A layout also shows the charges of the action bar, and what [`HudExtras`] carries.

use std::borrow::Cow;

use mod_api::{DrawContext, GuiLayerPlacement, HudElement};

use crate::core::actionbar::{Element, MeterKind};
use crate::core::overlay_layout::{self, OverlaySpec};
use crate::core::state::{Bar, HudView};
use crate::features::ui_theme::{self, Progress, fade};

pub const ELEMENT: &str = "wynntils_horizon:status";
/// The panel shows with the hotbar, so F1 and hidden HUDs hide it too.
const PARENT: &str = "minecraft:hotbar";

const MARGIN: f32 = 4.0;
/// Clear of Horizon's FPS counter in the top left corner.
const TOP_MARGIN: f32 = 18.0;
/// Clear of the card's frame.
const PADDING_X: f32 = 5.0;
const PADDING_Y: f32 = 3.0;
const BAR_WIDTH: f32 = 108.0;
const BAR_HEIGHT: f32 = 11.0;
const LINE_HEIGHT: f32 = 10.0;
const GAP: f32 = 2.0;

const HEALTH: u32 = ui_theme::BAR_HEALTH;
const MANA: u32 = ui_theme::BAR_MANA;
const TEXT: u32 = ui_theme::TEXT_PRIMARY;
const SPELL_TEXT: u32 = ui_theme::TEXT_GOLD;
const BADGE_TEXT: u32 = ui_theme::TEXT_SUCCESS;
const TRACKER_TEXT: u32 = ui_theme::TEXT_INFO;
const ALERT_TEXT: u32 = ui_theme::TEXT_ALERT;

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

/// Live data of the trackers that [`HudView`] doesn't carry. What is `None` isn't shown.
#[derive(Clone, Copy, Debug, Default)]
pub struct HudExtras<'a> {
    pub territory: Option<&'a str>,
    pub territory_guild: Option<&'a str>,
    pub emeralds_compact: Option<&'a str>,
    /// What is gained in an hour; "/h" is added if it isn't there.
    pub emeralds_per_hour: Option<&'a str>,
    pub dps: Option<u64>,
    pub hps: Option<u64>,
    pub chest_dry_streak: Option<u32>,
    pub total_chests: Option<u32>,
    pub active_chat_tab: Option<&'a str>,
    /// Which way the quest or the nearest waypoint is, as `▶ Name (142m SE)`.
    pub compass: Option<&'a str>,
    /// The time of the running stopwatch.
    pub stopwatch: Option<&'a str>,
    /// The most urgent territory war.
    pub war_alert: Option<&'a str>,
    /// The bombs thrown on every world.
    pub bombs: Option<&'a str>,
    /// The XP of the profession in use.
    pub profession: Option<&'a str>,
    /// The war being fought, and its tower's effects.
    pub war_lines: &'a [String],
    /// The totems, shields, cooldowns and other class trackers.
    pub class_lines: &'a [String],
    /// The player's own InfoBoxes.
    pub infoboxes: &'a [String],
}

/// One row of a panel, with its color. Only lines put together for this frame are owned.
enum Row<'a> {
    Bar(&'a Bar, u32),
    Line(Cow<'a, str>, u32),
}

impl<'a> Row<'a> {
    fn line(text: impl Into<Cow<'a, str>>, color: u32) -> Self {
        Self::Line(text.into(), color)
    }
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
            .map(|line| Row::line(line, BADGE_TEXT)),
    );
    let tracker = view.tracker.as_deref();
    rows.extend(tracker.map(|line| Row::line(line, TRACKER_TEXT)));

    let [width, height] = content_size(draw, &rows);
    // A long quest name is cut at the screen's middle, clear of the boss bars.
    let room = (draw.size()[0] / 2.0 - MARGIN - PADDING_X * 2.0).max(BAR_WIDTH);
    let width = width.max(BAR_WIDTH).min(room);
    let panel = [
        MARGIN,
        TOP_MARGIN,
        width + PADDING_X * 2.0,
        height + PADDING_Y * 2.0,
    ];
    draw_panel(draw, panel, &rows, 1.0, 1.0);
}

/// Draws each enabled overlay of `layout` that has something to show, in the order of the layout.
///
/// A panel is only as large as its content, against the side of its box the overlay is anchored
/// to. Lines too long for the box are wrapped, and the rows that still don't fit are left out; the damage and
/// emerald overlays are a single line, shrunk to the box instead. Overlays without data draw
/// nothing.
pub fn draw_with_layout(draw: &mut dyn DrawContext, view: &HudView, layout: &[OverlaySpec]) {
    draw_with_layout_extras(draw, view, layout, &HudExtras::default());
}

/// [`draw_with_layout`], with the data of `extras` too.
pub fn draw_with_layout_extras(
    draw: &mut dyn DrawContext,
    view: &HudView,
    layout: &[OverlaySpec],
    extras: &HudExtras<'_>,
) {
    let viewport = draw.size();
    for spec in layout.iter().filter(|spec| spec.enabled) {
        let opacity = finite_or_one(spec.opacity).clamp(0.0, 1.0);
        let mut rows = overlay_rows(view, extras, &spec.id);
        if rows.is_empty() || opacity == 0.0 {
            continue;
        }
        // The same scale as in `resolve_rect`.
        let mut scale =
            finite_or_one(spec.scale).clamp(overlay_layout::MIN_SCALE, overlay_layout::MAX_SCALE);
        let [x, y, box_width, box_height] = spec.resolve_rect(viewport);
        // Their boxes are too low for a second line.
        let single_line = matches!(
            spec.id.as_str(),
            overlay_layout::DPS | overlay_layout::EMERALDS
        );
        if !single_line {
            rows = wrap_rows(draw, rows, box_width / scale - PADDING_X * 2.0);
        }

        let [width, height] = content_size(draw, &rows);
        if single_line {
            scale = scale.min(box_width / (width + PADDING_X * 2.0));
        }
        let width = ((width + PADDING_X * 2.0) * scale).min(box_width);
        let height = ((height + PADDING_Y * 2.0) * scale).min(box_height);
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

/// Draws the short-lived notifications above the middle of the screen, oldest first, between the
/// overlays on both sides.
pub fn draw_notifications(draw: &mut dyn DrawContext, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let [width, height] = draw.size();
    let room = (width - 360.0).clamp(BAR_WIDTH, 300.0);
    let rows = wrap_rows(draw, text_rows(lines, SPELL_TEXT), room);
    let [rows_width, rows_height] = content_size(draw, &rows);
    let panel_width = rows_width + PADDING_X * 2.0;
    let panel = [
        ((width - panel_width) / 2.0).floor(),
        (height / 6.0).floor(),
        panel_width,
        rows_height + PADDING_Y * 2.0,
    ];
    draw_panel(draw, panel, &rows, 1.0, 1.0);
}

fn status_rows(view: &HudView) -> Vec<Row<'_>> {
    let bars = [(&view.health, HEALTH), (&view.mana, MANA)];
    let bars = bars
        .into_iter()
        .filter_map(|(bar, color)| Some(Row::Bar(bar.as_ref()?, color)));
    let spell = view.spell.as_deref();
    bars.chain(spell.map(|line| Row::line(line, SPELL_TEXT)))
        .collect()
}

/// What the overlay `id` shows; empty if it has nothing to show or isn't known.
fn overlay_rows<'a>(view: &'a HudView, extras: &HudExtras<'a>, id: &str) -> Vec<Row<'a>> {
    match id {
        overlay_layout::STATUS => status_rows(view),
        overlay_layout::QUEST => quest_rows(view, extras),
        overlay_layout::LOOTRUN => {
            let chests = chest_line(extras).map(|line| Row::line(line, BADGE_TEXT));
            tracker_row(view, true).into_iter().chain(chests).collect()
        }
        overlay_layout::RAID => tracker_row(view, false).into_iter().collect(),
        overlay_layout::BUFFS => {
            let mut rows = text_rows(extras.war_lines, ALERT_TEXT);
            rows.extend(buff_rows(view, extras));
            rows.extend(text_rows(extras.class_lines, TRACKER_TEXT));
            rows.extend(activity_rows(extras));
            rows
        }
        overlay_layout::DPS => combat_line(extras)
            .map(|line| Row::line(line, SPELL_TEXT))
            .into_iter()
            .collect(),
        overlay_layout::EMERALDS => emerald_line(extras)
            .map(|line| Row::line(line, BADGE_TEXT))
            .into_iter()
            .collect(),
        // There is no map to draw here yet: its box says where the player is.
        overlay_layout::MINIMAP => location_rows(extras),
        _ => Vec::new(),
    }
}

/// The view has one tracker line for both, and a lootrun's always starts with "Lootrun ".
fn tracker_row(view: &HudView, lootrun: bool) -> Option<Row<'_>> {
    view.tracker
        .as_deref()
        .filter(|line| line.starts_with("Lootrun ") == lootrun)
        .map(|line| Row::line(line, TRACKER_TEXT))
}

/// The world and quest, the quest's next step, the compass, and the mini-quest's count. Without a
/// compass line, the quest's position is written instead.
fn quest_rows<'a>(view: &'a HudView, extras: &HudExtras<'a>) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    rows.extend(
        view.badge
            .as_deref()
            .map(|line| Row::line(line, BADGE_TEXT)),
    );
    if let Some(quest) = &view.quest {
        if !quest.objective.is_empty() {
            rows.push(Row::line(quest.objective.as_str(), TEXT));
        }
        if let Some(at) = quest.coords
            && extras.compass.is_none()
        {
            let line = match at.y {
                Some(y) => format!("Compass {}, {y}, {}", at.x, at.z),
                None => format!("Compass {}, {}", at.x, at.z),
            };
            rows.push(Row::line(line, TRACKER_TEXT));
        }
    }
    rows.extend(extras.compass.map(|line| Row::line(line, TRACKER_TEXT)));
    if let Some(mini) = &view.mini_quest {
        let space = if mini.target.is_empty() { "" } else { " " };
        let line = format!(
            "{}{space}{} {}/{}",
            mini.action, mini.target, mini.current, mini.required
        );
        rows.push(Row::line(line, SPELL_TEXT));
    }
    rows
}

fn text_rows(lines: &[String], color: u32) -> Vec<Row<'_>> {
    lines
        .iter()
        .map(|line| Row::line(line.as_str(), color))
        .collect()
}

/// The powder and awakened charges, and the sprint or breath meter. The class trackers have a line
/// for the powder too, which then stands in for this one.
fn buff_rows<'a>(view: &'a HudView, extras: &HudExtras<'a>) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    let tracked = extras
        .class_lines
        .iter()
        .any(|line| line.contains(" special: "));
    if let Some(powder) = view.powder
        && !tracked
        && let Some(element) = powder.element
    {
        let name = match element {
            Element::Air => "Air",
            Element::Earth => "Earth",
            Element::Fire => "Fire",
            Element::Thunder => "Thunder",
            Element::Water => "Water",
        };
        let line = format!("{name} charge {}%", powder.percent);
        rows.push(Row::line(line, SPELL_TEXT));
    }
    if let Some(awakened) = view.awakened {
        let progress = awakened.progress;
        let line = format!("Awakened {}/{}", progress.current, progress.max);
        rows.push(Row::line(line, BADGE_TEXT));
    }
    if let Some(meter) = view.meter {
        let name = match meter.kind {
            // A full or empty plain meter doesn't say which it is; out of water, it is the sprint.
            MeterKind::Sprint | MeterKind::Either => "Sprint",
            MeterKind::Breath => "Breath",
        };
        let line = format!("{name} {}/{}", meter.gauge.current, meter.gauge.max);
        rows.push(Row::line(line, TRACKER_TEXT));
    }
    rows
}

/// The stopwatch, the next war, the bombs and the profession XP, the most urgent first: what
/// doesn't fit is cut from the bottom.
fn activity_rows<'a>(extras: &HudExtras<'a>) -> impl Iterator<Item = Row<'a>> {
    let stopwatch = extras
        .stopwatch
        .map(|time| Row::line(format!("Stopwatch {time}"), TEXT));
    let lines = [
        (extras.war_alert, ALERT_TEXT),
        (extras.bombs, SPELL_TEXT),
        (extras.profession, BADGE_TEXT),
    ];
    let lines = lines
        .into_iter()
        .filter_map(|(line, color)| Some(Row::line(line?, color)));
    stopwatch.into_iter().chain(lines)
}

/// The territory, the guild that holds it, the chat tab, and the player's InfoBoxes.
fn location_rows<'a>(extras: &HudExtras<'a>) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    rows.extend(extras.territory.map(|line| Row::line(line, TEXT)));
    rows.extend(
        extras
            .territory_guild
            .map(|line| Row::line(line, BADGE_TEXT)),
    );
    let tab = extras.active_chat_tab;
    rows.extend(tab.map(|tab| Row::line(format!("Chat: {tab}"), TRACKER_TEXT)));
    rows.extend(text_rows(extras.infoboxes, SPELL_TEXT));
    rows
}

fn combat_line(extras: &HudExtras<'_>) -> Option<String> {
    match (extras.dps, extras.hps) {
        (Some(dps), Some(hps)) => Some(format!("DPS {dps} | HPS {hps}")),
        (Some(dps), None) => Some(format!("DPS {dps}")),
        (None, Some(hps)) => Some(format!("HPS {hps}")),
        (None, None) => None,
    }
}

fn emerald_line<'a>(extras: &HudExtras<'a>) -> Option<Cow<'a, str>> {
    let held = extras.emeralds_compact;
    let Some(rate) = extras.emeralds_per_hour else {
        return held.map(Cow::Borrowed);
    };
    let unit = if rate.ends_with("/h") { "" } else { "/h" };
    Some(match held {
        Some(held) => format!("{held} | {rate}{unit}").into(),
        None => format!("{rate}{unit}").into(),
    })
}

fn chest_line(extras: &HudExtras<'_>) -> Option<String> {
    match (extras.total_chests, extras.chest_dry_streak) {
        (Some(total), Some(dry)) => Some(format!("Chests {total} | Dry {dry}")),
        (Some(total), None) => Some(format!("Chests {total}")),
        (None, Some(dry)) => Some(format!("Dry {dry}")),
        (None, None) => None,
    }
}

/// Breaks lines wider than `room`, as [`ui_theme::wrap_text`] does.
fn wrap_rows<'a>(draw: &dyn DrawContext, rows: Vec<Row<'a>>, room: f32) -> Vec<Row<'a>> {
    let measure = |text: &str| draw.text_width(text);
    let mut wrapped = Vec::with_capacity(rows.len());
    for row in rows {
        match row {
            Row::Line(Cow::Borrowed(text), color) => {
                let lines = ui_theme::wrap_text(text, room, measure);
                wrapped.extend(lines.map(|line| Row::line(line, color)));
            }
            // An owned line is only copied when it has to be broken.
            Row::Line(Cow::Owned(text), color) if measure(&text) > room => {
                let lines = ui_theme::wrap_text(&text, room, measure);
                wrapped.extend(lines.map(|line| Row::line(line.to_owned(), color)));
            }
            row => wrapped.push(row),
        }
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

/// Draws `rows` from the top of a card at `panel`, leaving out those past its bottom.
fn draw_panel(
    draw: &mut dyn DrawContext,
    panel: [f32; 4],
    rows: &[Row<'_>],
    scale: f32,
    opacity: f32,
) {
    ui_theme::draw_card_faded(draw, panel, opacity);
    if draw.push_clip(panel).is_err() {
        return;
    }
    let x = panel[0] + PADDING_X * scale;
    let mut y = panel[1] + PADDING_Y * scale;
    // Half a pixel for rounding.
    let bottom = panel[1] + panel[3] - PADDING_Y * scale + 0.5;
    for (index, row) in rows.iter().enumerate() {
        let height = row.size(draw)[1] * scale;
        // A box too low for a single row still shows a part of it.
        if index > 0 && y + height > bottom {
            break;
        }
        match *row {
            Row::Bar(bar, color) => {
                let progress = Progress {
                    fraction: bar.fraction,
                    color,
                    label: &bar.label,
                };
                let rect = [x, y, BAR_WIDTH * scale, height];
                ui_theme::draw_progress_bar(draw, rect, progress, opacity);
            }
            Row::Line(ref line, color) => {
                draw.text_scaled(line, [x, y + scale], fade(color, opacity), true, scale);
            }
        }
        y += height + GAP * scale;
    }
    // Only fails when no clip is open, and ours is.
    let _ = draw.pop_clip();
}

fn finite_or_one(value: f32) -> f32 {
    if value.is_finite() { value } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use mod_api::GuiClipRefusal;

    use super::*;
    use crate::core::actionbar::{Awakened, Gauge, Meter, PowderCharge};
    use crate::core::overlay_layout::{Anchor, default_layout};
    use crate::core::quests::{MiniQuestProgress, TrackedQuest};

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
            let card = ui_theme::BG_CARD << 8;
            let panels = self.fills.iter().filter(|(_, c)| c << 8 == card);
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
        assert_eq!(health.0[2], 53.0);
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
        assert_eq!(small.fills[0].0, [4.0, 18.0, 118.0, 16.0]);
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
        assert_eq!(recorder.panels(), [[4.0, 18.0, 232.0, 66.0]]);
        let ys: Vec<f32> = recorder.texts.iter().map(|(_, at)| at[1]).collect();
        assert_eq!(ys, [23.0, 36.0, 48.0, 60.0, 72.0]);
    }

    /// The default layout, with the overlays that are hidden in it too.
    fn whole_layout() -> Vec<OverlaySpec> {
        let mut layout = default_layout();
        layout.iter_mut().for_each(|spec| spec.enabled = true);
        layout
    }

    #[test]
    fn native_bars_are_not_repeated_by_default() {
        let recorder = drawn(&full_view("Lootrun 3/10"), &default_layout());
        assert_eq!(recorder.panels().len(), 2);
        let shown = |text: &str| recorder.texts.iter().any(|(drawn, _)| drawn == text);
        assert!(shown("Lootrun 3/10"));
        assert!(!shown("50/100") && !shown("R-L-?"));
    }

    #[test]
    fn a_long_objective_is_shown_whole() {
        let objective = "Bring the ancient relic back to Captain Fenor at [-1500, 40, 210]";
        let view = HudView {
            badge: Some("WC12 | Recover the Past".into()),
            quest: Some(TrackedQuest::new("Recover the Past", objective)),
            ..HudView::default()
        };
        let extras = HudExtras {
            compass: Some("◥ Recover (142m SE)"),
            ..HudExtras::default()
        };
        let mut recorder = Recorder::default();
        draw_with_layout_extras(&mut recorder, &view, &default_layout(), &extras);
        let lines: Vec<&str> = recorder
            .texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect();
        assert_eq!(lines[1..lines.len() - 1].join(" "), objective);
        assert_eq!(lines.last(), Some(&"◥ Recover (142m SE)"));
    }

    #[test]
    fn rows_past_the_box_are_left_out_whole() {
        let boxes: Vec<String> = (0..9).map(|n| format!("Box {n}")).collect();
        let extras = HudExtras {
            infoboxes: &boxes,
            ..HudExtras::default()
        };
        let spec = OverlaySpec::new(
            overlay_layout::MINIMAP,
            Anchor::TopLeft,
            [0.0; 2],
            [100.0, 45.0],
        );
        let mut recorder = Recorder::default();
        draw_with_layout_extras(&mut recorder, &HudView::default(), &[spec], &extras);
        assert_eq!(recorder.texts.len(), 3);
    }

    #[test]
    fn a_meter_of_either_kind_is_the_sprint() {
        let view = HudView {
            meter: Some(Meter {
                kind: MeterKind::Either,
                gauge: Gauge {
                    current: 25,
                    max: 25,
                },
            }),
            ..HudView::default()
        };
        let shown = lines(&view, &HudExtras::default(), overlay_layout::BUFFS);
        assert_eq!(shown, ["Sprint 25/25"]);
    }

    #[test]
    fn layout_sections_stay_in_their_boxes_without_overlap() {
        let layout = whole_layout();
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
        assert_eq!(at(Anchor::TopLeft), [0.0, 0.0, 28.0, 16.0]);
        assert_eq!(at(Anchor::Center), [226.0, 127.0, 28.0, 16.0]);
        assert_eq!(at(Anchor::BottomRight), [452.0, 254.0, 28.0, 16.0]);
    }

    #[test]
    fn empty_and_disabled_overlays_draw_nothing() {
        let mut layout = default_layout();
        assert!(drawn(&HudView::default(), &layout).fills.is_empty());

        let view = HudView {
            badge: Some("WC1".into()),
            ..HudView::default()
        };
        assert_eq!(drawn(&view, &layout).panels().len(), 1);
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
            [118.0, 17.0],
        );
        spec.scale = 2.0;
        spec.opacity = 0.5;
        let recorder = drawn(&view, &[spec]);
        // Pushed back in the screen.
        assert_eq!(
            recorder.fills[0],
            ([244.0, 236.0, 236.0, 34.0], fade(ui_theme::BG_CARD, 0.5))
        );
        let health = recorder.fills.iter().find(|(_, c)| *c == fade(HEALTH, 0.5));
        assert_eq!(health.unwrap().0, [255.0, 243.0, 107.0, 20.0]);
        assert_eq!(recorder.texts[0].1, [326.0, 245.0]);
    }

    #[test]
    fn long_lines_wrap_at_spaces() {
        let recorder = Recorder::default();
        let wrap = |text: &'static str| -> Vec<&str> {
            let rows = wrap_rows(&recorder, vec![Row::line(text, TEXT)], 60.0);
            let lines = rows.into_iter().map(|row| match row {
                Row::Line(Cow::Borrowed(line), _) => line,
                Row::Line(Cow::Owned(_), _) => unreachable!(),
                Row::Bar(..) => unreachable!(),
            });
            lines.collect()
        };
        assert_eq!(wrap("short"), ["short"]);
        assert_eq!(wrap("exactly 10"), ["exactly 10"]);
        assert_eq!(wrap("one two three four"), ["one two", "three four"]);
        assert_eq!(wrap("a unbreakableword é"), ["a", "unbreakabl", "eword é"]);
        let owned = Row::line("one two three four".to_owned(), TEXT);
        assert_eq!(wrap_rows(&recorder, vec![owned], 60.0).len(), 2);
    }

    fn extras() -> HudExtras<'static> {
        HudExtras {
            territory: Some("Ragni"),
            territory_guild: Some("Titans"),
            emeralds_compact: Some("12le 3eb"),
            emeralds_per_hour: Some("4le"),
            dps: Some(12_345),
            hps: Some(678),
            chest_dry_streak: Some(7),
            total_chests: Some(42),
            active_chat_tab: Some("Guild"),
            compass: Some("◥ Q (142m SE)"),
            stopwatch: Some("01:23.4"),
            war_alert: Some("Ragni: war in 1m 05s"),
            bombs: Some("Bombs: 1 | Loot NA1 9m 05s"),
            profession: Some("Mining Lv. 72: +450 XP (900 XP/h)"),
            ..HudExtras::default()
        }
    }

    #[test]
    fn wave_seven_lines_are_shown() {
        let [war, class, boxes] = [["War: Ragni [AVO]"], ["Fire special: 40%"], ["HP 5/10"]]
            .map(|lines| lines.map(str::to_owned));
        let extras = HudExtras {
            war_lines: &war,
            class_lines: &class,
            infoboxes: &boxes,
            ..HudExtras::default()
        };
        let view = HudView {
            powder: Some(PowderCharge {
                element: Some(Element::Fire),
                percent: 40,
            }),
            ..HudView::default()
        };
        // The powder isn't told twice.
        assert_eq!(
            lines(&view, &extras, overlay_layout::BUFFS),
            ["War: Ragni [AVO]", "Fire special: 40%"]
        );
        assert_eq!(lines(&view, &extras, overlay_layout::MINIMAP), ["HP 5/10"]);
    }

    #[test]
    fn notifications_are_centered_and_wrapped() {
        let mut recorder = Recorder::default();
        draw_notifications(&mut recorder, &[]);
        assert!(recorder.panels().is_empty());
        let long = "You don't have enough mana to cast that spell!".to_owned();
        draw_notifications(&mut recorder, &[long]);
        let [x, _, width, _] = recorder.panels()[0];
        assert!(width <= 126.0 && (x + width / 2.0 - 240.0).abs() <= 1.0);
        assert!(recorder.texts.len() > 1);
        assert_eq!(recorder.clips, 0);
    }

    fn rich_view() -> HudView {
        HudView {
            quest: Some(TrackedQuest::new("Q", "Go to [10, 64, -20]")),
            mini_quest: MiniQuestProgress::parse("Slay 25/50 Zombies"),
            powder: Some(PowderCharge {
                element: Some(Element::Fire),
                percent: 80,
            }),
            awakened: Some(Awakened {
                set: 0,
                progress: Gauge {
                    current: 10,
                    max: 22,
                },
            }),
            meter: Some(Meter {
                kind: MeterKind::Sprint,
                gauge: Gauge {
                    current: 20,
                    max: 25,
                },
            }),
            ..full_view("Lootrun 3/10")
        }
    }

    /// The lines of the overlay `id` alone, in a box large enough not to wrap them.
    fn lines(view: &HudView, extras: &HudExtras<'_>, id: &str) -> Vec<String> {
        let spec = OverlaySpec::new(id, Anchor::TopLeft, [0.0; 2], [400.0, 200.0]);
        let mut recorder = Recorder::default();
        draw_with_layout_extras(&mut recorder, view, &[spec], extras);
        assert_eq!(recorder.clips, 0);
        recorder.texts.into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn every_overlay_shows_its_data() {
        let (view, extras) = (rich_view(), extras());
        let shows = |id| lines(&view, &extras, id);
        assert_eq!(shows(overlay_layout::STATUS), ["50/100", "50/100", "R-L-?"]);
        assert_eq!(
            shows(overlay_layout::QUEST),
            [
                "WC12 | A quest with quite a long name",
                "Go to [10, 64, -20]",
                "◥ Q (142m SE)",
                "Slay Zombies 25/50",
            ]
        );
        assert_eq!(
            shows(overlay_layout::LOOTRUN),
            ["Lootrun 3/10", "Chests 42 | Dry 7"]
        );
        assert!(shows(overlay_layout::RAID).is_empty());
        assert_eq!(
            shows(overlay_layout::BUFFS),
            [
                "Fire charge 80%",
                "Awakened 10/22",
                "Sprint 20/25",
                "Stopwatch 01:23.4",
                "Ragni: war in 1m 05s",
                "Bombs: 1 | Loot NA1 9m 05s",
                "Mining Lv. 72: +450 XP (900 XP/h)",
            ]
        );
        assert_eq!(shows(overlay_layout::DPS), ["DPS 12345 | HPS 678"]);
        assert_eq!(shows(overlay_layout::EMERALDS), ["12le 3eb | 4le/h"]);
        assert_eq!(
            shows(overlay_layout::MINIMAP),
            ["Ragni", "Titans", "Chat: Guild"]
        );
        assert!(shows("custom").is_empty());
    }

    #[test]
    fn default_extras_add_nothing() {
        let (view, none) = (rich_view(), HudExtras::default());
        for id in [
            overlay_layout::DPS,
            overlay_layout::EMERALDS,
            overlay_layout::MINIMAP,
        ] {
            assert!(lines(&view, &none, id).is_empty(), "{id}");
        }
        assert_eq!(
            lines(&view, &none, overlay_layout::LOOTRUN),
            ["Lootrun 3/10"]
        );
        // The quest's position stands in for the compass.
        let quest = lines(&view, &none, overlay_layout::QUEST);
        assert_eq!(quest[2], "Compass 10, 64, -20");
        for spec in default_layout() {
            let empty = lines(&HudView::default(), &none, &spec.id);
            assert!(empty.is_empty(), "{}", spec.id);
        }
    }

    #[test]
    fn partial_extras_show_what_they_have() {
        let view = HudView::default();
        let one = HudExtras {
            hps: Some(5),
            emeralds_per_hour: Some("3eb/h"),
            total_chests: Some(2),
            ..HudExtras::default()
        };
        assert_eq!(lines(&view, &one, overlay_layout::DPS), ["HPS 5"]);
        assert_eq!(lines(&view, &one, overlay_layout::EMERALDS), ["3eb/h"]);
        assert_eq!(lines(&view, &one, overlay_layout::LOOTRUN), ["Chests 2"]);
    }

    #[test]
    fn extras_stay_in_the_default_boxes() {
        let layout = whole_layout();
        let mut recorder = Recorder::default();
        let extras = HudExtras {
            dps: Some(u64::MAX),
            ..extras()
        };
        draw_with_layout_extras(&mut recorder, &rich_view(), &layout, &extras);
        // Every overlay but the raid's, as the tracker is a lootrun.
        let shown = layout.iter().filter(|spec| spec.id != overlay_layout::RAID);
        let panels = recorder.panels();
        assert_eq!(panels.len(), layout.len() - 1);
        for (panel, spec) in panels.iter().zip(shown) {
            let [x, y, w, h] = spec.resolve_rect(recorder.size);
            let area = [x.floor(), y.floor(), w + 1.0, h + 1.0];
            assert!(holds(area, *panel), "{}: {panel:?}", spec.id);
        }
        // The single lines are shrunk, not wrapped.
        let dps = format!("DPS {} | HPS 678", u64::MAX);
        assert!(recorder.texts.iter().any(|(text, _)| *text == dps));
    }
}
