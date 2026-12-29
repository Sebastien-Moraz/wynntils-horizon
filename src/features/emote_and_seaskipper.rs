//! Two fullscreen screens on Horizon's mod screen: a radial emote wheel and a map of the
//! Seaskipper's ports.
//!
//! Neither sends anything. Whoever opens them runs the command, sets the waypoint and closes the
//! screen, as the returned action asks.

use std::f32::consts::{FRAC_PI_4, TAU};

use mod_api::{DrawContext, Flow};

use crate::core::waypoints::Waypoint;
use crate::features::ui_theme;

const LEFT_BUTTON: i32 = 0;
/// GLFW's control, alt and super bits.
const SHORTCUT_MODIFIERS: u32 = 2 | 4 | 8;

const OPAQUE: u32 = 0xFF00_0000;
const WEDGE: u32 = ui_theme::BG_PANEL | OPAQUE;
/// Every other wedge, so that neighbours are told apart.
const WEDGE_ALTERNATE: u32 = ui_theme::BG_HEADER | OPAQUE;
/// The wedge under the pointer. Nothing else of the wheel has this color.
const HOVERED: u32 = ui_theme::BORDER_BRONZE;
const OCEAN: u32 = 0xFF12_3048;
const PORT: u32 = ui_theme::TEXT_GOLD;
const PLAYER: u32 = ui_theme::TEXT_SUCCESS;
const TEXT: u32 = ui_theme::TEXT_PRIMARY;
const DIMMED: u32 = ui_theme::TEXT_MUTED;
const OUTLINE: u32 = ui_theme::BORDER_DARK;

// ---------------------------------------------------------------------------------------------
// Emote wheel
// ---------------------------------------------------------------------------------------------

/// The label and command of each wedge, clockwise from the top.
pub const EMOTES: [(&str, &str); 8] = [
    ("Wave", "/emote wave"),
    ("Bow", "/emote bow"),
    ("Cheer", "/emote cheer"),
    ("Dance", "/emote dance"),
    ("Salute", "/emote salute"),
    ("Laugh", "/emote laugh"),
    ("Cry", "/emote cry"),
    ("Sit", "/emote sit"),
];

/// The radius of the dead zone, in GUI pixels.
const INNER_RADIUS: f32 = 30.0;
/// The largest radius drawn; wedges are chosen by angle even beyond it.
const OUTER_RADIUS: f32 = 100.0;
/// The side of the squares the wheel is drawn with.
const CELL: f32 = 2.0;

/// The wedge at that offset from the wheel's center, `dy` growing down the screen. Wedge 0 is
/// centered on the top and they go clockwise. `None` in the dead zone.
pub fn wedge_for_offset(dx: f32, dy: f32) -> Option<usize> {
    let distance = dx.hypot(dy);
    if !distance.is_finite() || distance < INNER_RADIUS {
        return None;
    }
    // Clockwise from the top.
    let angle = dx.atan2(-dy).rem_euclid(TAU);
    Some(((angle + FRAC_PI_4 / 2.0) / FRAC_PI_4) as usize % EMOTES.len())
}

/// What the wheel asks its caller to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmoteAction {
    None,
    Close,
    Selected {
        label: &'static str,
        command: &'static str,
    },
}

fn select(index: usize) -> EmoteAction {
    let (label, command) = EMOTES[index];
    EmoteAction::Selected { label, command }
}

