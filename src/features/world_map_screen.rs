//! The fullscreen world map, drawn over Horizon's mod screen of [`MOD_ID`].
//!
//! The camera and the layer filter come from [`crate::core::world_map`]. A screen pixel is a GUI
//! pixel, the map is north up and covers the whole window.

use mod_api::{DrawContext, Flow, ScreenView};

use crate::core::map_tiles::{TileGrid, WorldRect as TileBounds};
use crate::core::territories::{Territory, TerritoryIndex};
use crate::core::waypoints::{Waypoint, WaypointKind, builtin_pois};
use crate::core::world_map::{MapCamera, MapInput, MapLayer, PoiFilter, Viewport};

pub const MOD_ID: &str = "wynntils_horizon";

const LEFT_BUTTON: i32 = 0;
const RIGHT_BUTTON: i32 = 1;

/// Height of the bars at the top and bottom of the screen.
const BAR_HEIGHT: f32 = 14.0;
/// How close the mouse must be to an icon to hover it, in pixels.
const ICON_REACH: f64 = 8.0;
/// Height of a line of text, in pixels.
const LABEL_HEIGHT: f32 = 9.0;
/// Room kept around a label; half of the least gap between two.
const LABEL_PADDING: f32 = 1.0;
/// Side of the grid's tiles at its finest level, in blocks.
const TILE_SIZE: u32 = 256;
const TILE_LEVELS: u8 = 6;

const CANVAS: u32 = 0xF010_141C;
const BAR: u32 = 0xD000_0000;
const GRID: u32 = 0x30FF_FFFF;
const GRID_TEXT: u32 = 0x90FF_FFFF;
const TEXT: u32 = 0xFFFF_FFFF;
const PLAYER: u32 = 0xFF55_FF55;
const OUTLINE: u32 = 0xFF00_0000;
const TERRITORY_FILL_ALPHA: u32 = 0x4000_0000;
const OPAQUE: u32 = 0xFF00_0000;

const LEGEND: &str = "[Drag] Pan  [Scroll] Zoom  [Right-Click] Waypoint  [C] Center  \
                      [T] Territories  [P] POIs  [Esc] Close";

/// What the screen asks its caller to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapAction {
    AddWaypoint { name: String, x: i32, z: i32 },
}

/// The state of the map screen, kept while it is closed.
#[derive(Clone, Debug)]
pub struct WorldMapScreen {
    camera: MapCamera,
    filter: PoiFilter,
    /// The built-in places, cached so that frames do not rebuild them.
    pois: Vec<Waypoint>,
    /// Where the mouse dragging the map was last seen.
    drag_from: Option<[f32; 2]>,
}

impl Default for WorldMapScreen {
    fn default() -> Self {
        Self {
            camera: MapCamera::new(Viewport {
                width: 640.0,
                height: 360.0,
            }),
            filter: PoiFilter::all(),
            pois: builtin_pois(),
            drag_from: None,
        }
    }
}

impl WorldMapScreen {
    /// Readies the map for opening: centered on the player if known, else where it was left.
    pub fn open_at(&mut self, player_pos: Option<[f64; 3]>) {
        self.drag_from = None;
        if let Some([x, _, z]) = player_pos {
            self.camera.jump_to(x, z);
        }
    }

    /// The shown layers; "POIs" are [`MapLayer::Cities`].
    #[allow(dead_code)] // Only tests call it so far.
    pub fn filter_mut(&mut self) -> &mut PoiFilter {
        &mut self.filter
    }

    /// The world `(x, z)` under a screen position.
    pub fn world_at(&self, mouse: [f32; 2], viewport: [f32; 2]) -> (f64, f64) {
        self.camera_for(viewport)
            .screen_to_world(f64::from(mouse[0]), f64::from(mouse[1]))
    }

    pub fn draw(
        &self,
        draw: &mut dyn DrawContext,
        screen: &ScreenView<'_>,
        player_pos: Option<[f64; 3]>,
        player_yaw: Option<f32>,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
    ) {
        let player = player_pos.map(|pos| (pos, player_yaw));
        self.render(draw, screen.mouse, player, waypoints, territories);
    }

