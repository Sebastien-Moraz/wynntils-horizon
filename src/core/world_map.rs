//! The fullscreen world map: its camera, layer filter, search, mouse handling, and the per-frame
//! plan a screen adapter draws.
//!
//! World positions are in blocks and screen positions in GUI pixels from the top left corner. The
//! map is north up: +x goes right and +z goes down.

use crate::core::waypoints::{Waypoint, WaypointKind, WaypointStore, builtin_pois};

/// How much one wheel notch or key press zooms.
const ZOOM_STEP: f64 = 1.25;
/// Zoom levels in pixels per block.
const DEFAULT_ZOOM: f64 = 0.5;
const DEFAULT_MIN_ZOOM: f64 = 0.04;
const DEFAULT_MAX_ZOOM: f64 = 8.0;
/// How fast eased motions close in on their target, per second.
const EASE_RATE: f64 = 14.0;
/// Speed of a full keyboard or stick pan, in pixels per second.
const PAN_SPEED: f64 = 600.0;
/// Wheel notches per second of a full keyboard or trigger zoom.
const ZOOM_SPEED: f64 = 8.0;
/// Longest frame that is simulated, in seconds, so that a hitch does not throw the map away.
const MAX_FRAME: f64 = 0.1;
/// Stick positions closer to the center than this are ignored.
const STICK_DEADZONE: f64 = 0.15;
/// How far a pressed mouse must travel to drag the map rather than click, in pixels.
const DRAG_THRESHOLD: f64 = 4.0;
/// Radius around an icon's center that can be clicked, in pixels.
const ICON_RADIUS: f64 = 8.0;
/// Where the map looks before it knows the player's position.
const DEFAULT_CENTER: (f64, f64) = (-360.0, -3000.0);
/// How far apart, in blocks, two sources may put the same city or place: they are wide, and so
/// are the opinions on where their middle is.
const SAME_PLACE: f64 = 128.0;
/// The same for anything else, of which there may be two next to each other.
const SAME_SPOT: f64 = 4.0;

/// The size of the map on screen, in GUI pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
}

/// A rectangle of the world, in blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldRect {
    pub min_x: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_z: f64,
}

impl WorldRect {
    /// The mapped part of Wynncraft.
    pub const WYNNCRAFT: Self = Self {
        min_x: -2400.0,
        min_z: -6600.0,
        max_x: 1650.0,
        max_z: -150.0,
    };

    /// The rectangle covering two opposite corner blocks, in any order.
    pub fn from_blocks(a: (i32, i32), b: (i32, i32)) -> Self {
        Self {
            min_x: f64::from(a.0.min(b.0)),
            min_z: f64::from(a.1.min(b.1)),
            max_x: f64::from(a.0.max(b.0)) + 1.0,
            max_z: f64::from(a.1.max(b.1)) + 1.0,
        }
    }

    pub fn contains(&self, x: f64, z: f64) -> bool {
        (self.min_x..self.max_x).contains(&x) && (self.min_z..self.max_z).contains(&z)
    }

    fn include(&mut self, x: f64, z: f64) {
        self.min_x = self.min_x.min(x);
        self.min_z = self.min_z.min(z);
        self.max_x = self.max_x.max(x);
        self.max_z = self.max_z.max(z);
    }
}

/// A screen point, relative to the viewport's center, that shows the same place while zooming.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ZoomAnchor {
    offset: (f64, f64),
    world: (f64, f64),
}

/// Which part of the world is on screen. Zooms and moves ease over successive
/// [`update`](Self::update)s; drags are immediate.
#[derive(Clone, Debug, PartialEq)]
pub struct MapCamera {
    center_x: f64,
    center_z: f64,
    zoom: f64,
    target_zoom: f64,
    min_zoom: f64,
    max_zoom: f64,
    viewport: Viewport,
    /// The center never leaves this area.
    bounds: WorldRect,
    anchor: Option<ZoomAnchor>,
    /// Where the center is gliding to.
    glide: Option<(f64, f64)>,
    /// Keyboard and gamepad pan, in pixels per second.
    velocity: (f64, f64),
}

impl MapCamera {
    pub fn new(viewport: Viewport) -> Self {
        Self {
            center_x: DEFAULT_CENTER.0,
            center_z: DEFAULT_CENTER.1,
            zoom: DEFAULT_ZOOM,
            target_zoom: DEFAULT_ZOOM,
            min_zoom: DEFAULT_MIN_ZOOM,
            max_zoom: DEFAULT_MAX_ZOOM,
            viewport,
            bounds: WorldRect::WYNNCRAFT,
            anchor: None,
            glide: None,
            velocity: (0.0, 0.0),
        }
    }

    /// The world x at the center of the screen.
    pub fn center_x(&self) -> f64 {
        self.center_x
    }

    /// The world z at the center of the screen.
    pub fn center_z(&self) -> f64 {
        self.center_z
    }

    /// Pixels per block.
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn min_zoom(&self) -> f64 {
        self.min_zoom
    }

    pub fn max_zoom(&self) -> f64 {
        self.max_zoom
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// Resizes the screen around the same center. Ignores an empty size, as of a minimized window.
    pub fn set_viewport(&mut self, viewport: Viewport) {
        if is_positive(viewport.width) && is_positive(viewport.height) {
            self.viewport = viewport;
        }
    }

    /// Changes the zoom range, moving the zoom into it. Ignores an empty or non-positive range.
    pub fn set_zoom_range(&mut self, min: f64, max: f64) {
        if is_positive(min) && is_positive(max) && min <= max {
            self.min_zoom = min;
            self.max_zoom = max;
            self.zoom = self.zoom.clamp(min, max);
            self.target_zoom = self.target_zoom.clamp(min, max);
            self.anchor = None;
        }
    }

    pub fn world_to_screen(&self, x: f64, z: f64) -> (f64, f64) {
        (
            (x - self.center_x) * self.zoom + self.viewport.width / 2.0,
            (z - self.center_z) * self.zoom + self.viewport.height / 2.0,
        )
    }

    pub fn screen_to_world(&self, x: f64, y: f64) -> (f64, f64) {
        let offset = self.offset_from_center(x, y);
        (
            self.center_x + offset.0 / self.zoom,
            self.center_z + offset.1 / self.zoom,
        )
    }

    /// Moves the map with a mouse that dragged it by this many pixels.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        self.velocity = (0.0, 0.0);
        self.shift(dx, dy);
    }

    /// Zooms by wheel notches (positive zooms in), keeping the place under the cursor there.
    ///
    /// The place only slides when the camera is stopped by the edge of the world.
    pub fn zoom_at(&mut self, x: f64, y: f64, notches: f64) {
        if !(x.is_finite() && y.is_finite() && notches.is_finite()) {
            return;
        }
        self.glide = None;
        self.scale_target(notches);
        self.anchor = Some(ZoomAnchor {
            offset: self.offset_from_center(x, y),
            world: self.screen_to_world(x, y),
        });
    }

    /// Zooms around the center of the screen by wheel notches.
    pub fn zoom_by(&mut self, notches: f64) {
        if notches.is_finite() {
            self.anchor = None;
            self.scale_target(notches);
        }
    }

    /// Glides to a place, which may lie outside the usual world bounds.
    pub fn center_on(&mut self, x: f64, z: f64) {
        if x.is_finite() && z.is_finite() {
            self.bounds.include(x, z);
            self.anchor = None;
            self.velocity = (0.0, 0.0);
            self.glide = Some((x, z));
        }
    }

    /// Like [`center_on`](Self::center_on), without the animation.
    pub fn jump_to(&mut self, x: f64, z: f64) {
        self.center_on(x, z);
        if let Some((x, z)) = self.glide.take() {
            (self.center_x, self.center_z) = (x, z);
        }
    }

    /// Whether a zoom, glide or pan is still under way.
    pub fn is_moving(&self) -> bool {
        self.zoom != self.target_zoom || self.glide.is_some() || self.velocity != (0.0, 0.0)
    }

