//! The fullscreen world map, drawn over Horizon's mod screen of [`MOD_ID`].
//!
//! The camera and the layer filter come from [`crate::core::world_map`]. A screen pixel is a GUI
//! pixel, the map is north up and covers the whole window.

use std::cell::{Cell, RefCell};

use mod_api::{DrawContext, Flow, ScreenView};

use crate::core::map_tiles::{Camera, ScreenRect, TileGrid, WorldRect as TileBounds};
use crate::core::search::SearchBox;
use crate::core::territories::{Territory, TerritoryIndex};
use crate::core::waypoints::{Waypoint, WaypointKind, builtin_pois};
use crate::core::world_map::{MapCamera, MapInput, MapLayer, PoiFilter, Viewport};
use crate::features::map_tile_loader::MapTileLoader;

pub const MOD_ID: &str = "wynntils_horizon";
/// The key that opens the map.
pub const MAP_KEY: &str = "key.keyboard.m";

/// GLFW's modifier bits.
const CONTROL: u32 = 2;
const ALT: u32 = 4;

/// GUI pixels the map moves by for one step of a gamepad.
const PAD_STEP: f64 = 24.0;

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

const HIGHLIGHT: u32 = 0xFFFF_D700;
const DIMMED: u32 = 0xFF80_8080;

const LEGEND: &str = "[Drag] Pan  [Scroll] Zoom  [Right-Click] Waypoint  [/] Search  [C] Center  \
                      [T] Territories  [P] POIs  [Esc] Close";

/// The top of the row holding the search box and the buttons.
const TOOLBAR_TOP: f32 = BAR_HEIGHT + 2.0;
const TOOL_HEIGHT: f32 = 14.0;
const SEARCH_RECT: [f32; 4] = [4.0, TOOLBAR_TOP, 180.0, TOOL_HEIGHT];
const BUTTON_WIDTH: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    ZoomIn,
    ZoomOut,
    Center,
    Territories,
    Pois,
}

impl Button {
    const ALL: [Self; 5] = [
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Center,
        Self::Territories,
        Self::Pois,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::ZoomIn => "+",
            Self::ZoomOut => "-",
            Self::Center => "C",
            Self::Territories => "T",
            Self::Pois => "P",
        }
    }

    /// In a row right of the search box, in the order of [`Self::ALL`].
    fn rect(self) -> [f32; 4] {
        let left = SEARCH_RECT[0] + SEARCH_RECT[2] + 4.0;
        let x = left + f32::from(self as u8) * (BUTTON_WIDTH + 2.0);
        [x, TOOLBAR_TOP, BUTTON_WIDTH, TOOL_HEIGHT]
    }
}

/// What the search box holds, read for what it asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Search<'a> {
    /// Nothing: everything is shown as usual.
    Off,
    /// A place to jump to.
    Coords(i32, i32),
    /// Part of a name.
    Name(&'a str),
}

impl<'a> Search<'a> {
    fn parse(text: &'a str) -> Self {
        let text = text.trim();
        if text.is_empty() {
            return Self::Off;
        }
        let mut parts = text
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(str::parse::<i32>);
        match (parts.next(), parts.next(), parts.next()) {
            (Some(Ok(x)), Some(Ok(z)), None) => Self::Coords(x, z),
            _ => Self::Name(text),
        }
    }
}

/// How well `name` matches, ignoring ASCII case; the lower the better. 0 is the whole name, 1 its
/// start and 2 any other part of it.
fn match_quality(name: &str, needle: &str) -> Option<u8> {
    let (name, needle) = (name.as_bytes(), needle.as_bytes());
    if needle.is_empty() {
        return None;
    }
    let at = name
        .windows(needle.len())
        .position(|part| part.eq_ignore_ascii_case(needle))?;
    Some(match at {
        0 if name.len() == needle.len() => 0,
        0 => 1,
        _ => 2,
    })
}

/// Like [`match_quality`], with any match of the owning guild's name or tag after those of the
/// territory's own name.
fn territory_quality(territory: &Territory, needle: &str) -> Option<u8> {
    match_quality(&territory.name, needle).or_else(|| {
        [&territory.guild_name, &territory.guild_prefix]
            .into_iter()
            .filter_map(|name| match_quality(name, needle))
            .min()
            .map(|quality| quality + 3)
    })
}