    /// [`draw`](Self::draw), from what it reads of the screen.
    fn render(
        &self,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
        player: Option<([f64; 3], Option<f32>)>,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
    ) {
        let size = draw.size();
        let camera = self.camera_for(size);
        draw.fill([0.0, 0.0, size[0], size[1]], CANVAS);
        draw_grid(draw, &camera, size);

        let shows_territories = self.filter.is_shown(MapLayer::Territories);
        if shows_territories {
            // The index lists the smallest first, which goes on top.
            for territory in territories.territories().iter().rev() {
                draw_territory(draw, &camera, size, territory);
            }
        }

        let mouse = [f64::from(mouse[0]), f64::from(mouse[1])];
        let mut hovered: Option<(f64, &Waypoint)> = None;
        let mut labels: Vec<(&Waypoint, [f32; 2])> = Vec::new();
        for waypoint in self.shown_waypoints(waypoints) {
            let (x, y) =
                camera.world_to_screen(f64::from(waypoint.x) + 0.5, f64::from(waypoint.z) + 0.5);
            let distance = (x - mouse[0]).hypot(y - mouse[1]);
            // At the same distance, the one drawn last is on top.
            if distance <= hovered.map_or(ICON_REACH, |(closest, _)| closest) {
                hovered = Some((distance, waypoint));
            }
            let (x, y) = (x as f32, y as f32);
            if x < 0.0 || y < 0.0 || x > size[0] || y > size[1] {
                continue;
            }
            draw.fill([x - 3.0, y - 3.0, 6.0, 6.0], OUTLINE);
            draw.fill([x - 2.0, y - 2.0, 4.0, 4.0], waypoint.color);
            labels.push((waypoint, [x + 5.0, y - 4.0]));
        }
        draw_labels(draw, labels, hovered.map(|(_, waypoint)| waypoint));

        if let Some(([x, _, z], yaw)) = player {
            let (x, y) = camera.world_to_screen(x, z);
            draw_player(draw, [x as f32, y as f32], yaw);
        }

        let (x, z) = camera.screen_to_world(mouse[0], mouse[1]);
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        let mut info = format!("X: {x}  Z: {z}");
        if let Some((_, waypoint)) = hovered {
            info += &format!("  |  {} ({}, {})", waypoint.name, waypoint.x, waypoint.z);
        } else if let Some(territory) = territories.find_at(x, z).filter(|_| shows_territories) {
            info += &format!("  |  {}", territory.name);
            if !territory.guild_name.is_empty() {
                info += &format!(" - {} [{}]", territory.guild_name, territory.guild_prefix);
            }
        }
        draw_bar(draw, 0.0, size[0], &info);
        draw_bar(draw, size[1] - BAR_HEIGHT, size[0], LEGEND);
    }

    /// The left button starts a pan; the right button asks for a waypoint at the place clicked.
    /// Clicks on the bars do neither.
    pub fn mouse_pressed(
        &mut self,
        mouse: [f32; 2],
        button: i32,
        viewport: [f32; 2],
    ) -> (Flow, Option<MapAction>) {
        if button != LEFT_BUTTON && button != RIGHT_BUTTON {
            return (Flow::Continue, None);
        }
        self.set_viewport(viewport);
        if mouse[1] < BAR_HEIGHT || mouse[1] >= viewport[1] - BAR_HEIGHT {
            return (Flow::Cancel, None);
        }
        if button == LEFT_BUTTON {
            self.drag_from = Some(mouse);
            return (Flow::Cancel, None);
        }
        let (x, z) = self.world_at(mouse, viewport);
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        // A new waypoint replaces one of the same name, so the name is made from the place.
        let name = format!("Waypoint {x}, {z}");
        // The new waypoint must be visible.
        self.filter.set(MapLayer::CustomWaypoints, true);
        (Flow::Cancel, Some(MapAction::AddWaypoint { name, x, z }))
    }

    pub fn mouse_dragged(&mut self, mouse: [f32; 2], button: i32, viewport: [f32; 2]) -> Flow {
        let Some(from) = self.drag_from.filter(|_| button == LEFT_BUTTON) else {
            return Flow::Continue;
        };
        self.set_viewport(viewport);
        self.camera
            .drag(f64::from(mouse[0] - from[0]), f64::from(mouse[1] - from[1]));
        self.drag_from = Some(mouse);
        Flow::Cancel
    }