    /// Advances the camera by a frame of `dt` seconds with the held keys or sticks.
    pub fn update(&mut self, dt: f64, input: MapInput) {
        if !is_positive(dt) {
            return;
        }
        let dt = dt.min(MAX_FRAME);
        // The part of the way to the target that is left after this frame.
        let left = (-EASE_RATE * dt).exp();

        if input.zoom != 0.0 {
            self.zoom_by(input.zoom * ZOOM_SPEED * dt);
        }
        self.ease_zoom(left);

        let wanted = (input.pan_x * PAN_SPEED, input.pan_y * PAN_SPEED);
        self.velocity.0 = wanted.0 + (self.velocity.0 - wanted.0) * left;
        self.velocity.1 = wanted.1 + (self.velocity.1 - wanted.1) * left;
        if wanted == (0.0, 0.0) && self.velocity.0.hypot(self.velocity.1) < 1.0 {
            self.velocity = (0.0, 0.0);
        }
        if self.velocity != (0.0, 0.0) {
            // Panning right moves the map left.
            self.shift(-self.velocity.0 * dt, -self.velocity.1 * dt);
        }

        if let Some((x, z)) = self.glide {
            self.center_x = x + (self.center_x - x) * left;
            self.center_z = z + (self.center_z - z) * left;
            let pixels_away = (self.center_x - x).hypot(self.center_z - z) * self.zoom;
            if pixels_away < 0.25 {
                (self.center_x, self.center_z) = (x, z);
                self.glide = None;
            }
        }
    }

    /// Ends every animation where it is.
    fn halt(&mut self) {
        self.target_zoom = self.zoom;
        self.anchor = None;
        self.glide = None;
        self.velocity = (0.0, 0.0);
    }

    fn offset_from_center(&self, x: f64, y: f64) -> (f64, f64) {
        (
            x - self.viewport.width / 2.0,
            y - self.viewport.height / 2.0,
        )
    }

    fn scale_target(&mut self, notches: f64) {
        self.target_zoom =
            (self.target_zoom * ZOOM_STEP.powf(notches)).clamp(self.min_zoom, self.max_zoom);
    }

    fn shift(&mut self, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        self.glide = None;
        self.center_x -= dx / self.zoom;
        self.center_z -= dy / self.zoom;
        // The anchored place moves along with the map.
        if let Some(anchor) = &mut self.anchor {
            anchor.offset.0 += dx;
            anchor.offset.1 += dy;
        }
        self.keep_in_bounds();
    }

    fn ease_zoom(&mut self, left: f64) {
        if self.zoom == self.target_zoom {
            self.anchor = None;
            return;
        }
        // Eased as a ratio, so that zooming in and out look alike.
        let ratio = self.zoom / self.target_zoom;
        self.zoom = if (ratio - 1.0).abs() < 1e-3 {
            self.target_zoom
        } else {
            self.target_zoom * ratio.powf(left)
        };
        if let Some(anchor) = self.anchor {
            self.center_x = anchor.world.0 - anchor.offset.0 / self.zoom;
            self.center_z = anchor.world.1 - anchor.offset.1 / self.zoom;
            self.keep_in_bounds();
        }
    }

    fn keep_in_bounds(&mut self) {
        let x = self.center_x.clamp(self.bounds.min_x, self.bounds.max_x);
        let z = self.center_z.clamp(self.bounds.min_z, self.bounds.max_z);
        if (x, z) == (self.center_x, self.center_z) {
            return;
        }
        (self.center_x, self.center_z) = (x, z);
        // Go on zooming around what is under the cursor now, rather than jump back to the old
        // place once there is room again.
        if let Some(anchor) = &mut self.anchor {
            anchor.world = (
                x + anchor.offset.0 / self.zoom,
                z + anchor.offset.1 / self.zoom,
            );
        }
    }
}

fn is_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

/// The map keys that are held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapKeys {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub zoom_in: bool,
    pub zoom_out: bool,
}

/// Held pan and zoom controls. Axes go from -1 to 1; positive is right, down and zooming in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MapInput {
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
}

impl MapInput {
    pub fn from_keys(keys: MapKeys) -> Self {
        let axis = |minus: bool, plus: bool| f64::from(i8::from(plus) - i8::from(minus));
        Self::new(
            axis(keys.left, keys.right),
            axis(keys.up, keys.down),
            axis(keys.zoom_out, keys.zoom_in),
        )
    }

    /// Reads a stick (positive y is down) and a zoom axis, such as the difference of the triggers.
    pub fn from_gamepad(stick_x: f64, stick_y: f64, zoom: f64) -> Self {
        let live = |value: f64| {
            // Starts at 0 on the edge of the dead zone, so that there is no jump.
            ((value - STICK_DEADZONE) / (1.0 - STICK_DEADZONE)).max(0.0)
        };
        let tilt = stick_x.hypot(stick_y);
        let scale = if tilt > 0.0 { live(tilt) / tilt } else { 0.0 };
        Self::new(
            stick_x * scale,
            stick_y * scale,
            live(zoom.abs()) * zoom.signum(),
        )
    }

    /// The keyboard and the gamepad together.
    pub fn combine(self, other: Self) -> Self {
        Self::new(
            self.pan_x + other.pan_x,
            self.pan_y + other.pan_y,
            self.zoom + other.zoom,
        )
    }

    /// Limits the pan to a length of 1, so that diagonals are not faster.
    fn new(pan_x: f64, pan_y: f64, zoom: f64) -> Self {
        let finite = |value: f64| if value.is_finite() { value } else { 0.0 };
        let (pan_x, pan_y) = (finite(pan_x), finite(pan_y));
        let length = pan_x.hypot(pan_y).max(1.0);
        Self {
            pan_x: pan_x / length,
            pan_y: pan_y / length,
            zoom: finite(zoom).clamp(-1.0, 1.0),
        }
    }
}

/// A kind of thing on the map that can be shown or hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapLayer {
    Cities,
    Dungeons,
    Raids,
    Banks,
    Caves,
    BossAltars,
    Lootruns,
    /// The player's waypoints, along with the tracked quest's and the last death's.
    CustomWaypoints,
    Territories,
    /// Provinces, towns and other named areas that aren't cities.
    Places,
    /// Crafting stations.
    Professions,
    Merchants,
    /// What else is found in towns, such as blacksmiths and identifiers.
    Services,
    FastTravel,
    GrindSpots,
    Shrines,
    TimeTrials,
    WorldEvents,
}

impl MapLayer {
    pub const ALL: [Self; 18] = [
        Self::Cities,
        Self::Dungeons,
        Self::Raids,
        Self::Banks,
        Self::Caves,
        Self::BossAltars,
        Self::Lootruns,
        Self::CustomWaypoints,
        Self::Territories,
        Self::Places,
        Self::Professions,
        Self::Merchants,
        Self::Services,
        Self::FastTravel,
        Self::GrindSpots,
        Self::Shrines,
        Self::TimeTrials,
        Self::WorldEvents,
    ];

    /// The layer's name, as shown to the player and matched by the search.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cities => "Cities",
            Self::Dungeons => "Dungeons",
            Self::Raids => "Raids",
            Self::Banks => "Banks",
            Self::Caves => "Caves",
            Self::BossAltars => "Boss Altars",
            Self::Lootruns => "Lootruns",
            Self::CustomWaypoints => "Waypoints",
            Self::Territories => "Territories",
            Self::Places => "Places",
            Self::Professions => "Professions",
            Self::Merchants => "Merchants",
            Self::Services => "Services",
            Self::FastTravel => "Fast Travel",
            Self::GrindSpots => "Grind Spots",
            Self::Shrines => "Shrines",
            Self::TimeTrials => "Time Trials",
            Self::WorldEvents => "World Events",
        }
    }

    /// The color (0xAARRGGBB) of the layer's icons.
    pub fn color(self) -> u32 {
        match self {
            Self::Cities => WaypointKind::Poi.default_color(),
            Self::Dungeons => 0xFFFF_5555,
            Self::Raids => 0xFFAA_00AA,
            Self::Banks => 0xFFFF_FF55,
            Self::Caves => 0xFFAA_AAAA,
            Self::BossAltars => 0xFFFF_AA00,
            Self::Lootruns => 0xFF55_FF55,
            Self::CustomWaypoints => WaypointKind::Custom.default_color(),
            Self::Territories => 0xFF55_55FF,
            Self::Places => 0xFFDD_DDDD,
            Self::Professions => 0xFFC6_8A4E,
            Self::Merchants => 0xFF00_AA00,
            Self::Services => 0xFF00_AAAA,
            Self::FastTravel => 0xFF7F_C8FF,
            Self::GrindSpots => 0xFFAA_0000,
            Self::Shrines => 0xFFFF_55FF,
            Self::TimeTrials => 0xFFFF_7F50,
            Self::WorldEvents => 0xFF00_FFAA,
        }
    }

    fn bit(self) -> u32 {
        1 << self as u16
    }
}

/// Which layers are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoiFilter {
    shown: u32,
}

impl Default for PoiFilter {
    fn default() -> Self {
        Self::all()
    }
}

impl PoiFilter {
    pub fn all() -> Self {
        MapLayer::ALL
            .into_iter()
            .fold(Self::none(), |filter, layer| Self {
                shown: filter.shown | layer.bit(),
            })
    }