/// What could be searched when last drawn, for the Enter key, which is given none of it.
#[derive(Clone, Debug)]
struct Snapshot {
    waypoints: Vec<Waypoint>,
    territories: TerritoryIndex,
}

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
    search: SearchBox,
    /// The player's `(x, z)` when last heard of, for the center button.
    player: Cell<Option<(f64, f64)>>,
    /// The key that focused the search box also types a character, which is not wanted. It
    /// arrives before the next frame.
    swallow_char: Cell<bool>,
    snapshot: RefCell<Option<Snapshot>>,
    /// Whether a gamepad moves the map, whose middle is then marked as where it points.
    crosshair: bool,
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
            search: SearchBox::default(),
            player: Cell::new(None),
            swallow_char: Cell::new(false),
            snapshot: RefCell::new(None),
            crosshair: false,
        }
    }
}

impl WorldMapScreen {
    /// Readies the map for opening: centered on the player if known, else where it was left.
    pub fn open_at(&mut self, player_pos: Option<[f64; 3]>) {
        self.drag_from = None;
        self.crosshair = false;
        self.clear_search();
        self.player.set(player_pos.map(|[x, _, z]| (x, z)));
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

    /// What the map shows in a window of that size, as the tile loader takes it.
    pub fn tile_view(&self, viewport: [f32; 2]) -> (Camera, ScreenRect) {
        let camera = self.camera_for(viewport);
        let Viewport { width, height } = camera.viewport();
        (
            Camera::new(camera.center_x(), camera.center_z(), camera.zoom()),
            ScreenRect::new(0.0, 0.0, width, height),
        )
    }

    /// Draws the map over the loaded `tiles`. `player` is their position, and their yaw if known.
    pub fn draw(
        &self,
        draw: &mut dyn DrawContext,
        screen: &ScreenView<'_>,
        player: Option<([f64; 3], Option<f32>)>,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
        tiles: &mut MapTileLoader,
    ) {
        self.render(draw, screen.mouse, player, waypoints, territories, tiles);
    }

    /// [`draw`](Self::draw), from what it reads of the screen.
    fn render(
        &self,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
        player: Option<([f64; 3], Option<f32>)>,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
        tiles: &mut MapTileLoader,
    ) {
        let size = draw.size();
        let camera = self.camera_for(size);
        self.swallow_char.set(false);
        if let Some(([x, _, z], _)) = player {
            self.player.set(Some((x, z)));
        }
        let search = Search::parse(self.search.text());
        let needle = match search {
            Search::Name(needle) => Some(needle),
            _ => None,
        };
        if self.search.is_focused() || needle.is_some() {
            self.take_snapshot(waypoints, territories);
        }
        draw.fill([0.0, 0.0, size[0], size[1]], CANVAS);
        let (tile_camera, area) = self.tile_view(size);
        tiles.draw_tiles(draw, &tile_camera, area);
        draw_grid(draw, &camera, size);

        let shows_territories = self.filter.is_shown(MapLayer::Territories);
        // The labels that waypoints' names must not cover.
        let mut placed: Vec<[f32; 4]> = Vec::new();
        let mut matched: Vec<&Territory> = Vec::new();
        // The index lists the smallest first, which goes on top.
        for territory in territories.territories().iter().rev() {
            if needle.is_some_and(|needle| territory_quality(territory, needle).is_some()) {
                matched.push(territory);
            } else if shows_territories {
                let style = if needle.is_some() {
                    TerritoryStyle::Dimmed
                } else {
                    TerritoryStyle::Normal
                };
                draw_territory(draw, &camera, size, territory, style, &mut placed);
            }
        }
        // Over the others, and the smallest named first.
        for territory in matched.iter() {
            let style = TerritoryStyle::Matched;
            draw_territory(draw, &camera, size, territory, style, &mut placed);
        }

        let on_controls = over_controls(mouse, size);
        let mouse_at = mouse;
        let mouse = [f64::from(mouse[0]), f64::from(mouse[1])];
        let mut hovered: Option<(f64, &Waypoint)> = None;
        let mut labels: Vec<(&Waypoint, [f32; 2])> = Vec::new();
        for waypoint in self.shown_waypoints(waypoints) {
            let (x, y) =
                camera.world_to_screen(f64::from(waypoint.x) + 0.5, f64::from(waypoint.z) + 0.5);
            let distance = (x - mouse[0]).hypot(y - mouse[1]);
            // At the same distance, the one drawn last is on top.
            if !on_controls && distance <= hovered.map_or(ICON_REACH, |(closest, _)| closest) {
                hovered = Some((distance, waypoint));
            }
            let (x, y) = (x as f32, y as f32);
            if x < 0.0 || y < 0.0 || x > size[0] || y > size[1] {
                continue;
            }
            if needle.is_some() {
                draw.fill([x - 5.0, y - 5.0, 10.0, 10.0], HIGHLIGHT);
            }
            draw.fill([x - 3.0, y - 3.0, 6.0, 6.0], OUTLINE);
            draw.fill([x - 2.0, y - 2.0, 4.0, 4.0], waypoint.color);
            labels.push((waypoint, [x + 5.0, y - 4.0]));
        }
        let hovered = hovered.map(|(_, waypoint)| waypoint);
        draw_labels(draw, labels, hovered, needle.is_some(), placed);

        if let Some(([x, _, z], yaw)) = player {
            let (x, y) = camera.world_to_screen(x, z);
            draw_player(draw, [x as f32, y as f32], yaw);
        }
        if self.crosshair {
            let [x, y] = size.map(|length| (length / 2.0).floor());
            draw.fill([x - 5.0, y, 11.0, 1.0], HIGHLIGHT);
            draw.fill([x, y - 5.0, 1.0, 11.0], HIGHLIGHT);
        }

        let (x, z) = camera.screen_to_world(mouse[0], mouse[1]);
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        let mut info = format!("X: {x}  Z: {z}");
        let mut panel: Vec<String> = Vec::new();
        if let Some(waypoint) = hovered {
            info += &format!("  |  {} ({}, {})", waypoint.name, waypoint.x, waypoint.z);
            panel.push(waypoint.name.clone());
            panel.push(format!("X: {}, Z: {}", waypoint.x, waypoint.z));
            if let Some(([px, _, pz], _)) = player {
                let distance = waypoint.horizontal_distance_to(px, pz);
                panel.push(format!("Distance: {}", Waypoint::format_distance(distance)));
            }
        } else if let Some(territory) = territories.find_at(x, z).filter(|territory| {
            shows_territories
                || needle.is_some_and(|needle| territory_quality(territory, needle).is_some())
        }) {
            info += &format!("  |  {}", territory.name);
            panel.push(territory.name.clone());
            if territory.guild_name.is_empty() {
                panel.push("Unclaimed".to_owned());
            } else {
                let guild = format!("{} [{}]", territory.guild_name, territory.guild_prefix);
                info += &format!(" - {guild}");
                panel.push(guild);
            }
        }
        draw_bar(draw, 0.0, size[0], &info);
        draw_bar(draw, size[1] - BAR_HEIGHT, size[0], LEGEND);
        self.draw_toolbar(draw);
        if !on_controls {
            draw_panel(draw, size, mouse_at, &panel);
        }
    }

    fn draw_toolbar(&self, draw: &mut dyn DrawContext) {
        let [x, y, width, height] = SEARCH_RECT;
        let focused = self.search.is_focused();
        let border = if focused { HIGHLIGHT } else { DIMMED };
        draw.fill([x - 1.0, y - 1.0, width + 2.0, height + 2.0], border);
        draw.fill(SEARCH_RECT, OUTLINE);
        let text = self.search.text();
        // The end of a long text is what shows, where it is typed.
        let mut shown = text;
        while draw.text_width(shown) > width - 8.0 {
            let mut chars = shown.chars();
            chars.next();
            shown = chars.as_str();
        }
        if text.is_empty() && !focused {
            draw.text("Search name or x, z", [x + 3.0, y + 3.0], DIMMED, false);
        } else {
            draw.text(shown, [x + 3.0, y + 3.0], TEXT, false);
        }
        if focused {
            let before: String = text.chars().take(self.search.cursor()).collect();
            let hidden = draw.text_width(text) - draw.text_width(shown);
            let caret = (draw.text_width(&before) - hidden).max(0.0);
            draw.fill([x + 3.0 + caret, y + 2.0, 1.0, height - 4.0], TEXT);
        }

        for button in Button::ALL {
            let [x, y, width, height] = button.rect();
            let on = match button {
                Button::Territories => self.filter.is_shown(MapLayer::Territories),
                Button::Pois => self.filter.is_shown(MapLayer::Cities),
                _ => true,
            };
            draw.fill([x, y, width, height], BAR);
            let label = button.label();
            let at = [x + (width - draw.text_width(label)) / 2.0, y + 3.0];
            draw.text(label, at, if on { TEXT } else { DIMMED }, true);
        }
    }

    /// Jumps to what the search box asks for: the coordinates typed, or else the best match among
    /// the built-in places, `waypoints` and `territories`. `false` if there is nothing to jump to.
    pub fn search_jump(&mut self, waypoints: &[Waypoint], territories: &TerritoryIndex) -> bool {
        let target = match Search::parse(self.search.text()) {
            Search::Off => None,
            Search::Coords(x, z) => Some((f64::from(x), f64::from(z))),
            Search::Name(needle) => self.best_match(needle, waypoints, territories),
        };
        let Some((x, z)) = target else {
            return false;
        };
        self.drag_from = None;
        self.camera.jump_to(x, z);
        true
    }

    /// The place of the best match. Among equally good ones, the player's waypoints come before
    /// the built-in places, then territories; then the shortest name.
    fn best_match(
        &self,
        needle: &str,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
    ) -> Option<(f64, f64)> {
        let places = self
            .pois
            .iter()
            .chain(waypoints.iter().filter(|wp| is_own(wp)))
            .filter_map(|wp| {
                let quality = match_quality(&wp.name, needle)?;
                let order = u8::from(wp.kind == WaypointKind::Poi);
                let rank = (quality, order, wp.name.len(), wp.name.as_str());
                Some((rank, (f64::from(wp.x), f64::from(wp.z))))
            });
        let middle = |a: i32, b: i32| (f64::from(a) + f64::from(b)) / 2.0;
        let areas = territories.territories().iter().filter_map(|territory| {
            let quality = territory_quality(territory, needle)?;
            let name = territory.name.as_str();
            let at = (
                middle(territory.start_x, territory.end_x),
                middle(territory.start_z, territory.end_z),
            );
            Some(((quality, 2, name.len(), name), at))
        });
        places
            .chain(areas)
            .min_by(|(a, _), (b, _)| a.cmp(b))
            .map(|(_, at)| at)
    }

    /// Keeps a copy of what can be searched, made again only when it has changed.
    fn take_snapshot(&self, waypoints: &[Waypoint], territories: &TerritoryIndex) {
        let mut snapshot = self.snapshot.borrow_mut();
        let current = snapshot.as_ref().is_some_and(|old| {
            old.waypoints == waypoints
                && old.territories.territories().len() == territories.territories().len()
        });
        if !current {
            *snapshot = Some(Snapshot {
                waypoints: waypoints.to_vec(),
                territories: territories.clone(),
            });
        }
    }

    fn clear_search(&mut self) {
        self.search.clear();
        self.search.unfocus();
        self.swallow_char.set(false);
        *self.snapshot.get_mut() = None;
    }

    /// Types into the search box if it is focused; `/` focuses it.
    pub fn char_typed(&mut self, c: char) -> Flow {
        if self.swallow_char.replace(false) {
            return Flow::Cancel;
        }
        if self.search.is_focused() {
            self.search.insert_char(c);
        } else if c == '/' {
            self.search.focus();
        } else {
            return Flow::Continue;
        }
        Flow::Cancel
    }

    /// The left button starts a pan; the right button asks for a waypoint at the place clicked.
    /// Clicks on the bars do neither; those on the search box and the buttons work them.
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
        if button == LEFT_BUTTON && contains(SEARCH_RECT, mouse) {
            self.search.focus();
            return (Flow::Cancel, None);
        }
        if let Some(tool) = Button::ALL.into_iter().find(|b| contains(b.rect(), mouse)) {
            if button == LEFT_BUTTON {
                self.press(tool);
            }
            return (Flow::Cancel, None);
        }
        if over_controls(mouse, viewport) {
            return (Flow::Cancel, None);
        }
        // A click on the map leaves the search box, keeping its text.
        self.search.unfocus();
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

    /// Moves the view by gamepad steps, positive right and down.
    pub fn pad_move(&mut self, x: f32, y: f32) -> Flow {
        self.crosshair = true;
        self.camera
            .drag(-f64::from(x) * PAD_STEP, -f64::from(y) * PAD_STEP);
        Flow::Cancel
    }

    /// Asks for a waypoint under the crosshair, or only shows it if it wasn't yet.
    pub fn pad_confirm(&mut self, viewport: [f32; 2]) -> (Flow, Option<MapAction>) {
        if !std::mem::replace(&mut self.crosshair, true) {
            return (Flow::Cancel, None);
        }
        let middle = viewport.map(|length| length / 2.0);
        self.mouse_pressed(middle, RIGHT_BUTTON, viewport)
    }

    /// Zooms by wheel notches, positive in, keeping the place under the mouse there.
    pub fn mouse_scrolled(&mut self, mouse: [f32; 2], delta_y: f64, viewport: [f32; 2]) -> Flow {
        self.set_viewport(viewport);
        self.camera
            .zoom_at(f64::from(mouse[0]), f64::from(mouse[1]), delta_y);
        self.settle();
        Flow::Cancel
    }

    /// [`key_pressed_with_data`](Self::key_pressed_with_data) without modifiers or places.
    ///
    /// `key` is the game's name of the key, such as `key.keyboard.c`. Escape first clears the
    /// search; without one it is left to the game, which closes the screen.
    ///
    /// Without the modifiers, `F` alone focuses the search as Ctrl+F does. Enter searches what
    /// was last drawn.
    #[cfg(test)]
    fn key_pressed(&mut self, key: &str, player_pos: Option<[f64; 3]>) -> Flow {
        self.handle_key(key, None, player_pos, None)
    }

    /// The same, knowing GLFW's `modifiers` and what Enter can jump to.
    pub fn key_pressed_with_data(
        &mut self,
        key: &str,
        modifiers: u32,
        player_pos: Option<[f64; 3]>,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
    ) -> Flow {
        let data = Some((waypoints, territories));
        self.handle_key(key, Some(modifiers), player_pos, data)
    }

    fn handle_key(
        &mut self,
        key: &str,
        modifiers: Option<u32>,
        player_pos: Option<[f64; 3]>,
        data: Option<(&[Waypoint], &TerritoryIndex)>,
    ) -> Flow {
        let key = key.strip_prefix("key.keyboard.").unwrap_or(key);
        if let Some([x, _, z]) = player_pos {
            self.player.set(Some((x, z)));
        }
        if key == "escape" {
            if !self.search.is_focused() && self.search.text().is_empty() {
                return Flow::Continue;
            }
            self.clear_search();
            return Flow::Cancel;
        }
        // AltGr is Control and Alt on some systems, and types characters.
        let control = modifiers.is_some_and(|m| m & (CONTROL | ALT) == CONTROL);
        if self.search.is_focused() {
            self.swallow_char.set(false);
            self.edit_search(key, control, data);
            // No other key may reach the game, which could close the screen.
            return Flow::Cancel;
        }
        match key {
            "f" if control => self.search.focus(),
            "f" if modifiers.is_none() => {
                self.search.focus();
                self.swallow_char.set(true);
            }
            "slash" => {
                self.search.focus();
                self.swallow_char.set(true);
            }
            "enter" | "keypad.enter" if !self.search.text().is_empty() => self.submit(data),
            "c" => self.press(Button::Center),
            "equal" | "keypad.add" => self.press(Button::ZoomIn),
            "minus" | "keypad.subtract" => self.press(Button::ZoomOut),
            "t" => self.press(Button::Territories),
            "p" => self.press(Button::Pois),
            _ => return Flow::Continue,
        }
        Flow::Cancel
    }

    fn edit_search(
        &mut self,
        key: &str,
        control: bool,
        data: Option<(&[Waypoint], &TerritoryIndex)>,
    ) {
        let input = &mut self.search;
        match key {
            "enter" | "keypad.enter" => self.submit(data),
            "backspace" if control => input.backspace_word(),
            "backspace" => input.backspace(),
            "delete" => input.delete(),
            "left" => input.move_left(),
            "right" => input.move_right(),
            "home" => input.move_home(),
            "end" => input.move_end(),
            "a" if control => input.select_all(),
            "u" if control => input.clear(),
            _ => {}
        }
    }

    /// Jumps as the search box asks, and leaves it if that worked.
    fn submit(&mut self, data: Option<(&[Waypoint], &TerritoryIndex)>) {
        let found = if let Some((waypoints, territories)) = data {
            self.search_jump(waypoints, territories)
        } else if let Some(snapshot) = self.snapshot.get_mut().take() {
            let found = self.search_jump(&snapshot.waypoints, &snapshot.territories);
            *self.snapshot.get_mut() = Some(snapshot);
            found
        } else {
            self.search_jump(&[], &TerritoryIndex::default())
        };
        if found {
            self.search.unfocus();
        }
    }

    fn press(&mut self, button: Button) {
        match button {
            Button::ZoomIn => self.zoom_by(1.0),
            Button::ZoomOut => self.zoom_by(-1.0),
            Button::Center => {
                if let Some((x, z)) = self.player.get() {
                    self.camera.jump_to(x, z);
                }
            }
            Button::Territories => {
                self.filter.toggle(MapLayer::Territories);
            }
            Button::Pois => {
                self.filter.toggle(MapLayer::Cities);
            }
        }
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

    /// The built-in places and then `waypoints`, as far as their layers are shown. During a
    /// search by name it is its matches instead, whatever the layers.
    fn shown_waypoints<'a>(
        &'a self,
        waypoints: &'a [Waypoint],
    ) -> impl Iterator<Item = &'a Waypoint> {
        let needle = match Search::parse(self.search.text()) {
            Search::Name(needle) => Some(needle),
            _ => None,
        };
        let pois = needle.is_some() || self.filter.is_shown(MapLayer::Cities);
        let custom = needle.is_some() || self.filter.is_shown(MapLayer::CustomWaypoints);
        self.pois
            .iter()
            .filter(move |_| pois)
            .chain(waypoints.iter().filter(move |wp| custom && is_own(wp)))
            .filter(move |wp| needle.is_none_or(|needle| match_quality(&wp.name, needle).is_some()))
    }
}