    pub fn mouse_released(&mut self, button: i32) -> Flow {
        if button == LEFT_BUTTON && self.drag_from.take().is_some() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// Zooms by wheel notches, positive in, keeping the place under the mouse there.
    pub fn mouse_scrolled(&mut self, mouse: [f32; 2], delta_y: f64, viewport: [f32; 2]) -> Flow {
        self.set_viewport(viewport);
        self.camera
            .zoom_at(f64::from(mouse[0]), f64::from(mouse[1]), delta_y);
        self.settle();
        Flow::Cancel
    }

    /// `key` is the game's name of the key, such as `key.keyboard.c`. Escape is left to the game,
    /// which closes the screen.
    pub fn key_pressed(&mut self, key: &str, player_pos: Option<[f64; 3]>) -> Flow {
        match key.strip_prefix("key.keyboard.").unwrap_or(key) {
            "c" => {
                if let Some([x, _, z]) = player_pos {
                    self.camera.jump_to(x, z);
                }
            }
            "equal" | "keypad.add" => self.zoom_by(1.0),
            "minus" | "keypad.subtract" => self.zoom_by(-1.0),
            "t" => {
                self.filter.toggle(MapLayer::Territories);
            }
            "p" => {
                self.filter.toggle(MapLayer::Cities);
            }
            _ => return Flow::Continue,
        }
        Flow::Cancel
    }

    fn zoom_by(&mut self, notches: f64) {
        self.camera.zoom_by(notches);
        self.settle();
    }

    /// Finishes the camera's easing at once: the screen is not given frame times to animate with.
    fn settle(&mut self) {
        // Far more frames than a zoom takes, as a bound.
        for _ in 0..100 {
            if !self.camera.is_moving() {
                break;
            }
            self.camera.update(1.0, MapInput::default());
        }
    }

    fn set_viewport(&mut self, [width, height]: [f32; 2]) {
        self.camera.set_viewport(Viewport {
            width: f64::from(width),
            height: f64::from(height),
        });
    }

    /// The camera resized to the window, which may have changed since the last input.
    fn camera_for(&self, [width, height]: [f32; 2]) -> MapCamera {
        let mut camera = self.camera.clone();
        camera.set_viewport(Viewport {
            width: f64::from(width),
            height: f64::from(height),
        });
        camera
    }

    /// The built-in places and then `waypoints`, as far as their layers are shown.
    fn shown_waypoints<'a>(
        &'a self,
        waypoints: &'a [Waypoint],
    ) -> impl Iterator<Item = &'a Waypoint> {
        let pois = self.filter.is_shown(MapLayer::Cities);
        let custom = self.filter.is_shown(MapLayer::CustomWaypoints);
        self.pois.iter().filter(move |_| pois).chain(
            waypoints
                .iter()
                // Built-in places the caller passes too are already listed.
                .filter(move |wp| custom && wp.enabled && wp.kind != WaypointKind::Poi),
        )
    }
}

/// Writes the markers' names, leaving out those that would cover one already written. The hovered
/// marker goes first, then the player's waypoints, then the built-in places.
fn draw_labels(
    draw: &mut dyn DrawContext,
    mut labels: Vec<(&Waypoint, [f32; 2])>,
    hovered: Option<&Waypoint>,
) {
    labels.sort_by_key(|&(waypoint, _)| {
        if hovered.is_some_and(|hovered| std::ptr::eq(hovered, waypoint)) {
            0
        } else if waypoint.kind != WaypointKind::Poi {
            1
        } else {
            2
        }
    });
    let mut placed: Vec<[f32; 4]> = Vec::new();
    for (waypoint, [x, y]) in labels {
        let rect = [
            x - LABEL_PADDING,
            y - LABEL_PADDING,
            draw.text_width(&waypoint.name) + 2.0 * LABEL_PADDING,
            LABEL_HEIGHT + 2.0 * LABEL_PADDING,
        ];
        if placed.iter().any(|&other| overlaps(rect, other)) {
            continue;
        }
        placed.push(rect);
        draw.text(&waypoint.name, [x, y], waypoint.color, true);
    }
}

