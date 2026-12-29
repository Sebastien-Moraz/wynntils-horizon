//! The fullscreen world map, drawn over Horizon's mod screen of [`MOD_ID`].
//!
//! The camera and the layer filter come from [`crate::core::world_map`]. A screen pixel is a GUI
//! pixel and the map is north up. The camera is that of the whole window, of which the map shows
//! only the part [`Layout::map`]: everything on it is clipped to that, and the bars go on top.

use std::cell::{Cell, RefCell};

use mod_api::{DrawContext, Flow, ScreenView};

use crate::core::map_tiles::{Camera, ScreenRect, TileGrid, WorldRect as TileBounds};
use crate::core::search::SearchBox;
use crate::core::territories::{Territory, TerritoryIndex};
use crate::core::waypoints::{Waypoint, WaypointKind};
use crate::core::world_map::{
    MapCamera, MapInput, MapLayer, MapPoi, PoiFilter, Viewport, builtin_map_pois, merge_pois,
};
use crate::features::map_tile_loader::MapTileLoader;
use crate::features::ui_theme as ui;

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

/// How close the mouse must be to an icon to hover it, in pixels.
const ICON_REACH: f64 = 8.0;
/// Height of a line of text, in pixels.
const LABEL_HEIGHT: f32 = 9.0;
/// Half of the least gap between two labels.
const LABEL_PADDING: f32 = 1.0;
/// Side of the grid's tiles at its finest level, in blocks.
const TILE_SIZE: u32 = 256;
const TILE_LEVELS: u8 = 6;

const OPAQUE: u32 = 0xFF00_0000;
/// Where there is no map tile.
const CANVAS: u32 = 0xFF17_120D;
const GRID: u32 = 0x24FF_E9BF;
const GRID_TEXT: u32 = 0xB0F4_E8CF;
const PLAYER: u32 = 0xFF55_FF55;
/// What a search found, and the crosshair.
const HIGHLIGHT: u32 = 0xFFFF_D700;

/// The alpha of a territory's fill: 30%, or 35% under the mouse.
const FILL_ALPHA: u32 = 0x4D00_0000;
const HOVERED_FILL_ALPHA: u32 = 0x5900_0000;
const EDGE_ALPHA: u32 = 0xD000_0000;
const DIMMED_EDGE_ALPHA: u32 = 0x5000_0000;
const UNCLAIMED_RGB: u32 = 0x0096_8E82;

const LEGEND: &str = "[Drag] Pan  [Scroll] Zoom  [Right-Click] Waypoint  [/] Search  [C] Center  \
                      [T] Territories  [P] POIs  [Esc] Close";

/// Room around the frame, and the thickness of the frame.
const MARGIN: f32 = 4.0;
const FRAME: f32 = 2.0;
/// Height of the bars above and below the map. They are alike, so that the middle of the map is
/// that of the window, where the camera and a gamepad's crosshair point.
const BAR_HEIGHT: f32 = 20.0;
const TOOL_HEIGHT: f32 = 14.0;
const TOOL_GAP: f32 = 2.0;
/// Between two groups of tools.
const GROUP_GAP: f32 = 6.0;
const BUTTON_WIDTH: f32 = 16.0;
/// The least width of the header with room for whole words on its toggles.
const WIDE_HEADER: f32 = 420.0;

/// Where the parts of the screen are, as `[x, y, width, height]`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    frame: [f32; 4],
    header: [f32; 4],
    /// The only part of the screen that shows the map.
    map: [f32; 4],
    footer: [f32; 4],
    search: [f32; 4],
    wide: bool,
}

impl Layout {
    fn new([width, height]: [f32; 2]) -> Self {
        let frame = ui::inset([0.0, 0.0, width, height], MARGIN);
        let [x, y, w, h] = ui::inset(frame, FRAME);
        let wide = w >= WIDE_HEADER;
        let search_width = if wide { 120.0 } else { 90.0 };
        Self {
            frame,
            header: [x, y, w, BAR_HEIGHT],
            map: [x, y + BAR_HEIGHT, w, (h - BAR_HEIGHT * 2.0).max(0.0)],
            footer: [x, y + h - BAR_HEIGHT, w, BAR_HEIGHT],
            search: [x + 3.0, y + 2.0, search_width, TOOL_HEIGHT],
            wide,
        }
    }

    /// In a row right of the search box, in the order of [`Button::ALL`].
    fn button(&self, button: Button) -> [f32; 4] {
        let [x, y, w, h] = self.search;
        let mut left = x + w + GROUP_GAP;
        for other in Button::ALL {
            if other == button {
                break;
            }
            left += other.width(self.wide) + TOOL_GAP;
            if other == Button::Center {
                left += GROUP_GAP - TOOL_GAP;
            }
        }
        [left, y, button.width(self.wide), h]
    }

    /// What the buttons leave of the header.
    fn coordinates(&self) -> [f32; 4] {
        let [x, y, w, h] = self.button(Button::Pois);
        let left = x + w + GROUP_GAP;
        let right = self.header[0] + self.header[2] - 4.0;
        [left, y, (right - left).max(0.0), h]
    }
}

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

    fn label(self, wide: bool) -> &'static str {
        match self {
            Self::ZoomIn => "+",
            Self::ZoomOut => "-",
            Self::Center => "C",
            Self::Territories if wide => "Territories",
            Self::Territories => "T",
            Self::Pois if wide => "POIs",
            Self::Pois => "P",
        }
    }

    fn width(self, wide: bool) -> f32 {
        match self {
            Self::Territories if wide => 76.0,
            Self::Pois if wide => 40.0,
            Self::Territories | Self::Pois => 20.0,
            _ => BUTTON_WIDTH,
        }
    }

    /// The layer it shows and hides, for a toggle.
    fn layer(self) -> Option<MapLayer> {
        match self {
            Self::Territories => Some(MapLayer::Territories),
            Self::Pois => Some(MapLayer::Cities),
            _ => None,
        }
    }
}