/// Whether a caller's waypoint is to be listed: built-in places it passes too already are.
fn is_own(waypoint: &Waypoint) -> bool {
    waypoint.enabled && waypoint.kind != WaypointKind::Poi
}

/// Writes the markers' names, leaving out those that would cover one already written or `placed`.
/// The hovered marker goes first, then the player's waypoints, then the built-in places. `matched`
/// says they are all search results, to be highlighted.
fn draw_labels(
    draw: &mut dyn DrawContext,
    mut labels: Vec<(&Waypoint, [f32; 2])>,
    hovered: Option<&Waypoint>,
    matched: bool,
    mut placed: Vec<[f32; 4]>,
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
    for (waypoint, [x, y]) in labels {
        let rect = label_rect(draw, &waypoint.name, [x, y]);
        if placed.iter().any(|&other| overlaps(rect, other)) {
            continue;
        }
        placed.push(rect);
        let color = if matched { HIGHLIGHT } else { waypoint.color };
        draw.text(&waypoint.name, [x, y], color, true);
    }
}

/// The room a label takes.
fn label_rect(draw: &dyn DrawContext, text: &str, [x, y]: [f32; 2]) -> [f32; 4] {
    [
        x - LABEL_PADDING,
        y - LABEL_PADDING,
        draw.text_width(text) + 2.0 * LABEL_PADDING,
        LABEL_HEIGHT + 2.0 * LABEL_PADDING,
    ]
}