    pub fn none() -> Self {
        Self { shown: 0 }
    }

    pub fn is_shown(self, layer: MapLayer) -> bool {
        self.shown & layer.bit() != 0
    }

    pub fn set(&mut self, layer: MapLayer, shown: bool) {
        if shown {
            self.shown |= layer.bit();
        } else {
            self.shown &= !layer.bit();
        }
    }

    /// Shows a hidden layer or hides a shown one. Returns whether it is now shown.
    pub fn toggle(&mut self, layer: MapLayer) -> bool {
        self.shown ^= layer.bit();
        self.is_shown(layer)
    }
}

/// A fixed place on the map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapPoi {
    pub name: String,
    pub layer: MapLayer,
    pub x: i32,
    pub z: i32,
    /// The height, where the source gives one.
    pub y: Option<i32>,
    /// The combat level it is meant for, or the lowest.
    pub level: Option<u32>,
}

impl MapPoi {
    pub fn new(name: impl Into<String>, layer: MapLayer, x: i32, z: i32) -> Self {
        Self {
            name: name.into(),
            layer,
            x,
            z,
            y: None,
            level: None,
        }
    }

    /// Whether both are the same place, as two sources give it.
    fn is_same_as(&self, other: &Self) -> bool {
        let reach = match self.layer {
            MapLayer::Cities | MapLayer::Places => SAME_PLACE,
            _ => SAME_SPOT,
        };
        let apart = |a: i32, b: i32| f64::from(a) - f64::from(b);
        self.layer == other.layer
            && apart(self.x, other.x).hypot(apart(self.z, other.z)) <= reach
            && self.name.eq_ignore_ascii_case(&other.name)
    }
}

/// The places every map has, even without a connection: the major cities.
pub fn builtin_map_pois() -> Vec<MapPoi> {
    builtin_pois()
        .into_iter()
        .map(|wp| MapPoi {
            y: Some(wp.y),
            ..MapPoi::new(wp.name, MapLayer::Cities, wp.x, wp.z)
        })
        .collect()
}

/// Adds places from another source. One already known stays where it is, and only gets the height
/// and the level it lacks.
pub fn merge_pois(known: &mut Vec<MapPoi>, others: impl IntoIterator<Item = MapPoi>) {
    for other in others {
        match known.iter_mut().find(|poi| poi.is_same_as(&other)) {
            Some(poi) => {
                poi.y = poi.y.or(other.y);
                poi.level = poi.level.or(other.level);
            }
            None => known.push(other),
        }
    }
}

/// A guild territory.
#[derive(Clone, Debug, PartialEq)]
pub struct MapTerritory {
    pub name: String,
    /// The owner's name and tag, both empty when nobody holds the territory.
    pub guild: String,
    pub guild_tag: String,
    /// 0xAARRGGBB.
    pub color: u32,
    pub area: WorldRect,
}

/// Something on the map that can be selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapTarget {
    /// An index into [`WorldMap::pois`].
    Poi(usize),
    /// The custom waypoint with this name.
    Custom(String),
    Quest,
    Death,
    /// An index into [`WorldMap::territories`].
    Territory(usize),
}

/// A [`MapTarget`] shown as an icon, borrowed so that drawing allocates no names.
#[derive(Clone, Copy)]
enum IconKey<'a> {
    Poi(usize),
    Custom(&'a str),
    Quest,
    Death,
}

impl IconKey<'_> {
    fn is(self, target: Option<&MapTarget>) -> bool {
        match (self, target) {
            (Self::Poi(index), Some(MapTarget::Poi(other))) => index == *other,
            (Self::Custom(name), Some(MapTarget::Custom(other))) => name == other,
            (Self::Quest, Some(MapTarget::Quest)) | (Self::Death, Some(MapTarget::Death)) => true,
            _ => false,
        }
    }

    fn to_target(self) -> MapTarget {
        match self {
            Self::Poi(index) => MapTarget::Poi(index),
            Self::Custom(name) => MapTarget::Custom(name.to_owned()),
            Self::Quest => MapTarget::Quest,
            Self::Death => MapTarget::Death,
        }
    }
}

struct Icon<'a> {
    key: IconKey<'a>,
    name: &'a str,
    layer: MapLayer,
    color: u32,
    screen: (f64, f64),
}

/// The words of a search, lowercase. All must appear somewhere in a place's texts.
#[derive(Clone, Debug, Default)]
struct SearchTerms(Vec<String>);

impl SearchTerms {
    fn parse(query: &str) -> Self {
        Self(query.split_whitespace().map(str::to_lowercase).collect())
    }

    fn matches(&self, texts: &[&str]) -> bool {
        if self.0.is_empty() {
            return true;
        }
        let texts: Vec<String> = texts.iter().map(|text| text.to_lowercase()).collect();
        self.0
            .iter()
            .all(|term| texts.iter().any(|text| text.contains(term)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    /// Drags the map and selects.
    Primary,
    /// Places and removes custom waypoints.
    Secondary,
}

/// What releasing a mouse button did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapEvent {
    Selected(MapTarget),
    /// An empty place was clicked.
    Deselected,
    /// A custom waypoint with this name was added to the store.
    WaypointPlaced(String),
    /// The custom waypoint with this name was removed from the store.
    WaypointRemoved(String),
}

#[derive(Clone, Copy, Debug)]
struct Press {
    button: MouseButton,
    /// Where the mouse was pressed or, once dragging, last seen.
    from: (f64, f64),
    dragging: bool,
}

/// The player's position and view direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPlayer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Minecraft's yaw in degrees: 0 is south and 90 is west.
    pub yaw: f32,
}

/// The state of the fullscreen map. The screen adapter feeds it input and draws its
/// [`render_plan`](Self::render_plan).
///
/// Waypoints stay in the [`WaypointStore`], which is passed to the methods that need it. The
/// caller must save the store after a [`MapEvent::WaypointPlaced`] or
/// [`WaypointRemoved`](MapEvent::WaypointRemoved).
#[derive(Clone, Debug)]
pub struct WorldMap {
    camera: MapCamera,
    filter: PoiFilter,
    open: bool,
    pois: Vec<MapPoi>,
    territories: Vec<MapTerritory>,
    /// Whether each POI and territory matches the search; kept so frames need not search again.
    poi_matches: Vec<bool>,
    territory_matches: Vec<bool>,
    search: String,
    terms: SearchTerms,
    player: Option<MapPlayer>,
    selection: Option<MapTarget>,
    cursor: Option<(f64, f64)>,
    press: Option<Press>,
}

impl WorldMap {
    /// A closed map of the major cities.
    pub fn new(viewport: Viewport) -> Self {
        let mut map = Self {
            camera: MapCamera::new(viewport),
            filter: PoiFilter::default(),
            open: false,
            pois: Vec::new(),
            territories: Vec::new(),
            poi_matches: Vec::new(),
            territory_matches: Vec::new(),
            search: String::new(),
            terms: SearchTerms::default(),
            player: None,
            selection: None,
            cursor: None,
            press: None,
        };
        map.set_pois(builtin_map_pois());
        map
    }

    /// Opens the map on the player, if known, and otherwise where it was left.
    pub fn open(&mut self, viewport: Viewport, player: Option<MapPlayer>) {
        self.open = true;
        self.camera.set_viewport(viewport);
        self.set_player(player);
        if let Some(player) = self.player {
            self.camera.jump_to(player.x, player.z);
        }
    }