/// How minor a layer's places are, from 0. Where there is no room for all, the major ones are
/// named, and drawn on top.
fn tier(layer: MapLayer) -> usize {
    match layer {
        MapLayer::CustomWaypoints | MapLayer::Territories => 0,
        MapLayer::Cities => 1,
        MapLayer::Dungeons | MapLayer::Raids => 2,
        MapLayer::Places | MapLayer::BossAltars => 3,
        MapLayer::Lootruns
        | MapLayer::FastTravel
        | MapLayer::WorldEvents
        | MapLayer::GrindSpots
        | MapLayer::Shrines
        | MapLayer::TimeTrials => 4,
        MapLayer::Caves => 5,
        MapLayer::Banks | MapLayer::Professions | MapLayer::Merchants | MapLayer::Services => 6,
    }
}

/// The least zoom, in pixels per block, that shows the places of each [`tier`].
const TIER_ZOOM: [f64; 7] = [0.0, 0.0, 0.0, 0.1, 0.3, 0.7, 1.4];

fn is_shown_at(layer: MapLayer, zoom: f64) -> bool {
    zoom >= TIER_ZOOM[tier(layer)]
}

/// A waypoint or a fixed place, as drawn.
#[derive(Clone, Copy, Debug)]
struct Marker<'a> {
    name: &'a str,
    x: i32,
    z: i32,
    color: u32,
    layer: MapLayer,
    level: Option<u32>,
}

impl<'a> From<&'a Waypoint> for Marker<'a> {
    fn from(waypoint: &'a Waypoint) -> Self {
        Self {
            name: &waypoint.name,
            x: waypoint.x,
            z: waypoint.z,
            color: waypoint.color,
            layer: MapLayer::CustomWaypoints,
            level: None,
        }
    }
}