fn contains([x, y, width, height]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + width && my >= y && my < y + height
}

/// Whether a screen position is on a bar, the search box or a button rather than the map.
fn over_controls(mouse: [f32; 2], viewport: [f32; 2]) -> bool {
    mouse[1] < BAR_HEIGHT
        || mouse[1] >= viewport[1] - BAR_HEIGHT
        || contains(SEARCH_RECT, mouse)
        || Button::ALL.iter().any(|b| contains(b.rect(), mouse))
}

/// The hover panel: a box of lines by the mouse, kept on the screen.
fn draw_panel(draw: &mut dyn DrawContext, size: [f32; 2], mouse: [f32; 2], lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let text_width = lines
        .iter()
        .map(|line| draw.text_width(line))
        .fold(0.0, f32::max);
    let width = text_width + 8.0;
    let height = lines.len() as f32 * LABEL_HEIGHT + 6.0;
    // Right of and below the mouse, or else on its other side.
    let place = |at: f32, length: f32, limit: f32| {
        if at + 12.0 + length <= limit {
            at + 12.0
        } else {
            (at - 12.0 - length).max(0.0)
        }
    };
    let x = place(mouse[0], width, size[0]);
    let y = place(mouse[1], height, size[1]);
    draw.fill([x, y, width, height], BAR);
    for (i, line) in lines.iter().enumerate() {
        let at = [x + 4.0, y + 4.0 + i as f32 * LABEL_HEIGHT];
        draw.text(line, at, TEXT, true);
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

/// How a territory is drawn, which a search changes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TerritoryStyle {
    Normal,
    /// Not found by the search: outlined only, and unnamed.
    Dimmed,
    Matched,
}

fn draw_territory(
    draw: &mut dyn DrawContext,
    camera: &MapCamera,
    size: [f32; 2],
    territory: &Territory,
    style: TerritoryStyle,
    placed: &mut Vec<[f32; 4]>,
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
    if style != TerritoryStyle::Dimmed {
        fill_on_screen(
            draw,
            size,
            [left, top, width, height],
            color | TERRITORY_FILL_ALPHA,
        );
    }
    let (thickness, edge_color) = if style == TerritoryStyle::Matched {
        (2.0, HIGHLIGHT)
    } else {
        (1.0, color | OPAQUE)
    };
    for edge in [
        [left, top, width, thickness],
        [left, bottom - thickness, width, thickness],
        [left, top, thickness, height],
        [right - thickness, top, thickness, height],
    ] {
        fill_on_screen(draw, size, edge, edge_color);
    }
    if style == TerritoryStyle::Dimmed {
        return;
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
    let at = [
        left + (width - text_width) / 2.0,
        top + (height - 8.0) / 2.0,
    ];
    if style == TerritoryStyle::Matched {
        // A search result is named even where its name does not fit.
        let rect = label_rect(draw, &label, at);
        if !placed.iter().any(|&other| overlaps(rect, other)) {
            placed.push(rect);
            draw.text(&label, at, HIGHLIGHT, true);
        }
    } else if width >= text_width + 4.0 && height >= 10.0 {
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
        let tiles = &mut MapTileLoader::default();
        map.render(&mut recorder, mouse, player, waypoints, &territories, tiles);
        recorder
    }

    #[test]
    fn a_gamepad_pans_and_marks_the_middle() {
        let mut map = opened();
        let before = middle(&map);
        // The first press only shows where the waypoint would go.
        assert_eq!(map.pad_confirm(VIEW), (Flow::Cancel, None));
        assert_eq!(map.pad_move(1.0, 0.0), Flow::Cancel);
        let after = middle(&map);
        assert!(after.0 > before.0 && after.1 == before.1);
        let (flow, action) = map.pad_confirm(VIEW);
        assert_eq!(flow, Flow::Cancel);
        let Some(MapAction::AddWaypoint { x, z, .. }) = action else {
            panic!("no waypoint");
        };
        assert_eq!((x, z), (after.0.floor() as i32, after.1.floor() as i32));
        map.open_at(None);
        assert!(!map.crosshair);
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
    fn tiles_are_placed_as_the_rest_of_the_map() {
        let mut map = opened();
        map.mouse_scrolled([100.0, 50.0], 2.0, VIEW);
        let (camera, area) = map.tile_view(VIEW);
        for at in [[0.0, 0.0], MIDDLE, [123.0, 456.0]] {
            let world = camera.screen_to_world(&area, at[0].into(), at[1].into());
            assert_near(world, map.world_at(at, VIEW));
        }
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

    fn type_text(map: &mut WorldMapScreen, text: &str) {
        for c in text.chars() {
            assert_eq!(map.char_typed(c), Flow::Cancel);
        }
    }

    fn searching(text: &str) -> WorldMapScreen {
        let mut map = opened();
        assert_eq!(map.key_pressed("key.keyboard.slash", None), Flow::Cancel);
        // The `/` that the focusing key also types.
        type_text(&mut map, "/");
        type_text(&mut map, text);
        map
    }

    #[test]
    fn search_filters_and_highlights_live() {
        let waypoints = [Waypoint::new("Home", -790, 70, -1590, WaypointKind::Custom)];
        let map = searching("hom");
        assert_eq!(map.search.text(), "hom");
        let frame = drawn(&map, [20.0, 100.0], &waypoints);
        assert!(frame.texts.iter().any(|text| text == "Home"));
        assert!(!frame.has("Ragni"), "neither the city nor the territory");

        let frame = drawn(&searching("tst"), [20.0, 100.0], &waypoints);
        assert!(frame.has("Ragni Plains [TST]"));
        assert!(!frame.has("Home"));
        assert!(frame.fills.iter().any(|fill| fill.1 == HIGHLIGHT));

        // Hidden layers are searched too.
        let mut map = searching("ragni");
        map.filter.set(MapLayer::Cities, false);
        map.filter.set(MapLayer::Territories, false);
        // Close enough that the territory's name leaves room for the city's.
        map.zoom_by(3.0);
        let frame = drawn(&map, [20.0, 100.0], &waypoints);
        assert!(frame.texts.iter().any(|text| text == "Ragni"));
        assert!(frame.has("Ragni Plains [TST]"));
    }

    #[test]
    fn coordinates_are_jumped_to() {
        for text in ["-1700, -5400", "-1700 -5400", " -1700,-5400 "] {
            let mut map = searching(text);
            assert_eq!(map.key_pressed("key.keyboard.enter", None), Flow::Cancel);
            assert_near(middle(&map), (-1700.0, -5400.0));
            assert!(!map.search.is_focused());
        }
        for text in ["1", "1, 2, 3", "1, z"] {
            assert!(matches!(Search::parse(text), Search::Name(_)), "{text}");
        }
    }

    #[test]
    fn enter_jumps_to_the_best_match() {
        let waypoints = [Waypoint::new(
            "Old Detlas Camp",
            10,
            70,
            20,
            WaypointKind::Custom,
        )];
        let territories = TerritoryIndex::new(Vec::new());
        let mut map = searching("detlas");
        let flow = map.key_pressed_with_data("enter", 0, None, &waypoints, &territories);
        assert_eq!(flow, Flow::Cancel);
        assert_near(middle(&map), (470.0, -1580.0));

        // The plain key method searches what was last drawn, territories by tag included.
        for (text, at) in [("camp", (10.0, 20.0)), ("tst", (-800.0, -1600.0))] {
            let mut map = searching(text);
            map.camera.jump_to(0.0, 0.0);
            drawn(&map, MIDDLE, &waypoints);
            map.key_pressed("key.keyboard.enter", None);
            assert_near(middle(&map), at);
        }

        let mut map = searching("nowhere");
        assert!(!map.search_jump(&waypoints, &territories));
        map.key_pressed("key.keyboard.enter", None);
        assert!(map.search.is_focused());
        assert_near(middle(&map), (-800.0, -1600.0));
    }

    #[test]
    fn escape_clears_the_search_before_closing() {
        let mut map = searching("ragni");
        assert_eq!(map.key_pressed("key.keyboard.escape", None), Flow::Cancel);
        assert_eq!(map.search.text(), "");
        assert!(!map.search.is_focused());
        assert_eq!(map.key_pressed("key.keyboard.escape", None), Flow::Continue);
    }

    #[test]
    fn a_focused_search_takes_the_keys() {
        let mut map = searching("ab");
        for key in ["key.keyboard.t", "key.keyboard.e", "key.keyboard.c"] {
            assert_eq!(map.key_pressed(key, None), Flow::Cancel);
        }
        assert!(map.filter.is_shown(MapLayer::Territories));
        map.key_pressed("key.keyboard.backspace", None);
        assert_eq!(map.search.text(), "a");
    }

    #[test]
    fn control_f_focuses_the_search() {
        let mut map = opened();
        let territories = TerritoryIndex::default();
        let flow = map.key_pressed_with_data("f", 0, None, &[], &territories);
        assert_eq!(flow, Flow::Continue);
        map.key_pressed_with_data("f", CONTROL, None, &[], &territories);
        type_text(&mut map, "f");
        assert_eq!(map.search.text(), "f");
        assert_eq!(opened().char_typed('x'), Flow::Continue);
    }

    #[test]
    fn buttons_and_search_box_are_clickable() {
        let mut map = opened();
        let click = |map: &mut WorldMapScreen, [x, y, w, h]: [f32; 4]| {
            let at = [x + w / 2.0, y + h / 2.0];
            assert_eq!(map.mouse_pressed(at, 0, VIEW), (Flow::Cancel, None));
            assert_eq!(map.drag_from, None);
        };
        click(&mut map, Button::ZoomIn.rect());
        assert!((map.camera.zoom() - 0.625).abs() < 1e-9);
        click(&mut map, Button::ZoomOut.rect());
        assert!((map.camera.zoom() - 0.5).abs() < 1e-9);
        click(&mut map, Button::Territories.rect());
        assert!(!map.filter.is_shown(MapLayer::Territories));
        click(&mut map, Button::Pois.rect());
        assert!(!map.filter.is_shown(MapLayer::Cities));
        map.camera.jump_to(0.0, 0.0);
        click(&mut map, Button::Center.rect());
        assert_near(middle(&map), (-800.0, -1600.0));
        click(&mut map, SEARCH_RECT);
        assert!(map.search.is_focused());
        // A right click on a button asks for no waypoint.
        let [x, y, ..] = Button::ZoomIn.rect();
        assert_eq!(map.mouse_pressed([x, y], 1, VIEW).1, None);
    }

    #[test]
    fn the_hover_panel_details_what_is_under_the_mouse() {
        let map = opened();
        let waypoints = [Waypoint::new("Home", -790, 70, -1590, WaypointKind::Custom)];
        let frame = drawn(&map, [405.0, 305.0], &waypoints);
        for line in ["Home", "X: -790, Z: -1590", "Distance: 14m"] {
            assert!(frame.texts.iter().any(|text| text == line), "{line}");
        }
        let frame = drawn(&map, [400.0, 320.0], &waypoints);
        for line in ["Ragni Plains", "Testers [TST]"] {
            assert!(frame.texts.iter().any(|text| text == line), "{line}");
        }
    }
}