fn wedge_at(mouse: [f32; 2], [width, height]: [f32; 2]) -> Option<usize> {
    wedge_for_offset(mouse[0] - width / 2.0, mouse[1] - height / 2.0)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EmoteWheelScreen;

impl EmoteWheelScreen {
    /// `mouse` is in GUI pixels, as `ScreenView::mouse`.
    pub fn draw(&self, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let size = draw.size();
        let [width, height] = size;
        let center = [width / 2.0, height / 2.0];
        let radius = (width.min(height) / 2.0 - 8.0).clamp(INNER_RADIUS, OUTER_RADIUS);
        let hovered = wedge_at(mouse, size);
        draw.fill([0.0, 0.0, width, height], ui_theme::BG_DARK);
        // The rim shows around the wedges, and the hub fills the dead zone.
        draw_disc(draw, center, radius + 2.0 * CELL, OUTLINE);
        draw_disc(draw, center, radius + CELL, ui_theme::BORDER_GOLD);
        draw_wheel(draw, center, radius, hovered);
        draw_disc(draw, center, INNER_RADIUS, ui_theme::BORDER_GOLD);
        draw_disc(draw, center, INNER_RADIUS - CELL, WEDGE);

        let label_radius = (INNER_RADIUS + radius) / 2.0;
        for (index, (label, _)) in EMOTES.iter().enumerate() {
            let (sin, cos) = (index as f32 * FRAC_PI_4).sin_cos();
            let at = [
                center[0] + sin * label_radius,
                center[1] - cos * label_radius,
            ];
            draw_centered(draw, label, [at[0], at[1] - 9.0], TEXT);
            let color = if hovered == Some(index) { TEXT } else { DIMMED };
            draw_centered(draw, &(index + 1).to_string(), [at[0], at[1] + 1.0], color);
        }
        let middle = hovered.map_or("Emotes", |index| EMOTES[index].0);
        let at = [center[0], center[1] - 4.0];
        draw_centered(draw, middle, at, ui_theme::TEXT_GOLD);
    }

    /// A left click outside the dead zone picks the wedge under the mouse.
    pub fn mouse_pressed(
        &self,
        mouse: [f32; 2],
        button: i32,
        viewport: [f32; 2],
    ) -> (Flow, EmoteAction) {
        if button != LEFT_BUTTON {
            return (Flow::Continue, EmoteAction::None);
        }
        let action = wedge_at(mouse, viewport).map_or(EmoteAction::None, select);
        (Flow::Cancel, action)
    }

    /// `1` to `8` pick an emote and Escape closes the wheel; other keys are left to the game.
    ///
    /// `key` is vanilla's name for it (`key.keyboard.1`) and `modifiers` are GLFW's bits.
    pub fn key_pressed(&self, key: &str, modifiers: u32) -> (Flow, EmoteAction) {
        let ignored = (Flow::Continue, EmoteAction::None);
        if modifiers & SHORTCUT_MODIFIERS != 0 {
            return ignored;
        }
        let key = key.strip_prefix("key.keyboard.").unwrap_or(key);
        if key == "escape" {
            return (Flow::Cancel, EmoteAction::Close);
        }
        let number = key.strip_prefix("keypad.").unwrap_or(key);
        match number.as_bytes() {
            &[digit @ b'1'..=b'8'] => (Flow::Cancel, select(usize::from(digit - b'1'))),
            _ => ignored,
        }
    }
}

/// A disc of the cells whose middle is within `radius`, as [`draw_wheel`] picks them.
fn draw_disc(draw: &mut dyn DrawContext, [cx, cy]: [f32; 2], radius: f32, argb: u32) {
    let rows = (radius / CELL).ceil() as i32;
    for row in -rows..rows {
        let dy = (row as f32 + 0.5) * CELL;
        let reach = (radius * radius - dy * dy).max(0.0).sqrt();
        let half = (reach / CELL + 0.5).floor() * CELL;
        if half > 0.0 {
            draw.fill([cx - half, cy + row as f32 * CELL, half * 2.0, CELL], argb);
        }
    }
}

/// Fills the ring row by row, one rectangle for each run of cells of the same wedge.
fn draw_wheel(draw: &mut dyn DrawContext, [cx, cy]: [f32; 2], radius: f32, hovered: Option<usize>) {
    let cells = (radius / CELL) as i32;
    for row in -cells..cells {
        let dy = (row as f32 + 0.5) * CELL;
        let mut run: Option<(usize, i32)> = None;
        // One past the last column, to end the last run.
        for column in -cells..=cells {
            let dx = (column as f32 + 0.5) * CELL;
            let wedge = wedge_for_offset(dx, dy).filter(|_| dx.hypot(dy) <= radius);
            if run.map(|(wedge, _)| wedge) == wedge {
                continue;
            }
            if let Some((index, from)) = run {
                let color = if hovered == Some(index) {
                    HOVERED
                } else if index % 2 == 0 {
                    WEDGE
                } else {
                    WEDGE_ALTERNATE
                };
                let rect = [
                    cx + from as f32 * CELL,
                    cy + row as f32 * CELL,
                    (column - from) as f32 * CELL,
                    CELL,
                ];
                draw.fill(rect, color);
            }
            run = wedge.map(|wedge| (wedge, column));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Seaskipper map
// ---------------------------------------------------------------------------------------------

/// A place the Seaskipper sails to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub name: &'static str,
    pub x: i32,
    pub z: i32,
    /// A rough ticket price in emeralds, only for guidance: no current price list is published,
    /// and these are not verified in game.
    pub estimated_cost: u32,
}

const fn port(name: &'static str, x: i32, z: i32, estimated_cost: u32) -> Port {
    Port {
        name,
        x,
        z,
        estimated_cost,
    }
}

/// The docks are the "Seaskipper Fast Travel" markers of Wynncraft's public API
/// (`/v3/map/locations/markers`), named after the closest place on the official wiki. Corkus City
/// has no such marker, and none is close to Skiens Island: those two are the places themselves.
pub const PORTS: [Port; 12] = [
    port("Nemract", 188, -2272, 4),
    port("Selchar", 97, -3062, 8),
    port("Llevigar", -1942, -4219, 24),
    port("Corkus City", -1620, -2870, 16),
    port("Pirate Cove", -688, -3153, 10),
    port("Mage Island", 857, -2823, 12),
    port("Durum Isles", 418, -2953, 8),
    port("Rooster Island", -45, -2518, 4),
    port("Bear Zoo", -292, -2503, 6),
    port("Skiens Island", 380, -3485, 12),
    port("Jofash Docks", 1261, -4086, 20),
    port("Maro Peaks", 147, -3805, 12),
];

const TITLE: &str = "V.S.S. Seaskipper";
const LEGEND: &str = "[Click] Set waypoint  [Esc] Close";
/// Height of the bars at the top and bottom of the screen.
const BAR_HEIGHT: f32 = 14.0;
/// Room between the edges of the sea and the outermost ports.
const SEA_MARGIN: f32 = 20.0;
/// How close the mouse must be to a port to hover it, in pixels.
const PORT_REACH: f32 = 8.0;
const LINE_HEIGHT: f32 = 10.0;

/// Where the world's `(x, z)` is on a screen of that size: north up, at the same scale both ways,
/// with all the ports fitted between the bars.
pub fn project(x: f64, z: f64, [width, height]: [f32; 2]) -> [f32; 2] {
    let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
    for port in &PORTS {
        for (axis, value) in [port.x, port.z].into_iter().enumerate() {
            min[axis] = min[axis].min(f64::from(value));
            max[axis] = max[axis].max(f64::from(value));
        }
    }
    let inner_width = f64::from((width - 2.0 * SEA_MARGIN).max(1.0));
    let inner_height = f64::from((height - 2.0 * (BAR_HEIGHT + SEA_MARGIN)).max(1.0));
    let scale = (inner_width / (max[0] - min[0])).min(inner_height / (max[1] - min[1]));
    [
        width / 2.0 + ((x - (min[0] + max[0]) / 2.0) * scale) as f32,
        height / 2.0 + ((z - (min[1] + max[1]) / 2.0) * scale) as f32,
    ]
}

fn port_position(port: &Port, viewport: [f32; 2]) -> [f32; 2] {
    project(f64::from(port.x), f64::from(port.z), viewport)
}

/// The closest port within reach of the mouse.
pub fn port_at(mouse: [f32; 2], viewport: [f32; 2]) -> Option<&'static Port> {
    PORTS
        .iter()
        .map(|port| {
            let [x, y] = port_position(port, viewport);
            ((x - mouse[0]).hypot(y - mouse[1]), port)
        })
        .filter(|&(distance, _)| distance <= PORT_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, port)| port)
}

/// What the map asks its caller to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeaskipperAction {
    None,
    Close,
    /// `pos` is the world's `(x, z)`.
    SetWaypoint {
        name: &'static str,
        pos: (i32, i32),
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SeaskipperScreen;

impl SeaskipperScreen {
    /// `mouse` is in GUI pixels and `player` is the player's position, if known. A player off the
    /// map is shown at its edge.
    pub fn draw(&self, draw: &mut dyn DrawContext, mouse: [f32; 2], player: Option<[f64; 3]>) {
        let size = draw.size();
        let [width, height] = size;
        draw.fill([0.0, 0.0, width, height], ui_theme::BG_DARK);
        ui_theme::draw_ornate_panel(draw, [0.0, 0.0, width, height]);
        let sea = [2.0, BAR_HEIGHT, width - 4.0, height - 2.0 * BAR_HEIGHT];
        draw.fill(sea, OCEAN);

        let hovered = port_at(mouse, size);
        let mut placed: Vec<[f32; 4]> = Vec::new();
        for port in &PORTS {
            let [x, y] = port_position(port, size);
            let is_hovered = hovered == Some(port);
            if is_hovered {
                draw.fill([x - 5.0, y - 5.0, 10.0, 10.0], TEXT);
                draw.fill([x - 4.0, y - 4.0, 8.0, 8.0], OUTLINE);
                draw.fill([x - 3.0, y - 3.0, 6.0, 6.0], PORT);
            } else {
                draw.fill([x - 3.0, y - 3.0, 6.0, 6.0], OUTLINE);
                draw.fill([x - 2.0, y - 2.0, 4.0, 4.0], PORT);
            }
            // Right of the dot, or left of it at the screen's edge; left out if it would overlap.
            let text_width = draw.text_width(port.name);
            let left = if x + 7.0 + text_width > width - 3.0 {
                x - 7.0 - text_width
            } else {
                x + 7.0
            };
            let label = [left, y - 4.0, text_width, LINE_HEIGHT];
            if !placed.iter().any(|&other| overlaps(label, other)) {
                placed.push(label);
                let color = if is_hovered { PORT } else { TEXT };
                draw.text(port.name, [left, y - 4.0], color, true);
            }
        }

        if let Some([px, _, pz]) = player {
            let [x, y] = project(px, pz, size);
            let x = x.clamp(6.0, (width - 6.0).max(6.0));
            let y = y.clamp(
                BAR_HEIGHT + 4.0,
                (height - BAR_HEIGHT - 4.0).max(BAR_HEIGHT + 4.0),
            );
            draw.fill([x - 4.0, y - 4.0, 8.0, 8.0], OUTLINE);
            draw.fill([x - 3.0, y - 3.0, 6.0, 6.0], PLAYER);
        }

        let bar = [2.0, 2.0, width - 4.0, BAR_HEIGHT - 2.0];
        ui_theme::draw_header_bar(draw, bar, TITLE);
        let top = height - BAR_HEIGHT;
        draw.fill(
            [2.0, top, width - 4.0, BAR_HEIGHT - 2.0],
            ui_theme::BG_HEADER,
        );
        ui_theme::draw_divider(draw, [2.0, top], width - 4.0);
        draw_centered(draw, LEGEND, [width / 2.0, top + 2.0], DIMMED);

        if let Some(port) = hovered {
            draw_tooltip(draw, mouse, port, player);
        }
    }

    /// A left click on a port asks for a waypoint there.
    pub fn mouse_pressed(
        &self,
        mouse: [f32; 2],
        button: i32,
        viewport: [f32; 2],
    ) -> (Flow, SeaskipperAction) {
        if button != LEFT_BUTTON {
            return (Flow::Continue, SeaskipperAction::None);
        }
        let action = port_at(mouse, viewport).map_or(SeaskipperAction::None, |port| {
            SeaskipperAction::SetWaypoint {
                name: port.name,
                pos: (port.x, port.z),
            }
        });
        (Flow::Cancel, action)
    }

    /// Escape closes the map; other keys are left to the game.
    pub fn key_pressed(&self, key: &str) -> (Flow, SeaskipperAction) {
        if key.strip_prefix("key.keyboard.").unwrap_or(key) == "escape" {
            (Flow::Cancel, SeaskipperAction::Close)
        } else {
            (Flow::Continue, SeaskipperAction::None)
        }
    }
}

/// The port's name, how far it is from the player and its price, beside the mouse.
fn tooltip_lines(port: &Port, player: Option<[f64; 3]>) -> Vec<String> {
    let mut lines = vec![port.name.to_owned()];
    if let Some([x, _, z]) = player {
        let distance = (f64::from(port.x) - x).hypot(f64::from(port.z) - z);
        lines.push(format!("Distance: {}", Waypoint::format_distance(distance)));
    }
    lines.push(format!("Ticket: ~{} emeralds (est.)", port.estimated_cost));
    lines
}

fn draw_tooltip(
    draw: &mut dyn DrawContext,
    [mx, my]: [f32; 2],
    port: &Port,
    player: Option<[f64; 3]>,
) {
    let lines = tooltip_lines(port, player);
    let viewport = draw.size();
    let box_width = lines
        .iter()
        .map(|line| draw.text_width(line))
        .fold(0.0, f32::max)
        + 8.0;
    let box_height = lines.len() as f32 * LINE_HEIGHT + 6.0;
    let x = if mx + 10.0 + box_width > viewport[0] {
        mx - 10.0 - box_width
    } else {
        mx + 10.0
    };
    let rect = [x, my + 10.0, box_width, box_height];
    let rect = ui_theme::clamp_screen_rect(rect, viewport, 2.0);
    // Twice, so that the map's names don't show through.
    draw.fill(rect, ui_theme::BG_DARK);
    ui_theme::draw_ornate_panel(draw, rect);
    let [x, y, ..] = rect;
    for (index, line) in lines.iter().enumerate() {
        let color = if index == 0 { PORT } else { TEXT };
        let at = [x + 4.0, y + 4.0 + index as f32 * LINE_HEIGHT];
        draw.text(line, at, color, true);
    }
}

fn draw_centered(draw: &mut dyn DrawContext, text: &str, [x, y]: [f32; 2], color: u32) {
    let left = (x - draw.text_width(text) / 2.0).floor();
    draw.text(text, [left, y], color, true);
}

fn overlaps([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f32; 2] = [480.0, 270.0];
    /// The smallest GUI the game scales to.
    const SMALL: [f32; 2] = [320.0, 240.0];

    /// Keeps what was drawn; every character is 6 pixels wide.
    #[derive(Default)]
    struct Recorder {
        size: [f32; 2],
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<String>,
    }

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            self.size
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text(&mut self, text: &str, _: [f32; 2], _: u32, _: bool) {
            self.texts.push(text.to_owned());
        }
        fn text_scaled(&mut self, text: &str, _: [f32; 2], _: u32, _: bool, _: f32) {
            self.texts.push(text.to_owned());
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    fn recorder(size: [f32; 2]) -> Recorder {
        Recorder {
            size,
            ..Recorder::default()
        }
    }

    /// The offset at `radius` from the center, `degrees` clockwise from the top.
    fn offset(degrees: f32, radius: f32) -> (f32, f32) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (sin * radius, -cos * radius)
    }

    #[test]
    fn wedges_go_clockwise_from_the_top() {
        for index in 0..8 {
            let middle = index as f32 * 45.0;
            for degrees in [middle - 22.0, middle, middle + 22.0] {
                for radius in [INNER_RADIUS + 0.1, 60.0, 500.0] {
                    let (dx, dy) = offset(degrees, radius);
                    assert_eq!(wedge_for_offset(dx, dy), Some(index), "{degrees}");
                }
            }
        }
        assert_eq!(wedge_for_offset(50.0, 0.0), Some(2));
        assert_eq!(wedge_for_offset(0.0, 50.0), Some(4));
        assert_eq!(wedge_for_offset(-50.0, 0.0), Some(6));
    }

    #[test]
    fn the_middle_is_a_dead_zone() {
        for (dx, dy) in [(0.0, 0.0), (INNER_RADIUS - 0.1, 0.0), (15.0, -15.0)] {
            assert_eq!(wedge_for_offset(dx, dy), None);
        }
        assert_eq!(wedge_for_offset(f32::NAN, 0.0), None);
    }

    #[test]
    fn number_keys_pick_emotes_and_escape_closes() {
        let wheel = EmoteWheelScreen;
        for (index, (label, command)) in EMOTES.into_iter().enumerate() {
            let selected = (Flow::Cancel, EmoteAction::Selected { label, command });
            let number = index + 1;
            for key in ["key.keyboard.", "key.keyboard.keypad."] {
                assert_eq!(wheel.key_pressed(&format!("{key}{number}"), 0), selected);
            }
        }
        assert_eq!(
            wheel.key_pressed("key.keyboard.escape", 0),
            (Flow::Cancel, EmoteAction::Close)
        );
        let ignored = (Flow::Continue, EmoteAction::None);
        for key in ["0", "9", "12", "e"] {
            assert_eq!(
                wheel.key_pressed(&format!("key.keyboard.{key}"), 0),
                ignored
            );
        }
        assert_eq!(wheel.key_pressed("key.keyboard.1", 2), ignored);
    }

    #[test]
    fn clicks_pick_the_wedge_under_the_mouse() {
        let wheel = EmoteWheelScreen;
        let center = [VIEW[0] / 2.0, VIEW[1] / 2.0];
        let right = [center[0] + 60.0, center[1]];
        let cheer = EmoteAction::Selected {
            label: "Cheer",
            command: "/emote cheer",
        };
        assert_eq!(wheel.mouse_pressed(right, 0, VIEW), (Flow::Cancel, cheer));
        assert_eq!(
            wheel.mouse_pressed(center, 0, VIEW),
            (Flow::Cancel, EmoteAction::None)
        );
        assert_eq!(
            wheel.mouse_pressed(right, 1, VIEW),
            (Flow::Continue, EmoteAction::None)
        );
    }

    #[test]
    fn the_wheel_highlights_the_hovered_wedge_and_stays_on_screen() {
        for view in [VIEW, SMALL] {
            let center = [view[0] / 2.0, view[1] / 2.0];
            let mut drawn = recorder(view);
            EmoteWheelScreen.draw(&mut drawn, [center[0], center[1] - 60.0]);
            let lit: Vec<_> = drawn.fills.iter().filter(|(_, c)| *c == HOVERED).collect();
            assert!(!lit.is_empty());
            // Wedge 0 is above the center.
            assert!(lit.iter().all(|([_, y, _, _], _)| *y < center[1]));
            for ([x, y, w, h], _) in &drawn.fills {
                assert!(*x >= 0.0 && *y >= 0.0 && x + w <= view[0] && y + h <= view[1]);
            }
            for (label, _) in EMOTES {
                assert!(drawn.texts.iter().any(|t| t == label), "{label}");
            }
        }
    }

    #[test]
    fn ports_are_projected_north_up_and_to_scale_on_screen() {
        for view in [VIEW, SMALL] {
            for port in &PORTS {
                let [x, y] = port_position(port, view);
                assert!(x >= SEA_MARGIN - 0.1 && x <= view[0] - SEA_MARGIN + 0.1);
                assert!(
                    y >= BAR_HEIGHT && y <= view[1] - BAR_HEIGHT,
                    "{}",
                    port.name
                );
            }
            let origin = project(0.0, -3000.0, view);
            let east = project(1000.0, -3000.0, view);
            let south = project(0.0, -2000.0, view);
            assert!(east[0] > origin[0] && south[1] > origin[1]);
            assert!(((east[0] - origin[0]) - (south[1] - origin[1])).abs() < 0.01);
        }
    }

    #[test]
    fn clicks_hit_the_port_under_the_mouse() {
        let map = SeaskipperScreen;
        for view in [VIEW, SMALL] {
            for port in &PORTS {
                let [x, y] = port_position(port, view);
                let waypoint = SeaskipperAction::SetWaypoint {
                    name: port.name,
                    pos: (port.x, port.z),
                };
                assert_eq!(
                    map.mouse_pressed([x + 2.0, y - 2.0], 0, view),
                    (Flow::Cancel, waypoint)
                );
            }
        }
        assert_eq!(port_at([1.0, 1.0], VIEW), None);
        assert_eq!(
            map.mouse_pressed([1.0, 1.0], 0, VIEW),
            (Flow::Cancel, SeaskipperAction::None)
        );
        let nemract = port_position(&PORTS[0], VIEW);
        assert_eq!(
            map.mouse_pressed(nemract, 1, VIEW),
            (Flow::Continue, SeaskipperAction::None)
        );
    }

    #[test]
    fn only_escape_is_taken_by_the_map() {
        assert_eq!(
            SeaskipperScreen.key_pressed("key.keyboard.escape"),
            (Flow::Cancel, SeaskipperAction::Close)
        );
        assert_eq!(
            SeaskipperScreen.key_pressed("key.keyboard.1"),
            (Flow::Continue, SeaskipperAction::None)
        );
    }

    #[test]
    fn the_tooltip_tells_name_distance_and_price() {
        let nemract = &PORTS[0];
        let player = [
            f64::from(nemract.x) + 300.0,
            70.0,
            f64::from(nemract.z) + 400.0,
        ];
        assert_eq!(
            tooltip_lines(nemract, Some(player)),
            ["Nemract", "Distance: 500m", "Ticket: ~4 emeralds (est.)"]
        );
        assert_eq!(tooltip_lines(nemract, None).len(), 2);

        let mut drawn = recorder(VIEW);
        SeaskipperScreen.draw(&mut drawn, port_position(nemract, VIEW), Some(player));
        assert!(drawn.texts.iter().any(|t| t == "Distance: 500m"));
    }

    #[test]
    fn a_far_player_stays_on_the_map() {
        let mut drawn = recorder(SMALL);
        SeaskipperScreen.draw(&mut drawn, [0.0, 0.0], Some([90_000.0, 0.0, -90_000.0]));
        let (rect, _) = drawn.fills.iter().find(|(_, c)| *c == PLAYER).unwrap();
        assert!(rect[0] + rect[2] <= SMALL[0] && rect[1] >= BAR_HEIGHT);
    }
}