impl<'a> From<&'a MapPoi> for Marker<'a> {
    fn from(poi: &'a MapPoi) -> Self {
        Self {
            name: &poi.name,
            x: poi.x,
            z: poi.z,
            color: poi.layer.color(),
            layer: poi.layer,
            level: poi.level,
        }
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
    /// The built-in places and those of [`set_cdn_pois`](WorldMapScreen::set_cdn_pois).
    pois: Vec<MapPoi>,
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
            pois: builtin_map_pois(),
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

    /// Replaces the places shown besides the built-in ones, such as with `WynntilsApi::pois`.
    ///
    /// This looks for duplicates: call it when the places have changed, not every frame.
    #[allow(dead_code)] // For `lib.rs`, once it shares its `WynntilsApi`.
    pub fn set_cdn_pois(&mut self, pois: Vec<MapPoi>) {
        self.pois = builtin_map_pois();
        merge_pois(&mut self.pois, pois);
    }

    /// The shown layers. [`MapLayer::Cities`], the "POIs" toggle, also hides every other fixed
    /// place.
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
        // In the middle of the window, as the camera's center is.
        let [x, y, width, height] = Layout::new([width as f32, height as f32])
            .map
            .map(f64::from);
        (
            Camera::new(camera.center_x(), camera.center_z(), camera.zoom()),
            ScreenRect::new(x, y, width, height),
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
        let layout = Layout::new(size);
        // Opaque, or the game's own HUD would show through.
        draw.fill([0.0, 0.0, size[0], size[1]], ui::BG_DARK | OPAQUE);
        ui::draw_ornate_panel(draw, layout.frame);
        draw.fill(layout.map, CANVAS);
        let view = MapView {
            camera: &camera,
            clip: layout.map,
            mouse: contains(layout.map, mouse).then_some(mouse),
            needle,
        };
        // Without a clip the map would cover the bars, so it is left out.
        if draw.push_clip(layout.map).is_ok() {
            let (tile_camera, area) = self.tile_view(size);
            tiles.draw_tiles(draw, &tile_camera, area);
            draw_grid(draw, &view);
            self.draw_places(draw, &view, player, waypoints, territories);
            let _ = draw.pop_clip();
        }
        self.draw_chrome(draw, &layout, &view, mouse);
    }

    /// Everything on the map but its tiles and grid.
    fn draw_places(
        &self,
        draw: &mut dyn DrawContext,
        view: &MapView<'_>,
        player: Option<([f64; 3], Option<f32>)>,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
    ) {
        let camera = view.camera;
        let mut markers: Vec<(Marker<'_>, [f32; 2])> = self
            .shown_markers(waypoints, camera.zoom())
            .filter_map(|marker| {
                let (x, z) = (f64::from(marker.x) + 0.5, f64::from(marker.z) + 0.5);
                let (x, y) = camera.world_to_screen(x, z);
                let at = [x as f32, y as f32];
                contains(view.clip, at).then_some((marker, at))
            })
            .collect();
        // The major ones last, on top. Being stable, this keeps the order within a tier.
        markers.sort_by_key(|(marker, _)| std::cmp::Reverse(tier(marker.layer)));
        let mut hovered: Option<(f64, usize)> = None;
        if let Some([mx, my]) = view.mouse {
            for (index, (_, [x, y])) in markers.iter().enumerate() {
                let distance = f64::from(x - mx).hypot(f64::from(y - my));
                if distance <= hovered.map_or(ICON_REACH, |(closest, _)| closest) {
                    hovered = Some((distance, index));
                }
            }
        }
        let hovered = hovered.map(|(_, index)| index);

        let shows_territories = self.filter.is_shown(MapLayer::Territories);
        let is_match = |territory: &Territory| {
            view.needle
                .is_some_and(|needle| territory_quality(territory, needle).is_some())
        };
        let pointed = view.mouse.filter(|_| hovered.is_none()).and_then(|[x, y]| {
            let (x, z) = camera.screen_to_world(f64::from(x), f64::from(y));
            territories
                .find_at(x.floor() as i32, z.floor() as i32)
                .filter(|territory| shows_territories || is_match(territory))
        });
        let mut areas: Vec<(&Territory, TerritoryStyle, [f32; 4])> = Vec::new();
        for territory in territories.territories() {
            let style = if is_match(territory) {
                TerritoryStyle::Matched
            } else if !shows_territories {
                continue;
            } else if view.needle.is_some() {
                TerritoryStyle::Dimmed
            } else if pointed.is_some_and(|pointed| std::ptr::eq(pointed, territory)) {
                TerritoryStyle::Hovered
            } else {
                TerritoryStyle::Normal
            };
            let rect = territory_rect(camera, territory);
            if overlaps(rect, view.clip) {
                areas.push((territory, style, rect));
            }
        }
        areas.sort_by_key(|&(_, style, _)| style);
        // The index lists the smallest first, which goes on top; matches go over the others.
        for &(territory, style, rect) in areas.iter().rev() {
            draw_territory(draw, view.clip, territory, style, rect);
        }

        for (marker, [x, y]) in &markers {
            let mut square = |radius: f32, color: u32| {
                let side = radius * 2.0;
                fill_in(draw, view.clip, [x - radius, y - radius, side, side], color);
            };
            if view.needle.is_some() {
                square(5.0, HIGHLIGHT);
            }
            square(3.0, OPAQUE);
            square(2.0, marker.color | OPAQUE);
        }
        let mut placed = draw_labels(draw, view, &markers, hovered);
        for &(territory, style, rect) in &areas {
            name_territory(draw, view.clip, territory, style, rect, &mut placed);
        }

        if let Some(([x, _, z], yaw)) = player {
            let (x, y) = camera.world_to_screen(x, z);
            draw_player(draw, view.clip, [x as f32, y as f32], yaw);
        }
        if self.crosshair {
            let Viewport { width, height } = camera.viewport();
            let [x, y] = [width, height].map(|length| (length as f32 / 2.0).floor());
            fill_in(draw, view.clip, [x - 5.0, y, 11.0, 1.0], HIGHLIGHT);
            fill_in(draw, view.clip, [x, y - 5.0, 1.0, 11.0], HIGHLIGHT);
        }

        let mut panel: Vec<String> = Vec::new();
        if let Some((marker, _)) = hovered.and_then(|index| markers.get(index)) {
            panel.push(marker.name.to_owned());
            if marker.layer != MapLayer::CustomWaypoints {
                panel.push(match marker.level {
                    Some(level) => format!("{} - Lv. {level}", marker.layer.label()),
                    None => marker.layer.label().to_owned(),
                });
            }
            panel.push(format!("X: {}, Z: {}", marker.x, marker.z));
            if let Some(([px, _, pz], _)) = player {
                let distance = (f64::from(marker.x) - px).hypot(f64::from(marker.z) - pz);
                panel.push(format!("Distance: {}", Waypoint::format_distance(distance)));
            }
        } else if let Some(territory) = pointed {
            panel.push(territory.name.clone());
            panel.push(if territory.guild_name.is_empty() {
                "Unclaimed".to_owned()
            } else {
                format!("{} [{}]", territory.guild_name, territory.guild_prefix)
            });
        }
        if let Some(mouse) = view.mouse {
            draw_panel(draw, view.clip, mouse, &panel);
        }
    }

    /// The bars around the map. Being opaque and drawn last, they cover whatever strays there.
    fn draw_chrome(
        &self,
        draw: &mut dyn DrawContext,
        layout: &Layout,
        view: &MapView<'_>,
        mouse: [f32; 2],
    ) {
        draw.fill(layout.header, ui::BG_HEADER | OPAQUE);
        ui::draw_header_bar(draw, layout.header, "");
        self.draw_search(draw, layout.search);
        for button in Button::ALL {
            let rect = layout.button(button);
            let label = button.label(layout.wide);
            let hovered = contains(rect, mouse);
            if let Some(layer) = button.layer() {
                let active = self.filter.is_shown(layer);
                ui::draw_toggle_pill(draw, rect, label, active, hovered);
            } else {
                let enabled = button != Button::Center || self.player.get().is_some();
                ui::draw_button(draw, rect, label, hovered, enabled);
            }
        }
        if let Some([mx, my]) = view.mouse {
            let (x, z) = view.camera.screen_to_world(f64::from(mx), f64::from(my));
            let text = format!("X: {}  Z: {}", x.floor() as i32, z.floor() as i32);
            let [x, y, w, h] = layout.coordinates();
            let width = draw.text_width(&text);
            let scale = (w / width).min(1.0);
            let at = [
                x + w - width * scale,
                y + (h - ui::TEXT_HEIGHT * scale) / 2.0,
            ];
            draw.text_scaled(&text, at, ui::TEXT_PRIMARY, true, scale);
        }

        let [x, y, w, h] = layout.footer;
        draw.fill(layout.footer, ui::BG_HEADER | OPAQUE);
        draw.fill([x, y, w, 1.0], ui::BORDER_DARK);
        draw.fill([x, y + 1.0, w, 1.0], ui::BORDER_GOLD);
        let width = draw.text_width(LEGEND);
        let scale = ((w - 8.0) / width).clamp(0.0, 1.0);
        let at = [
            x + (w - width * scale) / 2.0,
            y + 2.0 + (h - 2.0 - ui::TEXT_HEIGHT * scale) / 2.0,
        ];
        draw.text_scaled(LEGEND, at, ui::TEXT_MUTED, true, scale);
    }

    fn draw_search(&self, draw: &mut dyn DrawContext, rect: [f32; 4]) {
        let [x, y, width, height] = rect;
        let focused = self.search.is_focused();
        let border = if focused {
            ui::BORDER_GOLD
        } else {
            ui::BORDER_BRONZE
        };
        draw.fill(rect, ui::BG_TROUGH | OPAQUE);
        ui::draw_outline(draw, rect, border);
        let text = self.search.text();
        // The end of a long text is what shows, where it is typed.
        let mut shown = text;
        while draw.text_width(shown) > width - 8.0 {
            let mut chars = shown.chars();
            chars.next();
            shown = chars.as_str();
        }
        let at = [x + 4.0, y + 3.0];
        if text.is_empty() && !focused {
            let hint = "Search name or x, z";
            let scale = ((width - 8.0) / draw.text_width(hint)).min(1.0);
            let at = [at[0], y + (height - ui::TEXT_HEIGHT * scale) / 2.0];
            draw.text_scaled(hint, at, ui::TEXT_MUTED, false, scale);
        } else {
            draw.text(shown, at, ui::TEXT_PRIMARY, false);
        }
        if focused {
            let before: String = text.chars().take(self.search.cursor()).collect();
            let hidden = draw.text_width(text) - draw.text_width(shown);
            let caret = (draw.text_width(&before) - hidden).max(0.0);
            draw.fill([at[0] + caret, y + 2.0, 1.0, height - 4.0], ui::TEXT_GOLD);
        }
    }

    /// Jumps to what the search box asks for: the coordinates typed, or else the best match among
    /// the fixed places, `waypoints` and `territories`. `false` if there is nothing to jump to.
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
    /// the fixed places, major ones first, then territories; then the shortest name.
    fn best_match(
        &self,
        needle: &str,
        waypoints: &[Waypoint],
        territories: &TerritoryIndex,
    ) -> Option<(f64, f64)> {
        let own = waypoints.iter().filter(|wp| is_own(wp)).map(Marker::from);
        let places = own
            .chain(self.pois.iter().map(Marker::from))
            .filter_map(|marker| {
                let quality = match_quality(marker.name, needle)?;
                let rank = (quality, tier(marker.layer), marker.name.len(), marker.name);
                Some((rank, (f64::from(marker.x), f64::from(marker.z))))
            });
        let middle = |a: i32, b: i32| (f64::from(a) + f64::from(b)) / 2.0;
        let areas = territories.territories().iter().filter_map(|territory| {
            let quality = territory_quality(territory, needle)?;
            let name = territory.name.as_str();
            let at = (
                middle(territory.start_x, territory.end_x),
                middle(territory.start_z, territory.end_z),
            );
            Some(((quality, TIER_ZOOM.len(), name.len(), name), at))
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
    /// Clicks around the map do neither; those on the search box and the buttons work them.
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
        let layout = Layout::new(viewport);
        if button == LEFT_BUTTON && contains(layout.search, mouse) {
            self.search.focus();
            return (Flow::Cancel, None);
        }
        let mut tools = Button::ALL.into_iter();
        if let Some(tool) = tools.find(|&tool| contains(layout.button(tool), mouse)) {
            if button == LEFT_BUTTON {
                self.press(tool);
            }
            return (Flow::Cancel, None);
        }
        if !contains(layout.map, mouse) {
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
            Button::Territories | Button::Pois => {
                if let Some(layer) = button.layer() {
                    self.filter.toggle(layer);
                }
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

    /// The fixed places and then `waypoints`, as far as their layers are shown and, for the
    /// former, `zoom` leaves room for them. During a search by name it is its matches instead,
    /// whatever the layers and the zoom.
    fn shown_markers<'a>(
        &'a self,
        waypoints: &'a [Waypoint],
        zoom: f64,
    ) -> impl Iterator<Item = Marker<'a>> {
        let needle = match Search::parse(self.search.text()) {
            Search::Name(needle) => Some(needle),
            _ => None,
        };
        let filter = self.filter;
        let pois = filter.is_shown(MapLayer::Cities);
        let custom = needle.is_some() || filter.is_shown(MapLayer::CustomWaypoints);
        self.pois
            .iter()
            .filter(move |poi| {
                needle.is_some()
                    || (pois && filter.is_shown(poi.layer) && is_shown_at(poi.layer, zoom))
            })
            .map(Marker::from)
            .chain(
                waypoints
                    .iter()
                    .filter(move |wp| custom && is_own(wp))
                    .map(Marker::from),
            )
            .filter(move |marker| {
                needle.is_none_or(|needle| match_quality(marker.name, needle).is_some())
            })
    }
}

/// Whether a caller's waypoint is to be listed: built-in places it passes too already are.
fn is_own(waypoint: &Waypoint) -> bool {
    waypoint.enabled && waypoint.kind != WaypointKind::Poi
}

/// What drawing on the map needs to know.
struct MapView<'a> {
    camera: &'a MapCamera,
    /// The part of the screen that shows the map.
    clip: [f32; 4],
    /// The mouse, while it is on the map.
    mouse: Option<[f32; 2]>,
    /// The name searched for.
    needle: Option<&'a str>,
}

/// Names the markers on pills, leaving out those that would cover one already there, and returns
/// the room they take. The `hovered` marker goes first, then the player's waypoints, then the
/// other places, major ones first.
fn draw_labels(
    draw: &mut dyn DrawContext,
    view: &MapView<'_>,
    markers: &[(Marker<'_>, [f32; 2])],
    hovered: Option<usize>,
) -> Vec<[f32; 4]> {
    let mut order: Vec<usize> = (0..markers.len()).collect();
    order.sort_by_key(|&index| (hovered != Some(index), tier(markers[index].0.layer)));
    let mut placed: Vec<[f32; 4]> = Vec::new();
    for index in order {
        let (marker, [x, y]) = &markers[index];
        let at = [x + 6.0, y - (ui::PILL_HEIGHT / 2.0).floor()];
        let [width, height] = ui::pill_size(draw, marker.name);
        let room = padded([at[0], at[1], width, height]);
        if placed.iter().any(|&other| overlaps(room, other)) {
            continue;
        }
        placed.push(room);
        let gold =
            view.needle.is_some() || hovered == Some(index) || marker.layer == MapLayer::Cities;
        let color = if gold {
            ui::TEXT_GOLD
        } else {
            ui::TEXT_PRIMARY
        };
        ui::draw_pill(draw, at, marker.name, color);
    }
    placed
}

/// `rect` with the room to keep around a label.
fn padded(rect: [f32; 4]) -> [f32; 4] {
    ui::inset(rect, -LABEL_PADDING)
}

fn contains([x, y, width, height]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + width && my >= y && my < y + height
}

/// The hover panel: a card of lines by the mouse, kept on the map.
fn draw_panel(draw: &mut dyn DrawContext, clip: [f32; 4], mouse: [f32; 2], lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let text_width = lines
        .iter()
        .map(|line| draw.text_width(line))
        .fold(0.0, f32::max);
    let width = text_width + 12.0;
    let height = lines.len() as f32 * LABEL_HEIGHT + 9.0;
    // Right of and below the mouse, or else on its other side.
    let place = |at: f32, length: f32, start: f32, end: f32| {
        if at + 12.0 + length <= end {
            at + 12.0
        } else {
            (at - 12.0 - length).max(start)
        }
    };
    let x = place(mouse[0], width, clip[0], clip[0] + clip[2]);
    let y = place(mouse[1], height, clip[1], clip[1] + clip[3]);
    ui::draw_ornate_panel(draw, [x, y, width, height]);
    for (i, line) in lines.iter().enumerate() {
        let at = [x + 6.0, y + 5.0 + i as f32 * LABEL_HEIGHT];
        let color = if i == 0 {
            ui::TEXT_GOLD
        } else {
            ui::TEXT_PRIMARY
        };
        draw.text(line, at, color, true);
    }
}

/// Whether two `[x, y, width, height]` rectangles share any area.
fn overlaps([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

/// The part of `rect` that is in `clip`, if any.
fn clipped([x, y, w, h]: [f32; 4], [cx, cy, cw, ch]: [f32; 4]) -> Option<[f32; 4]> {
    let (left, top) = (x.max(cx), y.max(cy));
    let (right, bottom) = ((x + w).min(cx + cw), (y + h).min(cy + ch));
    (right > left && bottom > top).then_some([left, top, right - left, bottom - top])
}

/// Fills the part of `rect` that is in `clip`.
fn fill_in(draw: &mut dyn DrawContext, clip: [f32; 4], rect: [f32; 4], argb: u32) {
    if let Some(rect) = clipped(rect, clip) {
        draw.fill(rect, argb);
    }
}

/// Lines along the edges of the map tiles of the level that suits the zoom, with their
/// coordinates along the top and the left of the map.
fn draw_grid(draw: &mut dyn DrawContext, view: &MapView<'_>) {
    let Some(grid) = TileGrid::new(TILE_SIZE, TILE_LEVELS, TileBounds::WORLD) else {
        return;
    };
    let camera = view.camera;
    let [x, y, w, h] = view.clip;
    let span = f64::from(grid.tile_span(grid.level_for_scale(camera.zoom())));
    let (left, top) = camera.screen_to_world(f64::from(x), f64::from(y));
    let (right, bottom) = camera.screen_to_world(f64::from(x + w), f64::from(y + h));
    let lines = |from: f64, to: f64| {
        ((from / span).ceil() as i64..=(to / span).floor() as i64).map(move |n| n as f64 * span)
    };
    for line in lines(left, right) {
        let at = (camera.world_to_screen(line, top).0 as f32).round();
        fill_in(draw, view.clip, [at, y, 1.0, h], GRID);
        draw.text(&format!("{line}"), [at + 3.0, y + 3.0], GRID_TEXT, true);
    }
    for line in lines(top, bottom) {
        let at = (camera.world_to_screen(left, line).1 as f32).round();
        fill_in(draw, view.clip, [x, at, w, 1.0], GRID);
        // The row along the top is for the other lines.
        if at >= y + LABEL_HEIGHT + 3.0 {
            draw.text(&format!("{line}"), [x + 3.0, at + 3.0], GRID_TEXT, true);
        }
    }
}

/// How a territory is drawn, in the order they are named and the reverse of that they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum TerritoryStyle {
    /// Found by the search.
    Matched,
    Hovered,
    Normal,
    /// Not found by the search: outlined only, and unnamed.
    Dimmed,
}

/// A guild's color (0xRRGGBB): always the same, bright enough for the map, and neither gaudy nor
/// gray. Only the hue and slight variations tell guilds apart.
fn guild_rgb(name: &str, prefix: &str) -> u32 {
    let key = if name.is_empty() { prefix } else { name };
    if key.is_empty() {
        return UNCLAIMED_RGB;
    }
    // FNV-1a, whose low bits alone mix short names poorly.
    let hash = key.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let hash = (hash ^ (hash >> 15)).wrapping_mul(0x85eb_ca6b);
    let hash = hash ^ (hash >> 13);
    let hue = (hash % 360) as f32;
    let saturation = 0.55 + ((hash >> 12) % 3) as f32 * 0.1;
    let lightness = 0.55 + ((hash >> 20) % 3) as f32 * 0.05;
    let reach = saturation * lightness.min(1.0 - lightness);
    let channel = |offset: f32| {
        let k = (offset + hue / 30.0) % 12.0;
        let level = lightness - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (level * 255.0).round() as u32
    };
    (channel(0.0) << 16) | (channel(8.0) << 8) | channel(4.0)
}

/// Where a territory is on the screen, in whole pixels so that its border is crisp.
fn territory_rect(camera: &MapCamera, territory: &Territory) -> [f32; 4] {
    let corner = |x: i32, z: i32| {
        let (x, y) = camera.world_to_screen(f64::from(x), f64::from(z));
        [(x as f32).round(), (y as f32).round()]
    };
    let [left, top] = corner(
        territory.start_x.min(territory.end_x),
        territory.start_z.min(territory.end_z),
    );
    // The far corner's block is part of the territory.
    let [right, bottom] = corner(
        territory.start_x.max(territory.end_x).saturating_add(1),
        territory.start_z.max(territory.end_z).saturating_add(1),
    );
    [left, top, right - left, bottom - top]
}

/// The fill and the border of a territory.
fn draw_territory(
    draw: &mut dyn DrawContext,
    clip: [f32; 4],
    territory: &Territory,
    style: TerritoryStyle,
    rect: [f32; 4],
) {
    let rgb = guild_rgb(&territory.guild_name, &territory.guild_prefix);
    let (fill, thickness, edge) = match style {
        TerritoryStyle::Matched => (Some(FILL_ALPHA), 2.0, HIGHLIGHT),
        TerritoryStyle::Hovered => (Some(HOVERED_FILL_ALPHA), 1.0, rgb | OPAQUE),
        TerritoryStyle::Normal => (Some(FILL_ALPHA), 1.0, rgb | EDGE_ALPHA),
        TerritoryStyle::Dimmed => (None, 1.0, rgb | DIMMED_EDGE_ALPHA),
    };
    if let Some(alpha) = fill {
        fill_in(draw, clip, rect, rgb | alpha);
    }
    let [x, y, w, h] = rect;
    if w < thickness * 2.0 || h < thickness * 2.0 {
        return;
    }
    // Being translucent, the sides leave the corners to the top and the bottom.
    let sides = h - thickness * 2.0;
    for part in [
        [x, y, w, thickness],
        [x, y + h - thickness, w, thickness],
        [x, y + thickness, thickness, sides],
        [x + w - thickness, y + thickness, thickness, sides],
    ] {
        fill_in(draw, clip, part, edge);
    }
}

/// Names a territory in its visible part, where that covers nothing in `placed`: in full if that
/// fits, else by the guild's tag alone. One found or under the mouse is always named in full.
fn name_territory(
    draw: &mut dyn DrawContext,
    clip: [f32; 4],
    territory: &Territory,
    style: TerritoryStyle,
    rect: [f32; 4],
    placed: &mut Vec<[f32; 4]>,
) {
    let Some([left, top, width, height]) = clipped(rect, clip) else {
        return;
    };
    let always = matches!(style, TerritoryStyle::Matched | TerritoryStyle::Hovered);
    // Checked first, as most territories are too small when zoomed out.
    if style == TerritoryStyle::Dimmed || (!always && (width < 16.0 || height < 12.0)) {
        return;
    }
    let prefix = territory.guild_prefix.as_str();
    let mut label = if prefix.is_empty() {
        territory.name.clone()
    } else {
        format!("{} [{prefix}]", territory.name)
    };
    let mut text_width = draw.text_width(&label);
    if !always && text_width + 4.0 > width {
        if prefix.is_empty() {
            return;
        }
        prefix.clone_into(&mut label);
        text_width = draw.text_width(&label);
        if text_width + 4.0 > width {
            return;
        }
    }
    // Kept on the map, even if the territory is at its edge.
    let last = (clip[0] + clip[2] - text_width - 2.0).max(clip[0]);
    let x = (left + (width - text_width) / 2.0)
        .floor()
        .clamp(clip[0], last);
    let middle = top + ((height - ui::TEXT_HEIGHT) / 2.0).floor();
    let bottom = top + height - ui::TEXT_HEIGHT - 3.0;
    let rows = [middle, top + 3.0, bottom];
    // Those above and below only where they are apart from the middle.
    let rows = if height >= 36.0 {
        &rows[..]
    } else {
        &rows[..1]
    };
    for &y in rows {
        let room = padded([x, y, text_width, ui::TEXT_HEIGHT]);
        if placed.iter().any(|&other| overlaps(room, other)) {
            continue;
        }
        placed.push(room);
        let color = if style == TerritoryStyle::Matched {
            HIGHLIGHT
        } else {
            ui::TEXT_PRIMARY
        };
        draw.text(&label, [x, y], color, true);
        return;
    }
}

/// A square, with dots toward where the player looks.
fn draw_player(draw: &mut dyn DrawContext, clip: [f32; 4], [x, y]: [f32; 2], yaw: Option<f32>) {
    fill_in(draw, clip, [x - 4.0, y - 4.0, 8.0, 8.0], OPAQUE);
    fill_in(draw, clip, [x - 3.0, y - 3.0, 6.0, 6.0], PLAYER);
    if let Some(yaw) = yaw {
        // Minecraft's yaw 0 is south, down the map, and 90 is west.
        let (sin, cos) = yaw.to_radians().sin_cos();
        for distance in [6.0, 8.0, 10.0] {
            let dot = [x - sin * distance - 1.0, y + cos * distance - 1.0];
            fill_in(draw, clip, [dot[0], dot[1], 2.0, 2.0], PLAYER);
        }
    }
}

#[cfg(test)]
mod tests {
    use mod_api::GuiClipRefusal;

    use super::*;

    const VIEW: [f32; 2] = [800.0, 600.0];
    const MIDDLE: [f32; 2] = [400.0, 300.0];
    const PLAYER_POS: [f64; 3] = [-800.0, 70.0, -1600.0];

    /// Keeps what was drawn; every character is 6 pixels wide.
    struct Recorder {
        size: [f32; 2],
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<String>,
        /// The part that shows of everything drawn, texts included, and whether a clip was open.
        shown: Vec<([f32; 4], bool)>,
        clips: Vec<[f32; 4]>,
        refuses_clips: bool,
    }

    impl Default for Recorder {
        fn default() -> Self {
            Self {
                size: VIEW,
                fills: Vec::new(),
                texts: Vec::new(),
                shown: Vec::new(),
                clips: Vec::new(),
                refuses_clips: false,
            }
        }
    }

    impl DrawContext for Recorder {
        fn size(&self) -> [f32; 2] {
            self.size
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
            self.show(rect);
        }
        fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
            self.text_scaled(text, at, argb, shadow, 1.0);
        }
        fn text_scaled(&mut self, text: &str, at: [f32; 2], _: u32, _: bool, scale: f32) {
            self.texts.push(text.to_owned());
            let width = self.text_width(text) * scale;
            self.show([at[0], at[1], width, 8.0 * scale]);
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
        fn push_clip(&mut self, rect: [f32; 4]) -> Result<(), GuiClipRefusal> {
            if self.refuses_clips {
                return Err(GuiClipRefusal::NoneOpen);
            }
            self.clips.push(rect);
            Ok(())
        }
        fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
            self.clips.pop().map(|_| ()).ok_or(GuiClipRefusal::NoneOpen)
        }
    }

    impl Recorder {
        fn show(&mut self, rect: [f32; 4]) {
            let mut clips = self.clips.iter();
            if let Some(rect) = clips.try_fold(rect, |rect, &clip| clipped(rect, clip)) {
                self.shown.push((rect, !self.clips.is_empty()));
            }
        }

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
        let mut recorder = Recorder::default();
        draw_on(&mut recorder, map, mouse, waypoints);
        recorder
    }

    fn draw_on(
        recorder: &mut Recorder,
        map: &WorldMapScreen,
        mouse: [f32; 2],
        waypoints: &[Waypoint],
    ) {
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
        let player = Some((PLAYER_POS, Some(0.0)));
        let tiles = &mut MapTileLoader::default();
        map.render(recorder, mouse, player, waypoints, &territories, tiles);
        assert!(recorder.clips.is_empty(), "every clip is closed");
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
        assert!(frame.has("X: -800  Z: -1560"));
        let fill = guild_rgb("Testers", "TST") | HOVERED_FILL_ALPHA;
        assert!(frame.fills.iter().any(|drawn| drawn.1 == fill));
        // The waypoint is 5 pixels right of and below the middle.
        let frame = drawn(&map, [405.0, 305.0], &waypoints);
        assert!(frame.has("X: -790, Z: -1590"));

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
        let layout = Layout::new(VIEW);
        click(&mut map, layout.button(Button::ZoomIn));
        assert!((map.camera.zoom() - 0.625).abs() < 1e-9);
        click(&mut map, layout.button(Button::ZoomOut));
        assert!((map.camera.zoom() - 0.5).abs() < 1e-9);
        click(&mut map, layout.button(Button::Territories));
        assert!(!map.filter.is_shown(MapLayer::Territories));
        click(&mut map, layout.button(Button::Pois));
        assert!(!map.filter.is_shown(MapLayer::Cities));
        map.camera.jump_to(0.0, 0.0);
        click(&mut map, layout.button(Button::Center));
        assert_near(middle(&map), (-800.0, -1600.0));
        click(&mut map, layout.search);
        assert!(map.search.is_focused());
        // A right click on a button asks for no waypoint.
        let [x, y, ..] = layout.button(Button::ZoomIn);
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

    #[test]
    fn nothing_of_the_map_leaves_its_viewport() {
        // Waypoints all over, with names long enough to reach past any edge.
        let waypoints: Vec<Waypoint> = (0..900)
            .map(|n| {
                let (x, z) = (-2300 + n % 30 * 100, -3100 + n / 30 * 100);
                Waypoint::new("A rather long name", x, 0, z, WaypointKind::Custom)
            })
            .collect();
        for size in [VIEW, [480.0, 270.0], [320.0, 240.0], [427.0, 241.0]] {
            let layout = Layout::new(size);
            let [left, top, width, height] = layout.map;
            for notches in [-8.0, 0.0, 4.0, 12.0] {
                let mut map = opened();
                map.crosshair = true;
                map.zoom_by(notches);
                // Some with the player and the territory across an edge.
                for pan in [
                    [0.0, 0.0],
                    [size[0] / 2.0, 0.0],
                    [0.0, -size[1] / 2.0 + 24.0],
                ] {
                    map.set_viewport(size);
                    map.camera.drag(pan[0].into(), pan[1].into());
                    let corner = [left + width - 1.0, top + height - 1.0];
                    let mut frame = Recorder {
                        size,
                        ..Recorder::default()
                    };
                    draw_on(&mut frame, &map, corner, &waypoints);
                    let first = frame.shown.iter().position(|(_, on_map)| *on_map);
                    let last = frame.shown.iter().rposition(|(_, on_map)| *on_map);
                    let (first, last) = (first.unwrap(), last.unwrap());
                    for ([x, y, w, h], _) in &frame.shown[first..=last] {
                        let inside = *x >= left
                            && *y >= top
                            && x + w <= left + width + 0.01
                            && y + h <= top + height + 0.01;
                        assert!(inside, "{size:?} {notches} {:?}", [x, y, w, h]);
                    }
                    // Then the bars, opaque and clear of the map.
                    for (rect, _) in &frame.shown[last + 1..] {
                        assert!(!overlaps(*rect, layout.map), "{size:?} {rect:?}");
                    }
                    for bar in [layout.header, layout.footer] {
                        let fill = (bar, ui::BG_HEADER | OPAQUE);
                        assert!(frame.fills.contains(&fill));
                    }
                }
            }
        }
    }

    #[test]
    fn rects_are_cut_to_the_clip() {
        let clip = [10.0, 20.0, 100.0, 50.0];
        assert_eq!(clipped([0.0, 0.0, 500.0, 500.0], clip), Some(clip));
        let inside = [20.0, 30.0, 5.0, 5.0];
        assert_eq!(clipped(inside, clip), Some(inside));
        assert_eq!(
            clipped([5.0, 60.0, 10.0, 50.0], clip),
            Some([10.0, 60.0, 5.0, 10.0])
        );
        assert_eq!(clipped([0.0, 0.0, 10.0, 20.0], clip), None);
        assert_eq!(clipped([200.0, 30.0, 10.0, 10.0], clip), None);
    }

    #[test]
    fn the_backdrop_is_opaque_and_no_map_is_drawn_unclipped() {
        let mut frame = Recorder {
            refuses_clips: true,
            ..Recorder::default()
        };
        draw_on(&mut frame, &opened(), MIDDLE, &[]);
        let (rect, color) = frame.fills[0];
        assert_eq!((rect, color >> 24), ([0.0, 0.0, 800.0, 600.0], 0xFF));
        assert!(!frame.has("Ragni"));
        assert!(frame.has("[Esc] Close"));
    }

    #[test]
    fn the_toolbar_has_room_for_everything() {
        for size in [VIEW, [480.0, 270.0], [427.0, 240.0], [320.0, 240.0]] {
            let layout = Layout::new(size);
            let mut row = vec![layout.search];
            row.extend(Button::ALL.map(|button| layout.button(button)));
            row.push(layout.coordinates());
            for (index, rect) in row.iter().enumerate() {
                assert_eq!(clipped(*rect, layout.header), Some(*rect), "{size:?}");
                assert!(row[..index].iter().all(|other| !overlaps(*other, *rect)));
            }
            assert!(row[row.len() - 1][2] >= 80.0, "{size:?}");
            // The middle of the map is that of the window.
            let [x, y, w, h] = layout.map;
            assert_eq!([x + w / 2.0, y + h / 2.0], size.map(|n| n / 2.0));
        }
    }

    #[test]
    fn guild_colors_are_stable_distinct_and_bright() {
        let names = ["Testers", "Avicia", "The Aquarium", "Eden", "a", "b", "c"];
        let colors = names.map(|name| guild_rgb(name, "TAG"));
        for (index, color) in colors.iter().enumerate() {
            assert_eq!(*color, guild_rgb(names[index], "another tag"));
            assert!(!colors[..index].contains(color), "{}", names[index]);
            let channels = [color >> 16, color >> 8 & 0xFF, color & 0xFF];
            let (min, max) = (channels.iter().min(), channels.iter().max());
            let (min, max) = (*min.unwrap(), *max.unwrap());
            assert!((160..=245).contains(&max) && max - min >= 80, "{color:06X}");
        }
        // Pinned: it must not change from one session or build to the next.
        assert_eq!(guild_rgb("Testers", "TST"), 0x00D5_E963);
        assert_eq!(guild_rgb("", "TST"), guild_rgb("TST", ""));
        assert_eq!(guild_rgb("", ""), UNCLAIMED_RGB);
        for alpha in [FILL_ALPHA, HOVERED_FILL_ALPHA] {
            let share = f64::from(alpha >> 24) / 255.0;
            assert!((0.25..=0.35).contains(&share), "{share}");
        }
    }

    fn with_cdn_pois() -> WorldMapScreen {
        let mut map = opened();
        // North of the player, apart from each other and from the territory's name.
        let poi = |(row, (name, layer)): (i32, (&str, MapLayer))| {
            MapPoi::new(name, layer, -800, -1610 - row * 8)
        };
        let pois = [
            ("Ragni", MapLayer::Cities),
            ("Decrepit Sewers", MapLayer::Dungeons),
            ("Nest of the Grootslangs", MapLayer::Raids),
            ("Maltic", MapLayer::Places),
            ("Boss", MapLayer::BossAltars),
            ("Hollow", MapLayer::Caves),
            ("Vault", MapLayer::Banks),
            ("Anvil", MapLayer::Services),
        ];
        map.set_cdn_pois(
            pois.into_iter()
                .zip(0..)
                .map(|(p, n)| poi((n, p)))
                .collect(),
        );
        map
    }

    #[test]
    fn minor_places_appear_when_zoomed_in() {
        let mut map = with_cdn_pois();
        let shown = |map: &WorldMapScreen, zoom| -> Vec<String> {
            let markers = map.shown_markers(&[], zoom).skip(builtin_map_pois().len());
            markers.map(|marker| marker.name.to_owned()).collect()
        };
        // Ragni is the built-in one.
        assert_eq!(shown(&map, 0.04).len(), 2);
        let wide = shown(&map, 0.15);
        assert!(wide.contains(&"Maltic".into()) && wide.contains(&"Boss".into()));
        assert!(!wide.contains(&"Hollow".into()));
        assert!(!shown(&map, 0.5).contains(&"Hollow".into()));
        assert!(shown(&map, 1.0).contains(&"Hollow".into()));
        assert!(!shown(&map, 1.0).contains(&"Vault".into()));
        assert_eq!(shown(&map, 2.0).len(), 7);

        let has = |frame: &Recorder, name: &str| frame.texts.iter().any(|text| text == name);
        let frame = drawn(&map, [20.0, 100.0], &[]);
        assert!(has(&frame, "Decrepit Sewers") && !has(&frame, "Vault"));
        map.zoom_by(8.0);
        let frame = drawn(&map, [20.0, 100.0], &[]);
        assert!(has(&frame, "Vault") && has(&frame, "Anvil"));
        // The toggle hides them all.
        map.key_pressed("key.keyboard.p", None);
        assert_eq!(map.shown_markers(&[], 8.0).count(), 0);
        // A search finds them at any zoom.
        let mut map = with_cdn_pois();
        map.search.focus();
        type_text(&mut map, "vault");
        assert_eq!(map.shown_markers(&[], 0.04).count(), 1);
        assert!(map.search_jump(&[], &TerritoryIndex::default()));
        assert_near(middle(&map), (-800.0, -1658.0));
    }

    #[test]
    fn cdn_places_add_to_the_built_in_ones() {
        let mut map = opened();
        let builtin = map.pois.clone();
        // As `WynntilsApi::pois` lists them, the built-in ones included.
        let mut pois = builtin.clone();
        pois.push(MapPoi::new("Hollow", MapLayer::Caves, 1, 2));
        for _ in 0..2 {
            map.set_cdn_pois(pois.clone());
            assert_eq!(map.pois, pois);
        }
        map.set_cdn_pois(Vec::new());
        assert_eq!(map.pois, builtin);
    }

    #[test]
    fn toggles_show_their_state() {
        let mut map = opened();
        let pills = |map: &WorldMapScreen| {
            let frame = drawn(map, MIDDLE, &[]);
            let active = frame.fills.iter().filter(|f| f.1 == ui::PILL_ACTIVE_BG);
            active.count()
        };
        assert_eq!(pills(&map), 2);
        map.key_pressed("key.keyboard.t", None);
        assert_eq!(pills(&map), 1);
        map.key_pressed("key.keyboard.p", None);
        assert_eq!(pills(&map), 0);
    }
}