    /// Closes the map, dropping the search, the selection and any motion. Keeps the filter and
    /// the zoom.
    pub fn close(&mut self) {
        self.open = false;
        self.camera.halt();
        self.press = None;
        self.cursor = None;
        self.selection = None;
        self.set_search("");
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn camera(&self) -> &MapCamera {
        &self.camera
    }

    pub fn camera_mut(&mut self) -> &mut MapCamera {
        &mut self.camera
    }

    pub fn filter(&self) -> PoiFilter {
        self.filter
    }

    pub fn filter_mut(&mut self) -> &mut PoiFilter {
        &mut self.filter
    }

    pub fn pois(&self) -> &[MapPoi] {
        &self.pois
    }

    /// Replaces the fixed places. The selected one stays selected if it is still there.
    pub fn set_pois(&mut self, pois: Vec<MapPoi>) {
        if let Some(MapTarget::Poi(index)) = self.selection {
            let old = self.pois.get(index);
            // Its height and level may only be known now.
            self.selection = pois
                .iter()
                .position(|poi| {
                    old.is_some_and(|old| {
                        (poi.layer, poi.x, poi.z) == (old.layer, old.x, old.z)
                            && poi.name == old.name
                    })
                })
                .map(MapTarget::Poi);
        }
        self.pois = pois;
        self.match_pois();
    }

    pub fn territories(&self) -> &[MapTerritory] {
        &self.territories
    }

    /// Replaces the territories. The selected one stays selected, even under a new owner.
    pub fn set_territories(&mut self, territories: Vec<MapTerritory>) {
        if let Some(MapTarget::Territory(index)) = self.selection {
            let old = self.territories.get(index).map(|old| &old.name);
            self.selection = territories
                .iter()
                .position(|territory| Some(&territory.name) == old)
                .map(MapTarget::Territory);
        }
        self.territories = territories;
        self.match_territories();
    }

    /// Updates the player's position. An invalid one counts as unknown.
    pub fn set_player(&mut self, player: Option<MapPlayer>) {
        self.player = player.filter(|player| player.x.is_finite() && player.z.is_finite());
    }

    /// Glides to the player. `false` if their position is unknown.
    pub fn center_on_player(&mut self) -> bool {
        if let Some(player) = self.player {
            self.camera.center_on(player.x, player.z);
        }
        self.player.is_some()
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    /// Shows only the places whose name, layer or guild contain every word of the query, ignoring
    /// case. The selected place is shown regardless.
    pub fn set_search(&mut self, query: &str) {
        if self.search != query {
            query.clone_into(&mut self.search);
            self.terms = SearchTerms::parse(query);
            self.match_pois();
            self.match_territories();
        }
    }

    pub fn selection(&self) -> Option<&MapTarget> {
        self.selection.as_ref()
    }

    /// Advances the camera by a frame of `dt` seconds.
    pub fn update(&mut self, dt: f64, input: MapInput) {
        if self.open {
            self.camera.update(dt, input);
        }
    }

    /// Zooms at the cursor by wheel notches; positive zooms in.
    pub fn mouse_scrolled(&mut self, x: f64, y: f64, notches: f64) {
        if self.open {
            self.camera.zoom_at(x, y, notches);
        }
    }

    pub fn mouse_pressed(&mut self, button: MouseButton, x: f64, y: f64) {
        // A second button does not take over from the first.
        if self.open && self.press.is_none() {
            self.cursor = Some((x, y));
            self.press = Some(Press {
                button,
                from: (x, y),
                dragging: false,
            });
        }
    }

    pub fn mouse_moved(&mut self, x: f64, y: f64) {
        if !self.open {
            return;
        }
        self.cursor = Some((x, y));
        let Some(press) = &mut self.press else {
            return;
        };
        let (dx, dy) = (x - press.from.0, y - press.from.1);
        if !press.dragging && dx.hypot(dy) < DRAG_THRESHOLD {
            return;
        }
        press.dragging = true;
        press.from = (x, y);
        if press.button == MouseButton::Primary {
            self.camera.drag(dx, dy);
        }
    }

    /// Ends a drag, or clicks if the mouse stayed in place.
    ///
    /// A primary click selects what is under the cursor. A secondary click removes the custom
    /// waypoint there, or else places one.
    pub fn mouse_released(
        &mut self,
        button: MouseButton,
        x: f64,
        y: f64,
        store: &mut WaypointStore,
    ) -> Option<MapEvent> {
        if self.press?.button != button {
            return None;
        }
        self.mouse_moved(x, y);
        if self.press.take()?.dragging {
            return None;
        }
        Some(match button {
            MouseButton::Primary => {
                self.selection = self.hit_test(x, y, store);
                match &self.selection {
                    Some(target) => MapEvent::Selected(target.clone()),
                    None => MapEvent::Deselected,
                }
            }
            MouseButton::Secondary => self.toggle_waypoint(x, y, store),
        })
    }

    /// What a click at a screen position selects: the closest icon in reach, or else the
    /// territory there.
    pub fn hit_test(&self, x: f64, y: f64, store: &WaypointStore) -> Option<MapTarget> {
        self.closest_icon(x, y, store, |_| true)
            .map(IconKey::to_target)
            .or_else(|| {
                let (x, z) = self.camera.screen_to_world(x, y);
                self.shown_territories()
                    .filter(|(_, territory)| territory.area.contains(x, z))
                    // The last one is drawn on top.
                    .last()
                    .map(|(index, _)| MapTarget::Territory(index))
            })
    }

    /// Everything to draw this frame, except the map's background.
    pub fn render_plan<'a>(&'a self, store: &'a WaypointStore) -> MapRenderPlan<'a> {
        let camera = &self.camera;
        let viewport = camera.viewport;
        let selection = self.selection.as_ref();
        // Nothing is hovered while the map is dragged.
        let hovered = self
            .cursor
            .filter(|_| !self.press.is_some_and(|press| press.dragging))
            .and_then(|(x, y)| self.hit_test(x, y, store));
        let hovered = hovered.as_ref();
        let on_screen = |(x, y): (f64, f64)| {
            (-ICON_RADIUS..=viewport.width + ICON_RADIUS).contains(&x)
                && (-ICON_RADIUS..=viewport.height + ICON_RADIUS).contains(&y)
        };

        let territories = self
            .shown_territories()
            .filter_map(|(index, territory)| {
                let area = territory.area;
                let (left, top) = camera.world_to_screen(area.min_x, area.min_z);
                let (right, bottom) = camera.world_to_screen(area.max_x, area.max_z);
                let visible =
                    right > 0.0 && bottom > 0.0 && left < viewport.width && top < viewport.height;
                let target = MapTarget::Territory(index);
                visible.then(|| PlannedTerritory {
                    territory,
                    left,
                    top,
                    right,
                    bottom,
                    selected: selection == Some(&target),
                    hovered: hovered == Some(&target),
                })
            })
            .collect();

        let pois = self
            .shown_icons(store)
            .filter(|icon| on_screen(icon.screen))
            .map(|icon| PlannedPoi {
                name: icon.name,
                layer: icon.layer,
                color: icon.color,
                x: icon.screen.0,
                y: icon.screen.1,
                selected: icon.key.is(selection),
                hovered: icon.key.is(hovered),
            })
            .collect();

        let player = self.player.map(|player| {
            let screen = camera.world_to_screen(player.x, player.z);
            PlannedPlayer {
                x: screen.0,
                y: screen.1,
                heading: heading(player.yaw),
                on_screen: on_screen(screen),
            }
        });

        MapRenderPlan {
            viewport,
            center_x: camera.center_x,
            center_z: camera.center_z,
            zoom: camera.zoom,
            territories,
            pois,
            player,
        }
    }

    fn match_pois(&mut self) {
        self.poi_matches = self
            .pois
            .iter()
            .map(|poi| self.terms.matches(&[&poi.name, poi.layer.label()]))
            .collect();
    }

    fn match_territories(&mut self) {
        self.territory_matches = self
            .territories
            .iter()
            .map(|territory| {
                self.terms.matches(&[
                    &territory.name,
                    &territory.guild,
                    &territory.guild_tag,
                    MapLayer::Territories.label(),
                ])
            })
            .collect();
    }

    fn shown_territories(&self) -> impl Iterator<Item = (usize, &MapTerritory)> {
        let layer_shown = self.filter.is_shown(MapLayer::Territories);
        self.territories
            .iter()
            .enumerate()
            .zip(&self.territory_matches)
            .filter(move |((index, _), matches)| {
                layer_shown && (**matches || self.selection == Some(MapTarget::Territory(*index)))
            })
            .map(|(territory, _)| territory)
    }

    /// The icons that pass the filter and the search, on screen or not, in drawing order.
    fn shown_icons<'a>(&'a self, store: &'a WaypointStore) -> impl Iterator<Item = Icon<'a>> {
        let selection = self.selection.as_ref();
        let pois = self
            .pois
            .iter()
            .zip(&self.poi_matches)
            .enumerate()
            .filter(move |(index, (poi, matches))| {
                self.filter.is_shown(poi.layer) && (**matches || IconKey::Poi(*index).is(selection))
            })
            .map(|(index, (poi, _))| Icon {
                key: IconKey::Poi(index),
                name: &poi.name,
                layer: poi.layer,
                color: poi.layer.color(),
                screen: self.block_to_screen(poi.x, poi.z),
            });

        let layer = MapLayer::CustomWaypoints;
        let special =
            |waypoint: &'a Option<Waypoint>, key| waypoint.iter().map(move |wp| (key, wp));
        let waypoints = special(&store.death, IconKey::Death)
            .chain(special(&store.quest, IconKey::Quest))
            .chain(
                store
                    .custom
                    .iter()
                    .map(|wp| (IconKey::Custom(&wp.name), wp)),
            )
            .filter(move |(key, wp)| {
                self.filter.is_shown(layer)
                    && wp.enabled
                    && (key.is(selection) || self.terms.matches(&[&wp.name, layer.label()]))
            })
            .map(move |(key, wp)| Icon {
                key,
                name: &wp.name,
                layer,
                color: wp.color,
                screen: self.block_to_screen(wp.x, wp.z),
            });
        pois.chain(waypoints)
    }

    /// The screen position of the middle of a block.
    fn block_to_screen(&self, x: i32, z: i32) -> (f64, f64) {
        self.camera
            .world_to_screen(f64::from(x) + 0.5, f64::from(z) + 0.5)
    }

    fn closest_icon<'a>(
        &'a self,
        x: f64,
        y: f64,
        store: &'a WaypointStore,
        accepts: impl Fn(IconKey) -> bool,
    ) -> Option<IconKey<'a>> {
        let mut closest = None;
        let mut reach = ICON_RADIUS;
        for icon in self.shown_icons(store) {
            let distance = (icon.screen.0 - x).hypot(icon.screen.1 - y);
            // At the same distance, the icon drawn last is on top.
            if distance <= reach && accepts(icon.key) {
                reach = distance;
                closest = Some(icon.key);
            }
        }
        closest
    }