/// Whether two `[x, y, width, height]` rectangles share any area.
fn overlaps([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

/// Lines along the edges of the map tiles of the level that suits the zoom.
fn draw_grid(draw: &mut dyn DrawContext, camera: &MapCamera, size: [f32; 2]) {
    let Some(grid) = TileGrid::new(TILE_SIZE, TILE_LEVELS, TileBounds::WORLD) else {
        return;
    };
    let span = f64::from(grid.tile_span(grid.level_for_scale(camera.zoom())));
    let (left, top) = camera.screen_to_world(0.0, 0.0);
    let (right, bottom) = camera.screen_to_world(f64::from(size[0]), f64::from(size[1]));
    let lines = |from: f64, to: f64| {
        ((from / span).ceil() as i64..=(to / span).floor() as i64).map(move |n| n as f64 * span)
    };
    for x in lines(left, right) {
        let at = camera.world_to_screen(x, top).0 as f32;
        draw.fill([at, 0.0, 1.0, size[1]], GRID);
        draw.text(
            &format!("{x}"),
            [at + 2.0, BAR_HEIGHT + 2.0],
            GRID_TEXT,
            false,
        );
    }
    for z in lines(top, bottom) {
        let at = camera.world_to_screen(left, z).1 as f32;
        draw.fill([0.0, at, size[0], 1.0], GRID);
        draw.text(&format!("{z}"), [2.0, at + 2.0], GRID_TEXT, false);
    }
}

fn draw_territory(
    draw: &mut dyn DrawContext,
    camera: &MapCamera,
    size: [f32; 2],
    territory: &Territory,
) {
    let corner = |x: i32, z: i32| camera.world_to_screen(f64::from(x), f64::from(z));
    let (left, top) = corner(
        territory.start_x.min(territory.end_x),
        territory.start_z.min(territory.end_z),
    );
    // The far corner's block is part of the territory.
    let (right, bottom) = corner(
        territory.start_x.max(territory.end_x).saturating_add(1),
        territory.start_z.max(territory.end_z).saturating_add(1),
    );
    let [left, top, right, bottom] = [left as f32, top as f32, right as f32, bottom as f32];
    let (width, height) = (right - left, bottom - top);
    if right <= 0.0 || bottom <= 0.0 || left >= size[0] || top >= size[1] {
        return;
    }

    let color = territory.color_rgb & 0x00FF_FFFF;
    fill_on_screen(
        draw,
        size,
        [left, top, width, height],
        color | TERRITORY_FILL_ALPHA,
    );
    for edge in [
        [left, top, width, 1.0],
        [left, bottom - 1.0, width, 1.0],
        [left, top, 1.0, height],
        [right - 1.0, top, 1.0, height],
    ] {
        fill_on_screen(draw, size, edge, color | OPAQUE);
    }

    // Named in the middle of its visible part, if the name fits there.
    let (left, top) = (left.max(0.0), top.max(0.0));
    let (width, height) = (right.min(size[0]) - left, bottom.min(size[1]) - top);
    let label = if territory.guild_prefix.is_empty() {
        territory.name.clone()
    } else {
        format!("{} [{}]", territory.name, territory.guild_prefix)
    };
    let text_width = draw.text_width(&label);
    if width >= text_width + 4.0 && height >= 10.0 {
        let at = [
            left + (width - text_width) / 2.0,
            top + (height - 8.0) / 2.0,
        ];
        draw.text(&label, at, TEXT, true);
    }
}

/// Fills the part of `rect` that is on a screen of `size`.
fn fill_on_screen(draw: &mut dyn DrawContext, size: [f32; 2], rect: [f32; 4], argb: u32) {
    let [x, y, width, height] = rect;
    let (left, top) = (x.max(0.0), y.max(0.0));
    let (right, bottom) = ((x + width).min(size[0]), (y + height).min(size[1]));
    if right > left && bottom > top {
        draw.fill([left, top, right - left, bottom - top], argb);
    }
}

/// A square, with dots toward where the player looks.
fn draw_player(draw: &mut dyn DrawContext, [x, y]: [f32; 2], yaw: Option<f32>) {
    draw.fill([x - 4.0, y - 4.0, 8.0, 8.0], OUTLINE);
    draw.fill([x - 3.0, y - 3.0, 6.0, 6.0], PLAYER);
    if let Some(yaw) = yaw {
        // Minecraft's yaw 0 is south, down the map, and 90 is west.
        let (sin, cos) = yaw.to_radians().sin_cos();
        for distance in [6.0, 8.0, 10.0] {
            let dot = [x - sin * distance - 1.0, y + cos * distance - 1.0];
            draw.fill([dot[0], dot[1], 2.0, 2.0], PLAYER);
        }
    }
}

/// A bar across the screen with a line of text, shrunk if the window is too narrow for it.
fn draw_bar(draw: &mut dyn DrawContext, y: f32, width: f32, text: &str) {
    draw.fill([0.0, y, width, BAR_HEIGHT], BAR);
    let scale = ((width - 8.0) / draw.text_width(text)).clamp(0.0, 1.0);
    draw.text_scaled(text, [4.0, y + 3.0], TEXT, true, scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f32; 2] = [800.0, 600.0];
    const MIDDLE: [f32; 2] = [400.0, 300.0];
    const PLAYER_POS: [f64; 3] = [-800.0, 70.0, -1600.0];

    /// Keeps what was drawn; every character is 6 pixels wide.
    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<String>,
    }

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            VIEW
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

    impl Recorder {
        fn has(&self, part: &str) -> bool {
            self.texts.iter().any(|text| text.contains(part))
        }
    }

    fn opened() -> WorldMapScreen {
        let mut map = WorldMapScreen::default();
        map.open_at(Some(PLAYER_POS));
        map
    }

    fn assert_near(a: (f64, f64), b: (f64, f64)) {
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.01, "{a:?} != {b:?}");
    }

    fn middle(map: &WorldMapScreen) -> (f64, f64) {
        map.world_at(MIDDLE, VIEW)
    }

    fn drawn(map: &WorldMapScreen, mouse: [f32; 2], waypoints: &[Waypoint]) -> Recorder {
        let territories = TerritoryIndex::new(vec![Territory {
            name: "Ragni Plains".into(),
            guild_name: "Testers".into(),
            guild_prefix: "TST".into(),
            color_rgb: 0x12_3456,
            start_x: -650,
            start_z: -1500,
            end_x: -950,
            end_z: -1700,
            acquired_iso: String::new(),
        }]);
        let mut recorder = Recorder::default();
        let player = Some((PLAYER_POS, Some(0.0)));
        map.render(&mut recorder, mouse, player, waypoints, &territories);
        recorder
    }

    #[test]
    fn opening_centers_on_the_player_or_stays() {
        let mut map = opened();
        assert_near(middle(&map), (-800.0, -1600.0));
        map.open_at(None);
        assert_near(middle(&map), (-800.0, -1600.0));
    }

    #[test]
    fn screen_and_world_positions_round_trip() {
        let map = opened();
        let at = [123.0, 456.0];
        let (x, z) = map.world_at(at, VIEW);
        let (sx, sy) = map.camera_for(VIEW).world_to_screen(x, z);
        assert_near((sx, sy), (123.0, 456.0));
    }

    #[test]
    fn a_left_drag_pans_until_released() {
        let mut map = opened();
        let held = map.world_at(MIDDLE, VIEW);
        assert_eq!(map.mouse_pressed(MIDDLE, 0, VIEW), (Flow::Cancel, None));
        assert_eq!(map.mouse_dragged([420.0, 290.0], 0, VIEW), Flow::Cancel);
        assert_eq!(map.mouse_dragged([450.0, 280.0], 0, VIEW), Flow::Cancel);
        assert_near(map.world_at([450.0, 280.0], VIEW), held);
        assert_eq!(map.mouse_released(1), Flow::Continue);
        assert_eq!(map.mouse_released(0), Flow::Cancel);
        let after = middle(&map);
        assert_eq!(map.mouse_dragged(MIDDLE, 0, VIEW), Flow::Continue);
        assert_eq!(middle(&map), after);
    }

    #[test]
    fn a_right_click_asks_for_a_waypoint_there() {
        let mut map = opened();
        // Half a pixel per block, from a center at (-800, -1600).
        let (flow, action) = map.mouse_pressed([450.0, 290.0], 1, VIEW);
        assert_eq!(flow, Flow::Cancel);
        let expected = MapAction::AddWaypoint {
            name: "Waypoint -700, -1620".into(),
            x: -700,
            z: -1620,
        };
        assert_eq!(action, Some(expected));
        assert_eq!(map.mouse_dragged(MIDDLE, 1, VIEW), Flow::Continue);
    }

    #[test]
    fn bars_and_other_buttons_do_nothing() {
        let mut map = opened();
        for button in [0, 1] {
            assert_eq!(map.mouse_pressed([400.0, 5.0], button, VIEW).1, None);
            assert_eq!(map.mouse_pressed([400.0, 595.0], button, VIEW).1, None);
        }
        assert_eq!(map.drag_from, None);
        assert_eq!(map.mouse_pressed(MIDDLE, 2, VIEW), (Flow::Continue, None));
    }

    #[test]
    fn scrolling_zooms_around_the_mouse() {
        let mut map = opened();
        let at = [500.0, 200.0];
        let held = map.world_at(at, VIEW);
        assert_eq!(map.mouse_scrolled(at, 2.0, VIEW), Flow::Cancel);
        assert_eq!(map.camera.zoom(), 0.5 * 1.25 * 1.25);
        assert_near(map.world_at(at, VIEW), held);
        map.mouse_scrolled(at, -2.0, VIEW);
        assert!((map.camera.zoom() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn keys_zoom_center_and_toggle_layers() {
        let mut map = opened();
        for (key, zoom) in [
            ("key.keyboard.equal", 0.625),
            ("key.keyboard.minus", 0.5),
            ("key.keyboard.keypad.add", 0.625),
            ("key.keyboard.keypad.subtract", 0.5),
        ] {
            assert_eq!(map.key_pressed(key, None), Flow::Cancel);
            assert!((map.camera.zoom() - zoom).abs() < 1e-9, "{key}");
        }
        for (key, layer) in [
            ("key.keyboard.t", MapLayer::Territories),
            ("key.keyboard.p", MapLayer::Cities),
        ] {
            assert_eq!(map.key_pressed(key, None), Flow::Cancel);
            assert!(!map.filter.is_shown(layer));
            map.key_pressed(key, None);
            assert!(map.filter.is_shown(layer));
        }
        let elsewhere = Some([100.0, 0.0, -900.0]);
        assert_eq!(map.key_pressed("key.keyboard.c", elsewhere), Flow::Cancel);
        assert_near(middle(&map), (100.0, -900.0));
        for key in ["key.keyboard.escape", "key.keyboard.q"] {
            assert_eq!(map.key_pressed(key, None), Flow::Continue);
        }
    }

    #[test]
    fn draws_the_layers_and_what_is_hovered() {
        let mut map = opened();
        let waypoints = [Waypoint::new("Home", -790, 70, -1590, WaypointKind::Custom)];
        let empty = [400.0, 320.0];
        let frame = drawn(&map, empty, &waypoints);
        for part in ["Home", "Ragni", "Ragni Plains [TST]", "[Esc] Close"] {
            assert!(frame.has(part), "{part}");
        }
        assert!(frame.has("X: -800  Z: -1560  |  Ragni Plains - Testers [TST]"));
        assert!(frame.fills.iter().any(|fill| fill.1 == 0x4012_3456));
        // The waypoint is 5 pixels right of and below the middle.
        let frame = drawn(&map, [405.0, 305.0], &waypoints);
        assert!(frame.has("|  Home (-790, -1590)"));

        map.key_pressed("key.keyboard.t", None);
        map.key_pressed("key.keyboard.p", None);
        let frame = drawn(&map, MIDDLE, &waypoints);
        assert!(frame.has("Home"));
        assert!(!frame.has("Ragni"));
    }

    #[test]
    fn overlapping_labels_are_left_out() {
        let mut map = opened();
        map.key_pressed("key.keyboard.p", None);
        let at = |name: &str, x, z| Waypoint::new(name, x, 70, z, WaypointKind::Custom);
        // Half a pixel per block: the first two are 2 pixels apart, the third far off.
        let waypoints = [
            at("First", -700, -1600),
            at("Second", -696, -1600),
            at("Distant", -900, -1500),
        ];
        let frame = drawn(&map, [20.0, 100.0], &waypoints);
        assert!(frame.has("First"));
        assert!(!frame.has("Second"));
        assert!(frame.has("Distant"));
        // Each still has its marker.
        let markers = frame.fills.iter().filter(|fill| fill.0[2] == 4.0).count();
        assert_eq!(markers, waypoints.len());
        // The hovered one is named before the others.
        let frame = drawn(&map, [452.0, 300.0], &waypoints);
        assert!(frame.texts.iter().any(|text| text == "Second"));
        assert!(!frame.texts.iter().any(|text| text == "First"));
    }

    #[test]
    fn waypoints_are_named_before_built_in_places() {
        let map = opened();
        let poi = &map.pois[0];
        let own = [Waypoint::new("Own", poi.x, 70, poi.z, WaypointKind::Custom)];
        let mut at_poi = map.clone();
        at_poi.open_at(Some([f64::from(poi.x), 70.0, f64::from(poi.z)]));
        let frame = drawn(&at_poi, [20.0, 100.0], &own);
        assert!(frame.texts.iter().any(|text| text == "Own"));
        assert!(!frame.texts.contains(&poi.name));
    }
}