    fn toggle_waypoint(&mut self, x: f64, y: f64, store: &mut WaypointStore) -> MapEvent {
        let hit = self
            .closest_icon(x, y, store, |key| matches!(key, IconKey::Custom(_)))
            .map(IconKey::to_target);
        if let Some(MapTarget::Custom(name)) = hit {
            store.remove_custom(&name);
            if self.selection == Some(MapTarget::Custom(name.clone())) {
                self.selection = None;
            }
            return MapEvent::WaypointRemoved(name);
        }

        let (x, z) = self.camera.screen_to_world(x, y);
        // The map is flat, so the player's height is the best guess.
        let height = self.player.map_or(64.0, |player| player.y);
        let name = free_waypoint_name(store);
        store.add_custom(Waypoint::new(
            name.clone(),
            x.floor() as i32,
            height.floor() as i32,
            z.floor() as i32,
            WaypointKind::Custom,
        ));
        // The new waypoint must be visible, whatever the filter and the search.
        self.filter.set(MapLayer::CustomWaypoints, true);
        self.selection = Some(MapTarget::Custom(name.clone()));
        MapEvent::WaypointPlaced(name)
    }
}

/// The first `Waypoint <n>` that is not taken, since adding a taken name replaces the waypoint.
fn free_waypoint_name(store: &WaypointStore) -> String {
    let mut number = 1;
    loop {
        let name = format!("Waypoint {number}");
        if !store
            .custom
            .iter()
            .any(|wp| wp.name.eq_ignore_ascii_case(&name))
        {
            return name;
        }
        number += 1;
    }
}

/// Turns Minecraft's yaw into degrees clockwise from north, from 0 up to but excluding 360.
fn heading(yaw: f32) -> f32 {
    let heading = (yaw + 180.0).rem_euclid(360.0);
    // A tiny negative number rounds up to 360.
    if heading < 360.0 { heading } else { 0.0 }
}

/// One frame of the map: what is visible and where, in drawing order from back to front.
#[derive(Clone, Debug, PartialEq)]
pub struct MapRenderPlan<'a> {
    pub viewport: Viewport,
    /// The world position at the center of the screen, to place the background with.
    pub center_x: f64,
    pub center_z: f64,
    /// Pixels per block.
    pub zoom: f64,
    pub territories: Vec<PlannedTerritory<'a>>,
    pub pois: Vec<PlannedPoi<'a>>,
    /// `None` when the player's position is unknown.
    pub player: Option<PlannedPlayer>,
}

/// A territory's rectangle on screen, which may extend past the edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedTerritory<'a> {
    pub territory: &'a MapTerritory,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub selected: bool,
    pub hovered: bool,
}

/// A POI's or waypoint's icon, centered on a screen position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedPoi<'a> {
    pub name: &'a str,
    pub layer: MapLayer,
    /// 0xAARRGGBB.
    pub color: u32,
    pub x: f64,
    pub y: f64,
    pub selected: bool,
    pub hovered: bool,
}

/// The player's marker, centered on a screen position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedPlayer {
    pub x: f64,
    pub y: f64,
    /// Degrees clockwise from the top of the screen.
    pub heading: f32,
    pub on_screen: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Viewport = Viewport {
        width: 800.0,
        height: 600.0,
    };
    const FRAME: f64 = 1.0 / 60.0;
    const PLAYER: MapPlayer = MapPlayer {
        x: -1000.0,
        y: 70.9,
        z: -2000.0,
        yaw: 0.0,
    };

    #[track_caller]
    fn assert_near(actual: (f64, f64), expected: (f64, f64)) {
        let distance = (actual.0 - expected.0).hypot(actual.1 - expected.1);
        assert!(distance < 1e-6, "{actual:?} is not {expected:?}");
    }

    fn center(camera: &MapCamera) -> (f64, f64) {
        (camera.center_x(), camera.center_z())
    }

    fn settle(camera: &mut MapCamera) {
        for _ in 0..600 {
            camera.update(FRAME, MapInput::default());
        }
        assert!(!camera.is_moving());
    }

    /// An open map on [`PLAYER`] at one pixel per block, with only the given POIs.
    fn map(pois: Vec<MapPoi>) -> WorldMap {
        let mut map = WorldMap::new(VIEW);
        map.set_pois(pois);
        map.open(VIEW, Some(PLAYER));
        map.camera.zoom = 1.0;
        map.camera.target_zoom = 1.0;
        map
    }

    fn territory(name: &str, guild: &str, from: (i32, i32), to: (i32, i32)) -> MapTerritory {
        MapTerritory {
            name: name.to_owned(),
            guild: guild.to_owned(),
            guild_tag: guild.chars().take(3).collect(),
            color: 0xFF12_3456,
            area: WorldRect::from_blocks(from, to),
        }
    }

    fn click(
        map: &mut WorldMap,
        button: MouseButton,
        x: f64,
        y: f64,
        store: &mut WaypointStore,
    ) -> Option<MapEvent> {
        map.mouse_pressed(button, x, y);
        map.mouse_released(button, x, y, store)
    }

    fn names<'a>(plan: &MapRenderPlan<'a>) -> Vec<&'a str> {
        plan.pois.iter().map(|poi| poi.name).collect()
    }

    // Camera

    #[test]
    fn screen_and_world_positions_round_trip() {
        let mut camera = MapCamera::new(VIEW);
        camera.jump_to(-500.0, -1000.0);
        assert_near(camera.world_to_screen(-500.0, -1000.0), (400.0, 300.0));
        // East is right and south is down, at half a pixel per block.
        assert_near(camera.world_to_screen(-400.0, -900.0), (450.0, 350.0));
        assert_near(camera.screen_to_world(450.0, 350.0), (-400.0, -900.0));
    }

    #[test]
    fn zooming_keeps_the_place_under_the_cursor_on_every_frame() {
        for notches in [3.0, -3.0] {
            let mut camera = MapCamera::new(VIEW);
            let cursor = (650.0, 120.0);
            let place = camera.screen_to_world(cursor.0, cursor.1);
            camera.zoom_at(cursor.0, cursor.1, notches);
            assert_eq!(camera.zoom(), DEFAULT_ZOOM, "the zoom is eased");
            while camera.is_moving() {
                camera.update(FRAME, MapInput::default());
                assert_near(camera.world_to_screen(place.0, place.1), cursor);
            }
            let expected = DEFAULT_ZOOM * ZOOM_STEP.powf(notches);
            assert!((camera.zoom() - expected).abs() < 1e-9);
        }
    }

    #[test]
    fn scrolling_again_elsewhere_moves_the_anchor() {
        let mut camera = MapCamera::new(VIEW);
        camera.zoom_at(100.0, 100.0, 2.0);
        camera.update(FRAME, MapInput::default());
        let place = camera.screen_to_world(700.0, 500.0);
        camera.zoom_at(700.0, 500.0, 2.0);
        settle(&mut camera);
        assert_near(camera.world_to_screen(place.0, place.1), (700.0, 500.0));
        assert!((camera.zoom() - DEFAULT_ZOOM * ZOOM_STEP.powi(4)).abs() < 1e-9);
    }

    #[test]
    fn dragging_during_a_zoom_carries_the_anchor_along() {
        let mut camera = MapCamera::new(VIEW);
        let place = camera.screen_to_world(500.0, 200.0);
        camera.zoom_at(500.0, 200.0, 3.0);
        camera.update(FRAME, MapInput::default());
        camera.drag(30.0, -20.0);
        settle(&mut camera);
        assert_near(camera.world_to_screen(place.0, place.1), (530.0, 180.0));
    }

    #[test]
    fn zoom_stays_in_range() {
        let mut camera = MapCamera::new(VIEW);
        camera.zoom_at(400.0, 300.0, 1000.0);
        settle(&mut camera);
        assert_eq!(camera.zoom(), camera.max_zoom());
        camera.zoom_by(-1000.0);
        settle(&mut camera);
        assert_eq!(camera.zoom(), camera.min_zoom());

        camera.set_zoom_range(1.0, 2.0);
        assert_eq!(camera.zoom(), 1.0);
        for (min, max) in [(2.0, 1.0), (0.0, 1.0), (f64::NAN, 1.0)] {
            camera.set_zoom_range(min, max);
            assert_eq!((camera.min_zoom(), camera.max_zoom()), (1.0, 2.0));
        }
    }

    #[test]
    fn dragging_moves_the_map_with_the_mouse() {
        let mut camera = MapCamera::new(VIEW);
        let place = camera.screen_to_world(100.0, 100.0);
        camera.drag(50.0, -30.0);
        assert_near(camera.world_to_screen(place.0, place.1), (150.0, 70.0));
    }

    #[test]
    fn the_center_stays_in_the_world() {
        let mut camera = MapCamera::new(VIEW);
        camera.drag(1e9, -1e9);
        assert_eq!(center(&camera), (-2400.0, -150.0));
        // Zooming out at the opposite corner would push the center further out.
        camera.zoom_at(800.0, 0.0, -5.0);
        settle(&mut camera);
        assert_eq!(center(&camera), (-2400.0, -150.0));
    }

    #[test]
    fn centering_glides_and_may_leave_the_world() {
        let mut camera = MapCamera::new(VIEW);
        camera.center_on(5000.0, 5000.0);
        assert_eq!(center(&camera), DEFAULT_CENTER);
        let mut away = f64::INFINITY;
        while camera.is_moving() {
            camera.update(FRAME, MapInput::default());
            let now = (camera.center_x() - 5000.0).hypot(camera.center_z() - 5000.0);
            assert!(now < away);
            away = now;
        }
        assert_eq!(center(&camera), (5000.0, 5000.0));
    }

    #[test]
    fn dragging_cancels_a_glide() {
        let mut camera = MapCamera::new(VIEW);
        camera.center_on(0.0, -1000.0);
        camera.update(FRAME, MapInput::default());
        camera.drag(1.0, 0.0);
        let before = center(&camera);
        settle(&mut camera);
        assert_eq!(center(&camera), before);
    }

    #[test]
    fn held_keys_pan_smoothly() {
        let right = MapInput::from_keys(MapKeys {
            right: true,
            ..MapKeys::default()
        });
        let mut camera = MapCamera::new(VIEW);
        let start = center(&camera);
        camera.update(FRAME, right);
        let first = camera.center_x() - start.0;
        let before = camera.center_x();
        camera.update(FRAME, right);
        assert!(first > 0.0);
        assert!(camera.center_x() - before > first, "it speeds up");

        let released = camera.center_x();
        camera.update(FRAME, MapInput::default());
        assert!(camera.center_x() > released, "it coasts");
        settle(&mut camera);
        assert_eq!(camera.center_z(), start.1);
    }

    #[test]
    fn held_zoom_keeps_the_center() {
        let zoom_in = MapInput::from_keys(MapKeys {
            zoom_in: true,
            ..MapKeys::default()
        });
        let mut camera = MapCamera::new(VIEW);
        for _ in 0..10 {
            camera.update(FRAME, zoom_in);
        }
        assert!(camera.zoom() > DEFAULT_ZOOM);
        assert_eq!(center(&camera), DEFAULT_CENTER);
    }

    #[test]
    fn invalid_numbers_leave_the_camera_alone() {
        let mut camera = MapCamera::new(VIEW);
        let before = camera.clone();
        camera.drag(f64::NAN, 0.0);
        camera.zoom_at(f64::NAN, 0.0, 1.0);
        camera.zoom_at(0.0, 0.0, f64::INFINITY);
        camera.zoom_by(f64::NAN);
        camera.center_on(f64::NAN, 0.0);
        camera.jump_to(0.0, f64::INFINITY);
        camera.update(f64::NAN, MapInput::default());
        camera.update(-1.0, MapInput::default());
        camera.set_viewport(Viewport {
            width: 0.0,
            height: 600.0,
        });
        assert_eq!(camera, before);
    }

    #[test]
    fn a_long_frame_is_cut_short() {
        let input = MapInput::from_gamepad(1.0, 0.0, 0.0);
        let mut hitch = MapCamera::new(VIEW);
        let mut capped = hitch.clone();
        hitch.update(30.0, input);
        capped.update(MAX_FRAME, input);
        assert_eq!(hitch, capped);
    }

    // Input

    #[test]
    fn diagonal_and_combined_pans_are_not_faster() {
        let keys = MapInput::from_keys(MapKeys {
            right: true,
            down: true,
            ..MapKeys::default()
        });
        assert!((keys.pan_x.hypot(keys.pan_y) - 1.0).abs() < 1e-9);
        let both = keys.combine(MapInput::from_gamepad(1.0, 0.0, 1.0));
        assert!((both.pan_x.hypot(both.pan_y) - 1.0).abs() < 1e-9);
        assert_eq!(both.zoom, 1.0);

        let opposite = MapInput::from_keys(MapKeys {
            left: true,
            right: true,
            ..MapKeys::default()
        });
        assert_eq!(opposite, MapInput::default());
    }

    #[test]
    fn sticks_have_a_dead_zone() {
        assert_eq!(
            MapInput::from_gamepad(0.1, -0.1, 0.1),
            MapInput::from_gamepad(0.0, 0.0, 0.0)
        );
        let slight = MapInput::from_gamepad(0.16, 0.0, -0.16);
        assert!(slight.pan_x > 0.0 && slight.pan_x < 0.05);
        assert!(slight.zoom < 0.0 && slight.zoom > -0.05);
        let full = MapInput::from_gamepad(0.0, -1.0, -1.0);
        assert!((full.pan_y + 1.0).abs() < 1e-9 && (full.zoom + 1.0).abs() < 1e-9);
        assert_eq!(
            MapInput::from_gamepad(f64::NAN, 0.0, f64::NAN),
            MapInput::default()
        );
    }

    // Filter and search

    #[test]
    fn layers_toggle_independently() {
        for layer in MapLayer::ALL {
            let mut filter = PoiFilter::default();
            assert!(!filter.toggle(layer));
            for other in MapLayer::ALL {
                assert_eq!(filter.is_shown(other), other != layer);
            }
            assert!(filter.toggle(layer));
            assert_eq!(filter, PoiFilter::all());

            let mut only = PoiFilter::none();
            only.set(layer, true);
            only.set(layer, true);
            assert!(only.is_shown(layer));
            only.set(layer, false);
            assert_eq!(only, PoiFilter::none());
        }
    }

    #[test]
    fn hidden_layers_are_neither_drawn_nor_clicked() {
        let mut map = map(vec![
            MapPoi::new("Town", MapLayer::Cities, -1000, -2000),
            MapPoi::new("Hole", MapLayer::Caves, -900, -2000),
        ]);
        map.set_territories(vec![territory("Land", "", (-1100, -2100), (-900, -1900))]);
        let store = WaypointStore::default();
        assert_eq!(names(&map.render_plan(&store)), ["Town", "Hole"]);

        map.filter_mut().toggle(MapLayer::Cities);
        assert_eq!(names(&map.render_plan(&store)), ["Hole"]);
        assert_eq!(
            map.hit_test(400.0, 300.0, &store),
            Some(MapTarget::Territory(0))
        );
        map.filter_mut().toggle(MapLayer::Territories);
        assert!(map.render_plan(&store).territories.is_empty());
        assert_eq!(map.hit_test(400.0, 300.0, &store), None);
    }

    #[test]
    fn search_filters_every_kind_of_place() {
        let mut map = map(vec![
            MapPoi::new("Detlas", MapLayer::Cities, -1000, -2000),
            MapPoi::new("Detlas", MapLayer::Banks, -990, -2000),
            MapPoi::new("Ragni", MapLayer::Cities, -980, -2000),
        ]);
        map.set_territories(vec![
            territory("Detlas Suburbs", "Avicia", (-1000, -2000), (-990, -1990)),
            territory("Ragni", "", (-980, -2000), (-970, -1990)),
        ]);
        let mut store = WaypointStore::default();
        store.add_custom(Waypoint::new(
            "My detlas",
            -1000,
            0,
            -2000,
            WaypointKind::Custom,
        ));

        let found = |map: &WorldMap| {
            let plan = map.render_plan(&store);
            (plan.pois.len(), plan.territories.len())
        };
        for (query, expected) in [
            ("", (4, 2)),
            ("  ", (4, 2)),
            ("DETLAS", (3, 1)),
            ("detlas bank", (1, 0)),
            ("avi", (0, 1)),
            ("waypoints", (1, 0)),
            ("territories", (0, 2)),
            ("nowhere", (0, 0)),
        ] {
            map.set_search(query);
            assert_eq!(map.search(), query);
            assert_eq!(found(&map), expected, "{query:?}");
        }
        assert_eq!(map.hit_test(400.0, 300.0, &store), None);
    }

    #[test]
    fn new_places_are_searched_too() {
        let mut map = map(Vec::new());
        map.set_search("ragni");
        map.set_pois(vec![
            MapPoi::new("Ragni", MapLayer::Cities, -1000, -2000),
            MapPoi::new("Detlas", MapLayer::Cities, -1000, -2000),
        ]);
        map.set_territories(vec![territory("Detlas", "", (-1000, -2000), (-990, -1990))]);
        let store = WaypointStore::default();
        let plan = map.render_plan(&store);
        assert_eq!(names(&plan), ["Ragni"]);
        assert!(plan.territories.is_empty());
    }

    // Mouse

    #[test]
    fn a_click_selects_the_closest_icon_then_the_territory() {
        let mut map = map(vec![
            MapPoi::new("Left", MapLayer::Caves, -1000, -2000),
            MapPoi::new("Right", MapLayer::Caves, -990, -2000),
        ]);
        map.set_territories(vec![territory("Land", "", (-1100, -2100), (-900, -1900))]);
        let mut store = WaypointStore::default();
        for (x, expected) in [
            (403.0, MapTarget::Poi(0)),
            (407.0, MapTarget::Poi(1)),
            (450.0, MapTarget::Territory(0)),
        ] {
            assert_eq!(
                click(&mut map, MouseButton::Primary, x, 300.0, &mut store),
                Some(MapEvent::Selected(expected.clone()))
            );
            assert_eq!(map.selection(), Some(&expected));
        }
        assert_eq!(
            click(&mut map, MouseButton::Primary, 5.0, 5.0, &mut store),
            Some(MapEvent::Deselected)
        );
        assert_eq!(map.selection(), None);
    }

    #[test]
    fn waypoints_are_above_pois() {
        let map = map(vec![MapPoi::new("Town", MapLayer::Cities, -1000, -2000)]);
        let mut store = WaypointStore::default();
        store.set_death(-1000, 0, -2000);
        assert_eq!(map.hit_test(400.0, 300.0, &store), Some(MapTarget::Death));
        store.set_quest("Quest".to_owned(), -1000, 0, -2000);
        assert_eq!(map.hit_test(400.0, 300.0, &store), Some(MapTarget::Quest));
        store.add_custom(Waypoint::new("Mine", -1000, 0, -2000, WaypointKind::Custom));
        assert_eq!(
            map.hit_test(400.0, 300.0, &store),
            Some(MapTarget::Custom("Mine".to_owned()))
        );
        store.custom[0].enabled = false;
        assert_eq!(map.hit_test(400.0, 300.0, &store), Some(MapTarget::Quest));
    }

    #[test]
    fn a_drag_pans_without_clicking() {
        let mut map = map(vec![MapPoi::new("Town", MapLayer::Cities, -1000, -2000)]);
        let mut store = WaypointStore::default();
        map.mouse_pressed(MouseButton::Primary, 400.0, 300.0);
        map.mouse_moved(402.0, 300.0);
        assert_eq!(center(map.camera()), (-1000.0, -2000.0), "still a click");
        map.mouse_moved(450.0, 300.0);
        assert_eq!(center(map.camera()), (-1050.0, -2000.0));
        // Coming back does not turn it into a click again.
        let released = map.mouse_released(MouseButton::Primary, 400.0, 300.0, &mut store);
        assert_eq!(released, None);
        assert_eq!(center(map.camera()), (-1000.0, -2000.0));
        assert_eq!(map.selection(), None);

        map.mouse_moved(500.0, 500.0);
        assert_eq!(center(map.camera()), (-1000.0, -2000.0), "released");
    }

    #[test]
    fn a_secondary_drag_does_nothing() {
        let mut map = map(Vec::new());
        let mut store = WaypointStore::default();
        map.mouse_pressed(MouseButton::Secondary, 400.0, 300.0);
        assert_eq!(
            map.mouse_released(MouseButton::Secondary, 500.0, 300.0, &mut store),
            None
        );
        assert_eq!(center(map.camera()), (-1000.0, -2000.0));
        assert_eq!(store, WaypointStore::default());
    }

    #[test]
    fn a_second_button_does_not_interfere() {
        let mut map = map(Vec::new());
        let mut store = WaypointStore::default();
        map.mouse_pressed(MouseButton::Primary, 400.0, 300.0);
        assert_eq!(
            click(&mut map, MouseButton::Secondary, 400.0, 300.0, &mut store),
            None
        );
        assert_eq!(
            map.mouse_released(MouseButton::Primary, 400.0, 300.0, &mut store),
            Some(MapEvent::Deselected)
        );
        assert_eq!(
            map.mouse_released(MouseButton::Primary, 400.0, 300.0, &mut store),
            None
        );
    }

    #[test]
    fn a_secondary_click_places_then_removes_a_waypoint() {
        let mut map = map(Vec::new());
        let mut store = WaypointStore::default();
        store.add_custom(Waypoint::new("waypoint 1", 0, 0, 0, WaypointKind::Custom));
        map.filter_mut().set(MapLayer::CustomWaypoints, false);
        map.set_search("something else");

        let name = "Waypoint 2".to_owned();
        assert_eq!(
            click(&mut map, MouseButton::Secondary, 410.5, 279.5, &mut store),
            Some(MapEvent::WaypointPlaced(name.clone()))
        );
        // Block coordinates are rounded down, also below zero.
        assert_eq!(
            store.custom[1],
            Waypoint::new(name.as_str(), -990, 70, -2021, WaypointKind::Custom)
        );
        assert_eq!(map.selection(), Some(&MapTarget::Custom(name.clone())));
        let plan = map.render_plan(&store);
        assert_eq!(names(&plan), ["Waypoint 2"]);
        assert_near((plan.pois[0].x, plan.pois[0].y), (410.5, 279.5));

        assert_eq!(
            click(&mut map, MouseButton::Secondary, 412.0, 279.0, &mut store),
            Some(MapEvent::WaypointRemoved(name))
        );
        assert_eq!(store.custom.len(), 1);
        assert_eq!(map.selection(), None);
    }

    #[test]
    fn a_secondary_click_only_removes_custom_waypoints() {
        let mut map = map(vec![MapPoi::new("Town", MapLayer::Cities, -1000, -2000)]);
        let mut store = WaypointStore::default();
        store.set_death(-1000, 0, -2000);
        assert_eq!(
            click(&mut map, MouseButton::Secondary, 400.0, 300.0, &mut store),
            Some(MapEvent::WaypointPlaced("Waypoint 1".to_owned()))
        );
        assert!(store.death.is_some());
    }

    #[test]
    fn scrolling_zooms_at_the_cursor() {
        let mut map = map(Vec::new());
        let place = map.camera().screen_to_world(100.0, 50.0);
        map.mouse_scrolled(100.0, 50.0, 1.0);
        for _ in 0..200 {
            map.update(FRAME, MapInput::default());
        }
        assert_eq!(map.camera().zoom(), ZOOM_STEP);
        assert_near(
            map.camera().world_to_screen(place.0, place.1),
            (100.0, 50.0),
        );
    }

    // Lifecycle

    #[test]
    fn a_closed_map_ignores_input() {
        let mut map = WorldMap::new(VIEW);
        let mut store = WaypointStore::default();
        let before = map.camera().clone();
        map.mouse_scrolled(0.0, 0.0, 1.0);
        map.update(FRAME, MapInput::from_gamepad(1.0, 0.0, 1.0));
        assert_eq!(
            click(&mut map, MouseButton::Secondary, 0.0, 0.0, &mut store),
            None
        );
        assert_eq!(map.camera(), &before);
        assert_eq!(store, WaypointStore::default());
    }

    #[test]
    fn closing_ends_the_interaction_but_keeps_the_view_settings() {
        let mut map = map(vec![MapPoi::new("Town", MapLayer::Cities, -1000, -2000)]);
        let mut store = WaypointStore::default();
        click(&mut map, MouseButton::Primary, 400.0, 300.0, &mut store);
        map.filter_mut().toggle(MapLayer::Caves);
        map.set_search("town");
        map.mouse_scrolled(0.0, 0.0, 3.0);
        map.mouse_pressed(MouseButton::Primary, 0.0, 0.0);
        map.close();

        assert!(!map.is_open());
        assert!(!map.camera().is_moving());
        assert_eq!((map.search(), map.selection()), ("", None));

        // Without a player, the map opens where it was.
        map.open(VIEW, None);
        assert!(map.is_open());
        assert_eq!(center(map.camera()), (-1000.0, -2000.0));
        assert_eq!(map.camera().zoom(), 1.0);
        assert!(!map.filter().is_shown(MapLayer::Caves));
        map.mouse_moved(100.0, 100.0);
        assert_eq!(center(map.camera()), (-1000.0, -2000.0), "no drag is left");
    }

    #[test]
    fn centers_on_a_known_player() {
        let mut map = map(Vec::new());
        map.camera_mut().drag(300.0, 300.0);
        assert!(map.center_on_player());
        settle(map.camera_mut());
        assert_eq!(center(map.camera()), (PLAYER.x, PLAYER.z));

        map.set_player(Some(MapPlayer {
            x: f64::NAN,
            ..PLAYER
        }));
        assert!(!map.center_on_player());
        assert_eq!(map.render_plan(&WaypointStore::default()).player, None);
    }

    #[test]
    fn the_selection_follows_replaced_data() {
        let town = MapPoi::new("Town", MapLayer::Cities, -1000, -2000);
        let cave = MapPoi::new("Hole", MapLayer::Caves, 0, 0);
        let mut map = map(vec![town.clone()]);
        map.selection = Some(MapTarget::Poi(0));
        map.set_pois(vec![cave.clone(), town]);
        assert_eq!(map.selection(), Some(&MapTarget::Poi(1)));
        map.set_pois(vec![cave]);
        assert_eq!(map.selection(), None);

        map.set_territories(vec![territory("Land", "Old", (0, 0), (1, 1))]);
        map.selection = Some(MapTarget::Territory(0));
        map.set_territories(vec![
            territory("Other", "", (0, 0), (1, 1)),
            territory("Land", "New", (0, 0), (1, 1)),
        ]);
        assert_eq!(map.selection(), Some(&MapTarget::Territory(1)));
        map.set_territories(Vec::new());
        assert_eq!(map.selection(), None);
    }

    // Render plan

    #[test]
    fn starts_with_the_builtin_cities() {
        let map = WorldMap::new(VIEW);
        assert_eq!(map.pois().len(), builtin_pois().len());
        assert!(map.pois().iter().all(|poi| poi.layer == MapLayer::Cities));
    }

    #[test]
    fn other_sources_add_only_what_is_new() {
        let mut pois = builtin_map_pois();
        let builtin = pois.len();
        let ragni = MapPoi {
            level: Some(1),
            ..MapPoi::new("ragni", MapLayer::Cities, -841, -1581)
        };
        let station = |x| MapPoi::new("Cooking Station", MapLayer::Professions, x, 0);
        merge_pois(
            &mut pois,
            [
                ragni,
                // Another kind of place, and one too far to be the same.
                MapPoi::new("Ragni", MapLayer::Places, -841, -1581),
                MapPoi::new("Ragni", MapLayer::Cities, 500, 500),
                station(0),
                station(4),
                station(5),
                MapPoi::new("Tailoring Station", MapLayer::Professions, 0, 0),
                MapPoi::new("Cooking Station", MapLayer::Professions, i32::MIN, i32::MAX),
            ],
        );
        assert_eq!(pois.len(), builtin + 6);
        // The built-in one stays in place and learns its level.
        assert_eq!((pois[0].x, pois[0].z), (-830, -1580));
        assert_eq!((pois[0].y, pois[0].level), (Some(67), Some(1)));

        let before = pois.clone();
        merge_pois(&mut pois, before.clone());
        assert_eq!(pois, before);
    }

    #[test]
    fn the_plan_places_icons_and_leaves_out_far_ones() {
        let map = map(vec![
            MapPoi::new("Here", MapLayer::Raids, -1000, -2000),
            MapPoi::new("Half cut off", MapLayer::Raids, -1405, -2000),
            MapPoi::new("Far", MapLayer::Raids, -1420, -2000),
        ]);
        let store = WaypointStore::default();
        let plan = map.render_plan(&store);
        assert_eq!(names(&plan), ["Here", "Half cut off"]);
        assert_eq!(
            plan.pois[0],
            PlannedPoi {
                name: "Here",
                layer: MapLayer::Raids,
                color: MapLayer::Raids.color(),
                x: 400.5,
                y: 300.5,
                selected: false,
                hovered: false,
            }
        );
        assert_eq!((plan.center_x, plan.center_z), (-1000.0, -2000.0));
        assert_eq!((plan.zoom, plan.viewport), (1.0, VIEW));
    }

    #[test]
    fn the_plan_places_territories_and_leaves_out_far_ones() {
        let mut map = map(Vec::new());
        map.set_territories(vec![
            // Corners in any order; both blocks are included.
            territory("Near", "Guild", (-901, -1901), (-1000, -2000)),
            territory("Around", "", (-2000, -3000), (0, -1000)),
            territory("Far", "", (-2000, -2000), (-1500, -1900)),
        ]);
        let store = WaypointStore::default();
        let plan = map.render_plan(&store);
        let found: Vec<&str> = plan
            .territories
            .iter()
            .map(|planned| planned.territory.name.as_str())
            .collect();
        assert_eq!(found, ["Near", "Around"]);
        let near = plan.territories[0];
        assert_eq!(
            (near.left, near.top, near.right, near.bottom),
            (400.0, 300.0, 500.0, 400.0)
        );
    }

    #[test]
    fn the_plan_marks_the_selected_and_hovered_places() {
        let mut map = map(vec![
            MapPoi::new("A", MapLayer::Caves, -1000, -2000),
            MapPoi::new("B", MapLayer::Caves, -900, -2000),
        ]);
        map.set_territories(vec![territory("Land", "", (-1100, -2100), (-800, -1900))]);
        let mut store = WaypointStore::default();
        click(&mut map, MouseButton::Primary, 400.0, 300.0, &mut store);
        map.mouse_moved(500.0, 300.0);
        let flags = |map: &WorldMap| -> Vec<(bool, bool)> {
            let plan = map.render_plan(&store);
            let pois = plan.pois.iter().map(|poi| (poi.selected, poi.hovered));
            let territories = plan.territories.iter().map(|t| (t.selected, t.hovered));
            pois.chain(territories).collect()
        };
        assert_eq!(flags(&map), [(true, false), (false, true), (false, false)]);
        map.mouse_moved(450.0, 350.0);
        assert_eq!(flags(&map), [(true, false), (false, false), (false, true)]);

        map.mouse_pressed(MouseButton::Primary, 450.0, 350.0);
        map.mouse_moved(460.0, 350.0);
        assert_eq!(flags(&map), [(true, false), (false, false), (false, false)]);
    }

    #[test]
    fn the_plan_has_the_player() {
        let mut map = map(Vec::new());
        let store = WaypointStore::default();
        // South, west, north and east; yaw is not limited to one turn.
        for (yaw, heading) in [
            (0.0, 180.0),
            (90.0, 270.0),
            (180.0, 0.0),
            (-180.0, 0.0),
            (-90.0, 90.0),
            (810.0, 270.0),
        ] {
            map.set_player(Some(MapPlayer { yaw, ..PLAYER }));
            assert_eq!(
                map.render_plan(&store).player,
                Some(PlannedPlayer {
                    x: 400.0,
                    y: 300.0,
                    heading,
                    on_screen: true,
                })
            );
        }
        map.camera_mut().drag(1000.0, 0.0);
        let player = map.render_plan(&store).player.unwrap();
        assert_eq!((player.x, player.on_screen), (1400.0, false));
    }

    #[test]
    fn headings_stay_below_a_full_turn() {
        // One step below -180, whose heading is too close to 360 to tell apart.
        let heading = heading((-180.0_f32).next_down());
        assert!((0.0..360.0).contains(&heading), "{heading}");
    }
}
