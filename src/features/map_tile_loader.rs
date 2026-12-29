//! Shows the map of Wynncraft: downloads its images, keeps them on disk, and has those in view on
//! the GPU.
//!
//! There are two maps. The one that is preferred is Wynntils', seen from right above: a few large
//! images, the parts, which `maps.json` lists. Until that list is there, and where a part can't be
//! had, the official map stands in.
//!
//! The official map's tiles are those of <https://map.wynncraft.com>, which Minecraft-Overviewer
//! rendered seen from the south-west at an angle. Each is thus drawn as a parallelogram, which lays
//! the ground at [`GROUND_Y`] flat with north up. What is higher or lower ends up a block off to
//! the north-east or south-west for every block of height.
//!
//! Textures can only be made from hooks given a `&mut dyn ClientHost`, which those that draw are
//! not. So [`MapTileLoader::visible_and_request`] is for each client tick with the map open,
//! [`MapTileLoader::draw_tiles`] for each frame, [`MapTileLoader::on_http_response`] for
//! `client_http_response`, and [`MapTileLoader::free_all`] for when the map closes. Files are read
//! and images decoded on a thread of their own.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, io, thread};

use mod_api::{
    ClientHost, ClientHttpResponseEvent, DrawContext, DynamicTextureAddress, DynamicTextureError,
    DynamicTextureFilter, DynamicTextureSampler, HttpOutcome, HttpRefusal, Identifier,
};

use crate::core::map_tiles::{
    Camera, RgbaImage, ScreenRect, TileBudget, TileCache, TileKey, WorldRect,
};
use crate::core::png_decode;
use crate::core::wynntils_cdn::{MapPart, halve};
use crate::features::config_store::data_dir;
use crate::features::world_map_screen::MOD_ID;
use crate::features::wynntils_api::{CachedFetch, Fetch, Moment};

const TILES_URL: &str = "https://cdn.wynncraft.com/nextgen/renders/2.2";
/// Where the tiles are kept, in the mod's directory. Named after the render, as another one's
/// tiles would not fit these.
const CACHE_DIR: &str = "map_tiles/2.2";
/// Where the parts are kept, each named after its checksum.
const PARTS_CACHE_DIR: &str = "map_tiles/wynntils";
/// The most the tiles, and the parts, on disk may take when the loader starts.
const MAX_DISK_BYTES: u64 = 256 << 20;

/// The top half of the tokens of this module's requests; the rest counts them.
const TOKEN_PREFIX: u64 = 0x5759_4D54 << 32;
/// More than an uncompressed tile.
const MAX_BODY_KIB: u32 = 1024;
/// The most the host allows. The largest part takes 1.2 MiB.
const MAX_PART_KIB: u32 = 8192;
/// Half of what the host allows the mod, whose other downloads must get through too.
const MAX_DOWNLOADS: usize = 4;
/// The host drops the answers when the world closes. Requests end within 10 seconds.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// The most tiles being read, decoded or waiting to be uploaded.
const MAX_LOADING: usize = 8;
const MAX_UPLOADS_PER_TICK: usize = 4;
/// No upload follows in a tick once this much was uploaded.
const MAX_UPLOAD_BYTES_PER_TICK: u64 = 4 << 20;

/// Until a tile that doesn't exist is asked for again.
const MISSING_COOLDOWN: Duration = Duration::from_secs(60 * 60);
/// Until a tile that failed is tried again. Doubles with each failure in a row.
const FIRST_COOLDOWN: Duration = Duration::from_secs(15);
const MAX_COOLDOWN: Duration = Duration::from_secs(10 * 60);
/// Until the next download after the host had too many, and after it refused for good.
const BUSY_PAUSE: Duration = Duration::from_secs(1);
const REFUSED_PAUSE: Duration = Duration::from_secs(5 * 60);

/// The map's share of the mod's textures.
const MAP_BUDGET: TileBudget = TileBudget::new(256, 160 << 20);

/// Side of a tile, in pixels.
const TILE_SIZE: u32 = 384;
const TILE_BYTES: u64 = TILE_SIZE as u64 * TILE_SIZE as u64 * 4;
/// The level of the one tile that covers everything. Level 0 is the most detailed.
const TOP_LEVEL: u8 = 9;
/// How many levels up a tile is loaded first, to show something soon.
const PREVIEW_LEVELS: u8 = 3;
/// The height drawn where it belongs, as on the official map.
const GROUND_Y: f64 = 64.0;

/// Set in the level of the keys that stand for a part. The rest of the level is how many times its
/// image is halved, and `x` is the part's index.
const PART: u8 = 0x80;
/// The most a part is halved.
const MAX_HALVINGS: u8 = 4;

fn part_key(index: usize, halvings: u8) -> TileKey {
    TileKey::new(PART | halvings, index as i32, 0)
}

/// The index of the part that a key stands for, `None` for a tile of the official map.
fn part_index(key: TileKey) -> Option<usize> {
    (key.level & PART != 0).then_some(key.x as usize)
}

/// What stands for the file a key's image is made from, which a part has only one of.
fn file_key(key: TileKey) -> TileKey {
    part_index(key).map_or(key, |index| part_key(index, 0))
}

/// How many times to halve the parts. The scale is in GUI pixels, of which there are usually two
/// or more on screen to each, so parts aren't halved as soon as they have a pixel for each.
fn halvings_for_scale(scale: f64) -> u8 {
    // The cast saturates.
    ((0.5 / scale).log2().floor() as u8).min(MAX_HALVINGS)
}

/// The part of the world in view; `None` if there is no view.
fn world_in_view(camera: &Camera, viewport: &ScreenRect) -> Option<[f64; 4]> {
    let (left, top) = camera.screen_to_world(viewport, viewport.x, viewport.y);
    let (right, bottom) = camera.screen_to_world(
        viewport,
        viewport.x + viewport.width,
        viewport.y + viewport.height,
    );
    let numbers = [left, top, right, bottom];
    let valid = numbers.iter().all(|number| number.is_finite()) && left < right && top < bottom;
    valid.then_some(numbers)
}

/// Whether an area has some of `[left, top, right, bottom]` in it.
fn overlaps(area: &WorldRect, [left, top, right, bottom]: [f64; 4]) -> bool {
    f64::from(area.min_x) < right
        && f64::from(area.max_x) > left
        && f64::from(area.min_z) < bottom
        && f64::from(area.max_z) > top
}

/// The world around a tile: left, top, right and bottom.
fn tile_bounds(key: TileKey) -> [f64; 4] {
    let corners = tile_corners(key);
    let (left, right) = extent(corners.map(|corner| corner.0));
    let (top, bottom) = extent(corners.map(|corner| corner.1));
    [left, top, right, bottom]
}

/// Pixels right for each block east or south, at level 0.
const PIXELS_ACROSS: f64 = 12.0;
/// Pixels down for each block south, and up for each block east, at level 0.
const PIXELS_DOWN: f64 = 6.0;
/// The world's origin at [`GROUND_Y`] in the pixels of level 0, from Overviewer's
/// `fromWorldToLatLng`.
const ORIGIN: [f64; 2] = {
    let middle = ((TILE_SIZE as u64) << TOP_LEVEL) as f64 / 2.0;
    [
        middle - TILE_SIZE as f64 / 2.0,
        middle + 12.0 * (256.0 - GROUND_Y),
    ]
};

/// The pixel of level 0 that shows a place.
fn world_to_pixel(x: f64, z: f64) -> [f64; 2] {
    [
        ORIGIN[0] + PIXELS_ACROSS * (x + z),
        ORIGIN[1] + PIXELS_DOWN * (z - x),
    ]
}

/// The world `(x, z)` that a pixel of level 0 shows.
fn pixel_to_world([u, v]: [f64; 2]) -> (f64, f64) {
    let sum = (u - ORIGIN[0]) / PIXELS_ACROSS;
    let difference = (v - ORIGIN[1]) / PIXELS_DOWN;
    ((sum - difference) / 2.0, (sum + difference) / 2.0)
}

/// Side of a level's tiles, in pixels of level 0.
fn tile_span(level: u8) -> f64 {
    f64::from(TILE_SIZE << level.min(TOP_LEVEL))
}

/// The coarsest level that still has a pixel for every one on screen, or the nearest there is.
fn level_for_scale(scale: f64) -> u8 {
    // The area of a block is that of a square of this side.
    let pixels_per_block = (2.0 * PIXELS_ACROSS * PIXELS_DOWN).sqrt();
    // The cast saturates.
    ((pixels_per_block / scale).log2().floor() as u8).min(TOP_LEVEL)
}

/// The world `(x, z)` of a tile's corners: top left, top right, bottom right, bottom left.
fn tile_corners(key: TileKey) -> [(f64, f64); 4] {
    let span = tile_span(key.level);
    let (left, top) = (f64::from(key.x) * span, f64::from(key.z) * span);
    [
        [left, top],
        [left + span, top],
        [left + span, top + span],
        [left, top + span],
    ]
    .map(pixel_to_world)
}

/// The least and the greatest of some numbers.
fn extent(numbers: impl IntoIterator<Item = f64>) -> (f64, f64) {
    numbers
        .into_iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), number| {
            (min.min(number), max.max(number))
        })
}

/// The tiles in view, nearest to the center first.
fn tiles_in_view(camera: &Camera, viewport: &ScreenRect) -> Vec<TileKey> {
    let numbers = [camera.x, camera.z, viewport.x, viewport.y];
    let sees = numbers.iter().all(|number| number.is_finite())
        && [camera.scale, viewport.width, viewport.height]
            .iter()
            .all(|size| size.is_finite() && *size > 0.0);
    if !sees {
        return Vec::new();
    }
    let map = WorldRect::WORLD;
    let (left, top) = camera.screen_to_world(viewport, viewport.x, viewport.y);
    let (right, bottom) = camera.screen_to_world(
        viewport,
        viewport.x + viewport.width,
        viewport.y + viewport.height,
    );
    let (left, right) = (left.max(map.min_x.into()), right.min(map.max_x.into()));
    let (top, bottom) = (top.max(map.min_z.into()), bottom.min(map.max_z.into()));
    if left >= right || top >= bottom {
        return Vec::new();
    }

    let level = level_for_scale(camera.scale);
    let span = tile_span(level);
    let seen = [(left, top), (right, top), (right, bottom), (left, bottom)]
        .map(|(x, z)| world_to_pixel(x, z));
    let last = f64::from((1_u32 << (TOP_LEVEL - level)) - 1);
    let tiles_along = |axis: usize| {
        let (min, max) = extent(seen.map(|pixel| pixel[axis] / span));
        let first = min.floor().clamp(0.0, last) as i32;
        first..=(max.ceil() - 1.0).clamp(0.0, last) as i32
    };
    let mut tiles = Vec::new();
    for z in tiles_along(1) {
        for x in tiles_along(0) {
            let key = TileKey::new(level, x, z);
            // The view is a parallelogram among the tiles, with none of it in some corners.
            let [min_x, min_z, max_x, max_z] = tile_bounds(key);
            if min_x < right && max_x > left && min_z < bottom && max_z > top {
                let (x, z) = ((min_x + max_x) / 2.0, (min_z + max_z) / 2.0);
                tiles.push(((x - camera.x).hypot(z - camera.z), key));
            }
        }
    }
    tiles.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    tiles.into_iter().map(|(_, key)| key).collect()
}

/// `levels` levels up from a tile, the tile that covers it.
fn ancestor(key: TileKey, levels: u8) -> TileKey {
    (0..levels)
        .take_while(|up| key.level + up < TOP_LEVEL)
        .fold(key, |key, _| key.parent())
}

/// Overviewer's name for a tile: the quarter to take at each level, from the top one down.
fn tile_url(key: TileKey) -> String {
    let mut url = TILES_URL.to_owned();
    if key.level >= TOP_LEVEL {
        url.push_str("/base");
    }
    for bit in (0..TOP_LEVEL.saturating_sub(key.level)).rev() {
        let quarter = (key.x >> bit & 1) + 2 * (key.z >> bit & 1);
        url.push_str(&format!("/{quarter}"));
    }
    url + ".png"
}

fn tile_file(dir: &Path, key: TileKey) -> PathBuf {
    dir.join(format!("{}_{}_{}.png", key.level, key.x, key.z))
}

/// A tile's texture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileGpuHandle {
    id: Identifier,
    /// `id` as drawing takes it.
    name: String,
}

impl TileGpuHandle {
    fn new(key: TileKey) -> Option<Self> {
        let path = format!("map/{}_{}_{}", key.level, key.x, key.z);
        let id = Identifier::from_parts(MOD_ID, &path).ok()?;
        let name = id.to_string();
        Some(Self { id, name })
    }
}

/// A texture, or part of one, to draw for a tile in view.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibleTile {
    /// The tile in view. The texture may be that of one above it, while its own loads.
    pub key: TileKey,
    /// The texture, as [`DrawContext::sprite_quad`] takes it.
    pub texture: String,
    /// On screen: the image's top left, top right, bottom right and bottom left.
    pub corners: [[f32; 2]; 4],
    /// The same corners in the texture, from 0 to 1.
    pub uv: [[f32; 2]; 4],
}

/// When a tile that failed may be tried again.
#[derive(Clone, Copy, Debug)]
struct Cooldown {
    until: Instant,
    failures: u32,
}

/// The tiles of the map and the state of their downloads.
#[derive(Debug)]
pub struct MapTileLoader {
    cache: TileCache<TileGpuHandle>,
    /// The tiles being downloaded by their request's token.
    in_flight: HashMap<u64, TileKey>,
    /// When the requests of `in_flight` are given up.
    deadlines: HashMap<u64, Instant>,
    next_request: u32,
    cooldowns: HashMap<TileKey, Cooldown>,
    /// No download starts before then.
    paused_until: Option<Instant>,
    /// Tiles that the worker is reading or decoding.
    loading: HashSet<TileKey>,
    /// Tiles that aren't on disk.
    not_on_disk: HashSet<TileKey>,
    /// Tiles with nothing on them, which need no texture.
    blank: HashSet<TileKey>,
    /// Images to upload.
    ready: VecDeque<(TileKey, RgbaImage)>,
    /// The list of the parts and its download; `None` to do without them.
    part_list: Option<CachedFetch<Vec<MapPart>>>,
    /// What `part_list` holds. Empty as long as it holds nothing.
    parts: Vec<MapPart>,
    dir: PathBuf,
    parts_dir: PathBuf,
    worker: Option<Worker>,
}

impl Default for MapTileLoader {
    fn default() -> Self {
        Self {
            part_list: Some(CachedFetch::maps()),
            parts_dir: data_dir().join(PARTS_CACHE_DIR),
            ..Self::with_dir(data_dir().join(CACHE_DIR))
        }
    }
}

impl MapTileLoader {
    /// Shows the official map alone.
    fn with_dir(dir: PathBuf) -> Self {
        Self {
            part_list: None,
            parts: Vec::new(),
            parts_dir: dir.join("parts"),
            cache: TileCache::new(MAP_BUDGET),
            in_flight: HashMap::new(),
            deadlines: HashMap::new(),
            next_request: 0,
            cooldowns: HashMap::new(),
            paused_until: None,
            loading: HashSet::new(),
            not_on_disk: HashSet::new(),
            blank: HashSet::new(),
            ready: VecDeque::new(),
            dir,
            worker: None,
        }
    }

    /// Loads what the view lacks, a little at a time, and returns what can be drawn already. For
    /// every tick with the map open.
    pub fn visible_and_request(
        &mut self,
        host: &mut dyn ClientHost,
        camera: &Camera,
        viewport: ScreenRect,
    ) -> Vec<VisibleTile> {
        // Without textures there is no use for the tiles.
        let left = host
            .dynamic_texture_budget()
            .map_or(TileBudget::new(0, 0), |left| {
                TileBudget::new(left.images, left.bytes)
            });
        if left.tiles > 0 {
            self.update_part_list(host, Moment::now());
        }
        self.update(host, left, camera, &viewport, Instant::now());
        self.visible(camera, &viewport)
    }

    /// Keeps the list of the parts up to date.
    fn update_part_list(&mut self, host: &mut dyn ClientHost, now: Moment) {
        let Some(list) = &mut self.part_list else {
            return;
        };
        list.load_cached();
        list.request_if_due(host, now);
        let new = list.value().filter(|parts| **parts != self.parts).cloned();
        if let Some(parts) = new {
            self.set_parts(host, parts);
        }
    }

    /// Starts over with other parts, as keys only have their index.
    fn set_parts(&mut self, host: &mut dyn ClientHost, parts: Vec<MapPart>) {
        self.parts = parts;
        self.free_all(host);
        self.cooldowns.clear();
        self.not_on_disk.clear();
        self.blank.clear();
        // What the worker is still at is for the old parts.
        self.worker = None;
    }

    /// Draws the tiles in view that are loaded, or what covers them of coarser ones. Returns
    /// whether anything was drawn.
    pub fn draw_tiles(
        &mut self,
        draw: &mut dyn DrawContext,
        camera: &Camera,
        viewport: ScreenRect,
    ) -> bool {
        let tiles = self.visible(camera, &viewport);
        let clip = [viewport.x, viewport.y, viewport.width, viewport.height].map(|n| n as f32);
        if tiles.is_empty() || draw.push_clip(clip).is_err() {
            return false;
        }
        let mut drawn = false;
        for tile in tiles {
            drawn |= draw.sprite_quad(&tile.texture, tile.corners, tile.uv, None);
        }
        let _ = draw.pop_clip();
        drawn
    }

    /// Takes the answer to a download; `false` if it is to another request of the mod.
    pub fn on_http_response(&mut self, event: &ClientHttpResponseEvent<'_>) -> bool {
        let listed = self
            .part_list
            .as_mut()
            .and_then(|list| list.finish(event.token, event.outcome, Moment::now()));
        // The next tick takes the new list.
        listed.is_some() || self.finish_download(event.token, event.outcome, Instant::now())
    }

    /// Frees every texture and forgets the downloads under way. The tiles stay on disk.
    pub fn free_all(&mut self, host: &mut dyn ClientHost) {
        free(host, self.cache.clear());
        self.in_flight.clear();
        self.deadlines.clear();
        self.loading.clear();
        self.ready.clear();
    }

    /// The parts in view, first to last as they are to be drawn.
    fn parts_in_view(&self, camera: &Camera, viewport: &ScreenRect) -> Vec<TileKey> {
        let Some(view) = world_in_view(camera, viewport) else {
            return Vec::new();
        };
        let halvings = halvings_for_scale(camera.scale);
        let parts = self.parts.iter().enumerate();
        parts
            .filter(|(_, part)| overlaps(&part.area, view))
            .map(|(index, _)| part_key(index, halvings))
            .collect()
    }

    /// The official map's tiles in view that have to stand in for one of `parts`, which can't be
    /// had, or for all of them.
    fn stand_ins(&self, camera: &Camera, viewport: &ScreenRect, parts: &[TileKey]) -> Vec<TileKey> {
        let mut tiles = tiles_in_view(camera, viewport);
        if !self.parts.is_empty() {
            tiles.retain(|&tile| {
                let bounds = tile_bounds(tile);
                parts.iter().any(|&key| {
                    self.part(key)
                        .is_some_and(|part| overlaps(&part.area, bounds))
                })
            });
        }
        tiles
    }

    fn part(&self, key: TileKey) -> Option<&MapPart> {
        self.parts.get(part_index(key)?)
    }

    /// What to draw, among the textures there are.
    fn visible(&mut self, camera: &Camera, viewport: &ScreenRect) -> Vec<VisibleTile> {
        let mut parts = Vec::new();
        let mut lacking = Vec::new();
        for key in self.parts_in_view(camera, viewport) {
            if self.blank.contains(&key) {
                continue;
            }
            // At another size while its own loads.
            let texture = std::iter::once(key)
                .chain((0..=MAX_HALVINGS).map(|halvings| part_key(key.x as usize, halvings)))
                .find_map(|key| Some(self.cache.get(&key)?.name.clone()));
            let (Some(texture), Some(part)) = (texture, self.part(key)) else {
                lacking.push(key);
                continue;
            };
            let area = part.area;
            let corners = [
                (area.min_x, area.min_z),
                (area.max_x, area.min_z),
                (area.max_x, area.max_z),
                (area.min_x, area.max_z),
            ]
            .map(|(x, z)| {
                let (x, y) = camera.world_to_screen(viewport, x.into(), z.into());
                [x as f32, y as f32]
            });
            parts.push(VisibleTile {
                key,
                texture,
                corners,
                uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            });
        }

        let mut tiles = Vec::new();
        for key in self.stand_ins(camera, viewport, &lacking) {
            if self.blank.contains(&key) {
                continue;
            }
            let found = (0..=TOP_LEVEL - key.level).find_map(|levels| {
                let handle = self.cache.get(&ancestor(key, levels))?;
                Some((levels, handle.name.clone()))
            });
            let Some((levels, texture)) = found else {
                continue;
            };
            // Which part of the texture the tile is; all of it if it is its own.
            let parts = 1_i32 << levels;
            let size = 1.0 / parts as f32;
            let left = key.x.rem_euclid(parts) as f32 * size;
            let top = key.z.rem_euclid(parts) as f32 * size;
            tiles.push(VisibleTile {
                key,
                texture,
                corners: tile_corners(key).map(|(x, z)| {
                    let (x, y) = camera.world_to_screen(viewport, x, z);
                    [x as f32, y as f32]
                }),
                uv: [
                    [left, top],
                    [left + size, top],
                    [left + size, top + size],
                    [left, top + size],
                ],
            });
        }
        tiles.extend(parts);
        tiles
    }

    /// `left` is what the host says is left of the budget for textures.
    fn update(
        &mut self,
        host: &mut dyn ClientHost,
        left: TileBudget,
        camera: &Camera,
        viewport: &ScreenRect,
        now: Instant,
    ) {
        self.collect_loaded(now);
        self.expire_downloads(now);
        let budget = self.cache.attainable_budget(left).min(MAP_BUDGET);
        free(host, self.cache.set_budget(budget));

        let wanted = self.wanted(camera, viewport);
        // Now the last to be evicted. As they all fit, none makes room for another.
        for key in &wanted {
            self.cache.get(key);
        }
        self.upload(host, &wanted, now);
        for &key in &wanted {
            self.request(host, key, now);
        }
    }

    /// The tiles to have for a view, most urgent first, and no more than fit in the budget.
    fn wanted(&self, camera: &Camera, viewport: &ScreenRect) -> Vec<TileKey> {
        let parts = self.parts_in_view(camera, viewport);
        let failed: Vec<_> = parts
            .iter()
            .copied()
            .filter(|&key| self.cooldowns.contains_key(&file_key(key)))
            .collect();
        let in_view = self.stand_ins(camera, viewport, &failed);
        let previews = in_view.iter().map(|&key| ancestor(key, PREVIEW_LEVELS));
        let mut seen = HashSet::new();
        let budget = self.cache.budget();
        let mut room = budget.bytes;
        parts
            .into_iter()
            .chain(previews)
            .chain(in_view.iter().copied())
            .filter(|key| seen.insert(*key) && !self.blank.contains(key))
            .take(budget.tiles as usize)
            .take_while(|&key| {
                let left = room.checked_sub(self.texture_bytes(key));
                room = left.unwrap_or(0);
                left.is_some()
            })
            .collect()
    }

    fn texture_bytes(&self, key: TileKey) -> u64 {
        let Some(part) = self.part(key) else {
            return TILE_BYTES;
        };
        let (width, height) = part.size();
        let side = |side: u32| u64::from(side.div_ceil(1 << (key.level & !PART)));
        side(width) * side(height) * 4
    }

    /// Takes what the worker is done with.
    fn collect_loaded(&mut self, now: Instant) {
        while let Some(worker) = &self.worker {
            match worker.done.try_recv() {
                Ok((key, loaded)) => self.finish_loading(key, loaded, now),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    // The next job starts another.
                    self.worker = None;
                    self.loading.clear();
                }
            }
        }
    }

    fn finish_loading(&mut self, key: TileKey, loaded: Loaded, now: Instant) {
        self.loading.remove(&key);
        let file = file_key(key);
        match loaded {
            Loaded::Image(image) => {
                self.not_on_disk.remove(&file);
                self.cooldowns.remove(&file);
                self.ready.push_back((key, image));
            }
            Loaded::Blank => {
                self.not_on_disk.remove(&file);
                self.cooldowns.remove(&file);
                self.blank.insert(key);
            }
            Loaded::NotOnDisk => {
                self.not_on_disk.insert(file);
            }
            Loaded::Broken => {
                self.not_on_disk.insert(file);
                self.fail(key, now);
            }
        }
    }

    /// Makes textures of the images that are still wanted.
    fn upload(&mut self, host: &mut dyn ClientHost, wanted: &[TileKey], now: Instant) {
        let cache = &self.cache;
        self.ready
            .retain(|(key, _)| wanted.contains(key) && !cache.contains(key));
        let mut uploaded = 0;
        for _ in 0..MAX_UPLOADS_PER_TICK {
            if uploaded >= MAX_UPLOAD_BYTES_PER_TICK {
                return;
            }
            let Some((key, image)) = self.ready.pop_front() else {
                return;
            };
            let bytes = image.pixels().len() as u64;
            if self.cache.contains(&key) || !self.cache.accepts(bytes) {
                continue;
            }
            uploaded += bytes;
            free(host, self.cache.make_room(bytes));
            match create(host, key, &image) {
                Some(handle) => free(host, self.cache.insert(key, handle, bytes)),
                None => self.fail(key, now),
            }
        }
    }

    /// Takes the next step to have a tile, if it isn't under way and may be taken now.
    fn request(&mut self, host: &mut dyn ClientHost, key: TileKey, now: Instant) {
        let file = file_key(key);
        let under_way = self.cache.contains(&key)
            || self.loading.contains(&key)
            || self.ready.iter().any(|(ready, _)| *ready == key)
            || self
                .in_flight
                .values()
                .any(|asked| file_key(*asked) == file);
        let cooling = self
            .cooldowns
            .get(&file)
            .is_some_and(|cooldown| now < cooldown.until);
        if under_way || cooling {
            return;
        }
        if !self.not_on_disk.contains(&file) {
            if self.loading.len() + self.ready.len() < MAX_LOADING {
                self.start_job(key, None, now);
            }
            return;
        }
        if self.in_flight.len() >= MAX_DOWNLOADS || self.paused_until.is_some_and(|t| now < t) {
            return;
        }
        // A part that was just downloaded is about to be on disk for its other sizes too.
        if self
            .loading
            .iter()
            .any(|loading| file_key(*loading) == file)
        {
            return;
        }
        let (url, limit) = match self.part(key) {
            Some(part) => (part.url.clone(), MAX_PART_KIB),
            None => (tile_url(key), MAX_BODY_KIB),
        };
        let token = TOKEN_PREFIX | u64::from(self.next_request);
        self.next_request = self.next_request.wrapping_add(1);
        match host.http_get_with_limit(&url, token, limit) {
            Ok(_) => {
                self.in_flight.insert(token, key);
                self.deadlines.insert(token, now + DOWNLOAD_TIMEOUT);
            }
            Err(HttpRefusal::TooMany) => self.paused_until = Some(now + BUSY_PAUSE),
            Err(_) => self.paused_until = Some(now + REFUSED_PAUSE),
        }
    }

    fn expire_downloads(&mut self, now: Instant) {
        self.deadlines.retain(|_, deadline| now < *deadline);
        let deadlines = &self.deadlines;
        self.in_flight
            .retain(|token, _| deadlines.contains_key(token));
    }

    fn finish_download(&mut self, token: u64, outcome: &HttpOutcome, now: Instant) -> bool {
        if token & !u64::from(u32::MAX) != TOKEN_PREFIX {
            return false;
        }
        self.deadlines.remove(&token);
        // Forgotten ones are still this module's.
        let Some(key) = self.in_flight.remove(&token) else {
            return true;
        };
        match outcome {
            HttpOutcome::Response { status: 200, body } => {
                self.start_job(key, Some(body.clone()), now);
            }
            HttpOutcome::Response {
                status: 403 | 404 | 410,
                ..
            } => {
                let until = now + MISSING_COOLDOWN;
                let cooldown = Cooldown { until, failures: 0 };
                self.cooldowns.insert(file_key(key), cooldown);
            }
            _ => self.fail(key, now),
        }
        true
    }

    /// Puts off the next try of a tile, for longer each time.
    fn fail(&mut self, key: TileKey, now: Instant) {
        let key = file_key(key);
        let failures = self
            .cooldowns
            .get(&key)
            .map_or(0, |cooldown| cooldown.failures);
        let wait = FIRST_COOLDOWN
            .saturating_mul(1 << failures.min(16))
            .min(MAX_COOLDOWN);
        let cooldown = Cooldown {
            until: now + wait,
            failures: failures.saturating_add(1),
        };
        self.cooldowns.insert(key, cooldown);
    }

    /// Has the worker decode a downloaded tile, or else read it from the disk.
    fn start_job(&mut self, key: TileKey, downloaded: Option<Vec<u8>>, now: Instant) {
        if self.worker.is_none() {
            self.worker = Worker::start([self.dir.clone(), self.parts_dir.clone()]).ok();
        }
        let job = Job {
            key,
            file: match self.part(key) {
                Some(part) => self.parts_dir.join(format!("{}.png", part.md5)),
                None => tile_file(&self.dir, key),
            },
            size: self.part(key).map_or((TILE_SIZE, TILE_SIZE), MapPart::size),
            downloaded,
        };
        let sent = self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.jobs.send(job).is_ok());
        if sent {
            self.loading.insert(key);
        } else {
            self.worker = None;
            self.loading.clear();
            self.fail(key, now);
        }
    }
}

/// Makes a tile's texture.
fn create(host: &mut dyn ClientHost, key: TileKey, image: &RgbaImage) -> Option<TileGpuHandle> {
    let handle = TileGpuHandle::new(key)?;
    // A whole part has a pixel for each block, which stay crisp when zoomed in on.
    let filter = if key.level == PART {
        DynamicTextureFilter::Nearest
    } else {
        DynamicTextureFilter::Linear
    };
    let sampler = DynamicTextureSampler::new(filter, DynamicTextureAddress::ClampToEdge);
    let mut create = || {
        let (width, height) = (image.width(), image.height());
        host.create_dynamic_texture_with(&handle.id, width, height, image.pixels(), sampler)
    };
    let mut created = create();
    if created == Err(DynamicTextureError::NameTaken) {
        // Left by a loader that wasn't told to free its textures.
        let _ = host.free_dynamic_texture(&handle.id);
        created = host.create_dynamic_texture_with(
            &handle.id,
            image.width(),
            image.height(),
            image.pixels(),
            sampler,
        );
    }
    created.ok().map(|()| handle)
}

/// Frees textures that left the cache. One that can't be is no longer there, or its room is still
/// counted by the host's budget.
fn free(host: &mut dyn ClientHost, tiles: Vec<(TileKey, TileGpuHandle)>) {
    for (_, handle) in tiles {
        let _ = host.free_dynamic_texture(&handle.id);
    }
}

/// What became of a tile that was to be read or decoded.
#[derive(Debug, PartialEq, Eq)]
enum Loaded {
    Image(RgbaImage),
    /// It is wholly transparent.
    Blank,
    NotOnDisk,
    /// It isn't a tile.
    Broken,
}

/// An image to read from the disk, or to decode and save if it comes with it.
#[derive(Debug)]
struct Job {
    key: TileKey,
    file: PathBuf,
    /// The size the image in the file must have.
    size: (u32, u32),
    downloaded: Option<Vec<u8>>,
}

/// The thread that reads, decodes and saves tiles. It ends once this is dropped.
#[derive(Debug)]
struct Worker {
    jobs: Sender<Job>,
    done: Receiver<(TileKey, Loaded)>,
}

impl Worker {
    /// `dirs` are where the files are, to be rid of the oldest.
    fn start(dirs: [PathBuf; 2]) -> io::Result<Self> {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        thread::Builder::new()
            .name("wynntils-map-tiles".to_owned())
            .spawn(move || {
                for dir in dirs {
                    // Nothing is lost if it fails but some space.
                    let _ = prune(&dir, MAX_DISK_BYTES);
                }
                for job in todo {
                    if finished.send((job.key, load(&job))).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { jobs, done })
    }
}

fn load(job: &Job) -> Loaded {
    let loaded = match &job.downloaded {
        Some(png) => {
            let loaded = decode(png, job.size);
            if loaded != Loaded::Broken {
                // It is downloaded again next time if it can't be saved.
                let _ = save(&job.file, png);
            }
            loaded
        }
        None => match fs::read(&job.file).map(|png| decode(&png, job.size)) {
            // A damaged file is replaced by a download at once, unlike a broken download.
            Ok(Loaded::Broken) | Err(_) => Loaded::NotOnDisk,
            Ok(loaded) => loaded,
        },
    };
    match loaded {
        Loaded::Image(image) if part_index(job.key).is_some() => {
            Loaded::Image(halve(image, job.key.level & !PART))
        }
        loaded => loaded,
    }
}

fn decode(png: &[u8], size: (u32, u32)) -> Loaded {
    match png_decode::decode(png) {
        Ok(image) if (image.width(), image.height()) == size => {
            if image
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 0)
            {
                Loaded::Blank
            } else {
                Loaded::Image(image)
            }
        }
        _ => Loaded::Broken,
    }
}

/// Writes a file whole or not at all.
fn save(file: &Path, png: &[u8]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = file.with_extension("part");
    fs::write(&partial, png)?;
    fs::rename(&partial, file)
}

/// Deletes the oldest tiles until the others take at most `limit` bytes.
fn prune(dir: &Path, limit: u64) -> io::Result<()> {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "png") {
            let metadata = entry.metadata()?;
            files.push((metadata.modified()?, metadata.len(), path));
        }
    }
    files.sort();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    for (_, size, path) in files {
        if total <= limit {
            break;
        }
        fs::remove_file(path)?;
        total -= size;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use mod_api::prelude::{ClientRenderClientHost, HttpClientHost};
    use mod_api::{GuiClipRefusal, Host, HttpFailure, HttpTicket};

    use super::*;
    use crate::core::png_decode::tests::encode_rgba;

    const VIEWPORT: ScreenRect = ScreenRect::new(0.0, 0.0, 640.0, 360.0);
    const RAGNI: Camera = Camera::new(-830.0, -1580.0, 1.0);

    /// Has a budget for textures, and keeps the requests.
    struct FakeHost {
        textures: HashMap<String, u64>,
        images: u32,
        bytes: u64,
        requests: Vec<(String, u64)>,
        refusal: Option<HttpRefusal>,
        sampler: Option<DynamicTextureSampler>,
    }

    impl FakeHost {
        fn new(images: u32) -> Self {
            Self {
                textures: HashMap::new(),
                images,
                bytes: 512 << 20,
                requests: Vec::new(),
                refusal: None,
                sampler: None,
            }
        }

        fn count(&self) -> usize {
            self.textures.len()
        }

        fn left(&self) -> TileBudget {
            let used: u64 = self.textures.values().sum();
            TileBudget::new(self.images - self.count() as u32, self.bytes - used)
        }
    }

    impl Host for FakeHost {}
    mod_api::impl_host_areas!(FakeHost);
    impl ClientHost for FakeHost {}
    mod_api::impl_client_host_areas!(FakeHost, except(client_render, http));

    impl HttpClientHost for FakeHost {
        fn http_get_with_limit(
            &mut self,
            url: &str,
            token: u64,
            _: u32,
        ) -> Result<HttpTicket, HttpRefusal> {
            self.requests.push((url.to_owned(), token));
            self.refusal.map_or(Ok(HttpTicket(token)), Err)
        }
    }

    impl ClientRenderClientHost for FakeHost {
        fn create_dynamic_texture_with(
            &mut self,
            id: &Identifier,
            width: u32,
            height: u32,
            rgba: &[u8],
            sampler: DynamicTextureSampler,
        ) -> Result<(), DynamicTextureError> {
            assert_eq!(rgba.len() as u32, width * height * 4);
            self.sampler = Some(sampler);
            let textures = &mut self.textures;
            if textures.contains_key(&id.to_string()) {
                return Err(DynamicTextureError::NameTaken);
            }
            let used: u64 = textures.values().sum();
            assert!(textures.len() < self.images as usize, "too many images");
            assert!(used + rgba.len() as u64 <= self.bytes, "too many bytes");
            textures.insert(id.to_string(), rgba.len() as u64);
            Ok(())
        }

        fn free_dynamic_texture(&mut self, id: &Identifier) -> Result<(), DynamicTextureError> {
            let removed = self.textures.remove(&id.to_string());
            removed.map(|_| ()).ok_or(DynamicTextureError::Unknown)
        }
    }

    /// Keeps the quads drawn.
    #[derive(Default)]
    struct Recorder {
        quads: Vec<String>,
        clips: i32,
    }

    impl DrawContext for Recorder {
        fn push_clip(&mut self, _: [f32; 4]) -> Result<(), GuiClipRefusal> {
            self.clips += 1;
            Ok(())
        }
        fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
            self.clips -= 1;
            Ok(())
        }
        fn sprite_quad(
            &mut self,
            name: &str,
            _: [[f32; 2]; 4],
            _: [[f32; 2]; 4],
            _: Option<u32>,
        ) -> bool {
            assert_eq!(self.clips, 1);
            self.quads.push(name.to_owned());
            true
        }
    }

    /// A loader with a directory of its test's own, deleted with it.
    struct Fixture {
        loader: MapTileLoader,
        now: Instant,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.loader.dir);
        }
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "wynntils_horizon_tiles_{name}_{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            Self {
                loader: MapTileLoader::with_dir(dir),
                now: Instant::now(),
            }
        }

        fn tick(&mut self, host: &mut FakeHost, camera: &Camera) {
            let left = host.left();
            self.loader.update(host, left, camera, &VIEWPORT, self.now);
        }

        /// Waits for the worker to be done with all it was given.
        fn settle(&mut self) {
            while !self.loader.loading.is_empty() {
                let done = &self.loader.worker.as_ref().unwrap().done;
                let (key, loaded) = done.recv_timeout(Duration::from_secs(30)).unwrap();
                self.loader.finish_loading(key, loaded, self.now);
            }
        }

        /// Ticks until nothing is left to do, answering every request the same.
        fn run(&mut self, host: &mut FakeHost, camera: &Camera, answer: &HttpOutcome) {
            let mut answered = host.requests.len();
            for _ in 0..500 {
                self.tick(host, camera);
                let idle = self.loader.loading.is_empty()
                    && self.loader.ready.is_empty()
                    && answered == host.requests.len();
                if idle {
                    return;
                }
                self.settle();
                for (_, token) in &host.requests[answered..] {
                    assert!(self.loader.finish_download(*token, answer, self.now));
                }
                answered = host.requests.len();
                self.settle();
            }
            panic!("never done");
        }

        fn shows_everything(&mut self, camera: &Camera) -> bool {
            tiles_in_view(camera, &VIEWPORT)
                .iter()
                .all(|key| self.loader.cache.contains(key))
        }
    }

    fn response(status: u16, body: Vec<u8>) -> HttpOutcome {
        HttpOutcome::Response { status, body }
    }

    fn tile_png(alpha: u8) -> Vec<u8> {
        encode_rgba(
            TILE_SIZE,
            TILE_SIZE,
            &[90, 90, 90, alpha].repeat((TILE_SIZE * TILE_SIZE) as usize),
        )
    }

    fn tile_answer() -> HttpOutcome {
        static PNG: OnceLock<Vec<u8>> = OnceLock::new();
        response(200, PNG.get_or_init(|| tile_png(255)).clone())
    }

    #[test]
    fn places_are_where_the_official_map_has_them() {
        // As Overviewer's `fromWorldToLatLng` gives them, before the half block it adds.
        assert_eq!(world_to_pixel(0.0, 0.0), [98_112.0, 100_608.0]);
        assert_eq!(world_to_pixel(10.0, 4.0), [98_280.0, 100_572.0]);
        for (x, z) in [(-830.0, -1580.0), (470.5, -1580.25), (0.0, 0.0)] {
            let (back_x, back_z) = pixel_to_world(world_to_pixel(x, z));
            assert!((back_x - x).abs() < 1e-6 && (back_z - z).abs() < 1e-6);
        }
        // Ragni's tile at half a pixel a block, seen on the official map.
        let [u, v] = world_to_pixel(-830.0, -1580.0);
        let key = TileKey::new(4, (u / tile_span(4)) as i32, (v / tile_span(4)) as i32);
        assert_eq!(tile_url(key), format!("{TILES_URL}/0/3/2/3/3.png"));
    }

    #[test]
    fn urls_go_from_quarter_to_quarter() {
        assert_eq!(
            tile_url(TileKey::new(TOP_LEVEL, 0, 0)),
            format!("{TILES_URL}/base.png")
        );
        assert_eq!(
            tile_url(TileKey::new(7, 1, 2)),
            format!("{TILES_URL}/2/1.png")
        );
        let deepest = tile_url(TileKey::new(0, 511, 511));
        assert_eq!(deepest, format!("{TILES_URL}{}.png", "/3".repeat(9)));
    }

    #[test]
    fn levels_follow_the_zoom() {
        assert_eq!(level_for_scale(12.0), 0);
        assert_eq!(level_for_scale(100.0), 0);
        assert_eq!(level_for_scale(6.0), 1);
        assert_eq!(level_for_scale(1.0), 3);
        assert_eq!(level_for_scale(1e-9), TOP_LEVEL);
    }

    #[test]
    fn the_tiles_in_view_cover_it() {
        for scale in [0.04, 0.3, 1.0, 5.0, 8.0] {
            let camera = Camera::new(-830.0, -1580.0, scale);
            let tiles = tiles_in_view(&camera, &VIEWPORT);
            assert!(tiles.len() < 60, "{} at {scale}", tiles.len());
            for (x, y) in [(1.0, 1.0), (320.0, 180.0), (639.0, 1.0), (639.0, 359.0)] {
                let (x, z) = camera.screen_to_world(&VIEWPORT, x, y);
                if !WorldRect::WORLD.contains(x, z) {
                    continue;
                }
                let level = level_for_scale(scale);
                let [u, v] = world_to_pixel(x, z).map(|n| (n / tile_span(level)) as i32);
                assert!(tiles.contains(&TileKey::new(level, u, v)));
            }
        }
        // The nearest is the one under the center.
        let [u, v] = world_to_pixel(RAGNI.x, RAGNI.z).map(|n| (n / tile_span(3)) as i32);
        let first = tiles_in_view(&RAGNI, &VIEWPORT)[0];
        assert!((first.x - u).abs() <= 1 && (first.z - v).abs() <= 1);
    }

    #[test]
    fn nothing_is_in_view_off_the_map_or_without_a_view() {
        for camera in [
            Camera::new(50_000.0, 0.0, 1.0),
            Camera::new(f64::NAN, 0.0, 1.0),
            Camera::new(0.0, 0.0, 0.0),
            Camera::new(0.0, 0.0, f64::INFINITY),
        ] {
            assert!(tiles_in_view(&camera, &VIEWPORT).is_empty());
        }
        let flat = ScreenRect::new(0.0, 0.0, 640.0, 0.0);
        assert!(tiles_in_view(&RAGNI, &flat).is_empty());
    }

    #[test]
    fn tiles_are_downloaded_uploaded_and_drawn() {
        let mut fixture = Fixture::new("download");
        let mut host = FakeHost::new(4096);
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));
        assert_eq!(host.count(), fixture.loader.cache.len());
        assert_eq!(host.count(), host.requests.len());
        let expected = DynamicTextureSampler::new(
            DynamicTextureFilter::Linear,
            DynamicTextureAddress::ClampToEdge,
        );
        assert_eq!(host.sampler, Some(expected));

        let mut recorder = Recorder::default();
        assert!(fixture.loader.draw_tiles(&mut recorder, &RAGNI, VIEWPORT));
        assert_eq!(recorder.clips, 0);
        assert_eq!(recorder.quads.len(), tiles_in_view(&RAGNI, &VIEWPORT).len());
        assert!(recorder.quads[0].starts_with("wynntils_horizon:map/3_"));

        fixture.loader.free_all(&mut host);
        assert_eq!(host.count(), 0);
        assert!(!fixture.loader.draw_tiles(&mut recorder, &RAGNI, VIEWPORT));
    }

    #[test]
    fn tiles_on_disk_are_not_downloaded_again() {
        let mut fixture = Fixture::new("disk");
        let mut host = FakeHost::new(4096);
        fixture.run(&mut host, &RAGNI, &tile_answer());
        let downloads = host.requests.len();
        fixture.loader.free_all(&mut host);
        fixture.loader.not_on_disk.clear();
        // One is damaged, which only costs its download.
        let damaged = tiles_in_view(&RAGNI, &VIEWPORT)[0];
        fs::write(tile_file(&fixture.loader.dir, damaged), b"oops").unwrap();

        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));
        assert_eq!(host.requests.len(), downloads + 1);
        assert_eq!(host.requests.last().unwrap().0, tile_url(damaged));
    }

    #[test]
    fn the_budget_is_never_passed() {
        let mut fixture = Fixture::new("budget");
        // Fewer than are in view; the host fails the test if it is passed.
        let mut host = FakeHost::new(5);
        let elsewhere = Camera::new(470.0, -1580.0, 1.0);
        for camera in [RAGNI, elsewhere, RAGNI] {
            fixture.run(&mut host, &camera, &tile_answer());
            assert_eq!(host.count(), 5);
            // Nor are tiles in view evicted for one another, forever.
            let before = host.textures.clone();
            fixture.tick(&mut host, &camera);
            fixture.settle();
            fixture.tick(&mut host, &camera);
            assert_eq!(host.textures, before);
        }
        // The rest of the mod took some of the room.
        host.bytes = TILE_BYTES * 3 + 1;
        host.images = 100;
        let taken = TILE_BYTES;
        host.textures.insert("other".to_owned(), taken);
        host.bytes += TILE_BYTES * 3;
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(host.textures.contains_key("other"));
        assert_eq!(host.count(), 6);
    }

    #[test]
    fn nothing_is_loaded_without_textures() {
        let mut fixture = Fixture::new("unavailable");
        let mut host = FakeHost::new(4096);
        host.images = 0;
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(host.requests.is_empty());
        assert!(fixture.loader.worker.is_none());
    }

    #[test]
    fn coarser_tiles_stand_in_for_missing_ones() {
        let mut fixture = Fixture::new("stand_in");
        let key = tiles_in_view(&RAGNI, &VIEWPORT)[0];
        let above = ancestor(key, 2);
        let handle = TileGpuHandle::new(above).unwrap();
        let _ = fixture
            .loader
            .cache
            .insert(above, handle.clone(), TILE_BYTES);
        let visible = fixture.loader.visible(&RAGNI, &VIEWPORT);
        let tile = visible.iter().find(|tile| tile.key == key).unwrap();
        assert_eq!(tile.texture, handle.name);
        let (left, top) = ((key.x % 4) as f32 / 4.0, (key.z % 4) as f32 / 4.0);
        assert_eq!(tile.uv[0], [left, top]);
        assert_eq!(tile.uv[2], [left + 0.25, top + 0.25]);

        // North is up: the image's top right is the north-east-most corner, its top left west.
        let [top_left, top_right, bottom_right, bottom_left] = tile.corners;
        assert!(top_right[0] > top_left[0] && top_right[1] > top_left[1]);
        assert!(bottom_left[0] < top_left[0] && bottom_left[1] > top_left[1]);
        assert!(bottom_right[1] > top_right[1]);
    }

    #[test]
    fn missing_tiles_are_asked_for_once() {
        let mut fixture = Fixture::new("missing");
        let mut host = FakeHost::new(4096);
        fixture.run(&mut host, &RAGNI, &response(404, Vec::new()));
        let asked = host.requests.len();
        let urls: HashSet<_> = host.requests.iter().map(|(url, _)| url).collect();
        assert_eq!(urls.len(), asked);
        fixture.now += MAX_COOLDOWN;
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert_eq!(host.requests.len(), asked);
        fixture.now += MISSING_COOLDOWN;
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));
    }

    #[test]
    fn failures_are_retried_less_and_less() {
        let mut fixture = Fixture::new("failures");
        let mut host = FakeHost::new(4096);
        let failures = [
            response(500, Vec::new()),
            HttpOutcome::Failed(HttpFailure::Timeout),
            response(200, b"<html>".to_vec()),
            // Not of a tile's size.
            response(200, encode_rgba(1, 1, &[1, 2, 3, 4])),
        ];
        let mut wait = FIRST_COOLDOWN;
        for failure in &failures {
            let before = host.requests.len();
            fixture.run(&mut host, &RAGNI, failure);
            assert!(host.requests.len() > before);
            let after = host.requests.len();
            fixture.now += wait - Duration::from_millis(1);
            fixture.run(&mut host, &RAGNI, failure);
            assert_eq!(host.requests.len(), after);
            fixture.now += Duration::from_millis(1);
            wait *= 2;
        }
        assert!(!fixture.loader.dir.exists());
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));
        assert!(fixture.loader.cooldowns.is_empty());
    }

    #[test]
    fn a_refused_request_pauses_all() {
        let mut fixture = Fixture::new("refused");
        let mut host = FakeHost::new(4096);
        for (refusal, pause) in [
            (HttpRefusal::TooMany, BUSY_PAUSE),
            (HttpRefusal::NotPermitted, REFUSED_PAUSE),
        ] {
            host.refusal = Some(refusal);
            let before = host.requests.len();
            fixture.run(&mut host, &RAGNI, &tile_answer());
            // `run` answers the refused one, which nothing is waiting for.
            assert_eq!(host.requests.len(), before + 1);
            fixture.now += pause;
        }
        host.refusal = None;
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));
    }

    #[test]
    fn downloads_are_few_and_given_up_in_time() {
        let mut fixture = Fixture::new("timeout");
        let mut host = FakeHost::new(4096);
        for _ in 0..5 {
            fixture.tick(&mut host, &RAGNI);
            fixture.settle();
        }
        assert_eq!(host.requests.len(), MAX_DOWNLOADS);
        fixture.now += DOWNLOAD_TIMEOUT;
        fixture.tick(&mut host, &RAGNI);
        assert_eq!(host.requests.len(), MAX_DOWNLOADS * 2);
        // A late answer is this module's, and changes nothing.
        let late = host.requests[0].1;
        assert!(
            fixture
                .loader
                .finish_download(late, &tile_answer(), fixture.now)
        );
        assert!(fixture.loader.loading.is_empty());
    }

    #[test]
    fn answers_to_other_requests_are_ignored() {
        let mut fixture = Fixture::new("others");
        for token in [0, 1, crate::features::territory_sync::TERRITORY_TOKEN] {
            assert!(!fixture.loader.on_http_response(&ClientHttpResponseEvent {
                owner: MOD_ID,
                ticket: HttpTicket(1),
                token,
                outcome: &tile_answer(),
            }));
        }
        assert!(fixture.loader.worker.is_none());
    }

    #[test]
    fn blank_tiles_take_no_texture() {
        let mut fixture = Fixture::new("blank");
        let mut host = FakeHost::new(4096);
        fixture.run(&mut host, &RAGNI, &response(200, tile_png(0)));
        assert_eq!(host.count(), 0);
        let asked = host.requests.len();
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert_eq!(host.requests.len(), asked);
    }

    #[test]
    fn textures_left_behind_are_replaced() {
        let mut fixture = Fixture::new("left_behind");
        let mut host = FakeHost::new(4096);
        for key in tiles_in_view(&RAGNI, &VIEWPORT) {
            let name = TileGpuHandle::new(key).unwrap().name;
            host.textures.insert(name, 4);
        }
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));
    }

    /// Two parts next to each other, around Ragni.
    fn parts() -> Vec<MapPart> {
        let part = |name: &str, digit: &str, area| MapPart {
            name: name.to_owned(),
            url: format!("https://cdn.wynntils.com/static/Reference/maps/{name}.png"),
            md5: digit.repeat(32),
            area,
        };
        vec![
            part("west", "a", WorldRect::new(-1086, -1836, -830, -1324)),
            part("east", "b", WorldRect::new(-830, -1836, -574, -1324)),
        ]
    }

    fn part_answer() -> HttpOutcome {
        static PNG: OnceLock<Vec<u8>> = OnceLock::new();
        let png = PNG.get_or_init(|| encode_rgba(256, 512, &[90, 90, 90, 255].repeat(256 * 512)));
        response(200, png.clone())
    }

    /// Looks at the border between both parts.
    const AMONG_PARTS: Camera = Camera::new(-830.0, -1580.0, 2.0);

    #[test]
    fn parts_are_preferred_and_drawn_flat() {
        let mut fixture = Fixture::new("parts");
        let mut host = FakeHost::new(4096);
        fixture.loader.set_parts(&mut host, parts());
        fixture.run(&mut host, &AMONG_PARTS, &part_answer());
        let urls: Vec<_> = host.requests.iter().map(|(url, _)| url.clone()).collect();
        assert_eq!(
            urls,
            parts().into_iter().map(|part| part.url).collect::<Vec<_>>()
        );
        let crisp = DynamicTextureSampler::new(
            DynamicTextureFilter::Nearest,
            DynamicTextureAddress::ClampToEdge,
        );
        assert_eq!(host.sampler, Some(crisp));

        let visible = fixture.loader.visible(&AMONG_PARTS, &VIEWPORT);
        assert_eq!(visible.len(), 2);
        // The west one ends in the middle of the screen, where the east one starts.
        assert_eq!(
            visible[0].corners,
            [
                [-192.0, -332.0],
                [320.0, -332.0],
                [320.0, 692.0],
                [-192.0, 692.0]
            ]
        );
        assert_eq!(visible[1].corners[0], visible[0].corners[1]);
        let mut recorder = Recorder::default();
        assert!(
            fixture
                .loader
                .draw_tiles(&mut recorder, &AMONG_PARTS, VIEWPORT)
        );
        assert_eq!(recorder.quads.len(), 2);
    }

    #[test]
    fn other_sizes_of_a_part_come_from_the_disk() {
        let mut fixture = Fixture::new("sizes");
        let mut host = FakeHost::new(4096);
        fixture.loader.set_parts(&mut host, parts());
        fixture.run(&mut host, &AMONG_PARTS, &part_answer());
        let whole = 256 * 512 * 4;
        assert!(host.textures.values().all(|bytes| *bytes == whole));

        let far = Camera::new(-830.0, -1580.0, 0.25);
        // The whole ones stand in at first.
        assert_eq!(fixture.loader.visible(&far, &VIEWPORT).len(), 2);
        fixture.run(&mut host, &far, &part_answer());
        assert_eq!(host.requests.len(), 2);
        let halved = host.textures.values().filter(|bytes| **bytes == whole / 4);
        assert_eq!(halved.count(), 2);
        assert_eq!(fixture.loader.cache.bytes(), 2 * whole + 2 * whole / 4);

        // Nor are they downloaded again by the next loader.
        fixture.loader.free_all(&mut host);
        fixture.loader.set_parts(&mut host, parts());
        fixture.run(&mut host, &far, &part_answer());
        assert_eq!(host.requests.len(), 2);
    }

    #[test]
    fn the_official_map_stands_in_for_parts_that_fail() {
        let mut fixture = Fixture::new("fallback");
        let mut host = FakeHost::new(4096);
        fixture.loader.set_parts(&mut host, parts());
        // What answers isn't of a part's size, but is of a tile's.
        fixture.run(&mut host, &AMONG_PARTS, &tile_answer());
        let official = |host: &FakeHost| {
            let urls = host.requests.iter().map(|(url, _)| url);
            urls.filter(|url| url.starts_with(TILES_URL)).count()
        };
        assert!(official(&host) > 0);
        let mut recorder = Recorder::default();
        assert!(
            fixture
                .loader
                .draw_tiles(&mut recorder, &AMONG_PARTS, VIEWPORT)
        );
        assert!(recorder.quads.iter().all(|name| !name.contains("map/128_")));

        // The parts take over once they can be had.
        fixture.now += FIRST_COOLDOWN;
        let before = official(&host);
        fixture.run(&mut host, &AMONG_PARTS, &part_answer());
        assert_eq!(official(&host), before);
        let visible = fixture.loader.visible(&AMONG_PARTS, &VIEWPORT);
        assert_eq!(visible.len(), 2);
        assert!(visible.iter().all(|tile| part_index(tile.key).is_some()));
    }

    #[test]
    fn the_list_of_parts_is_fetched_and_replaces_the_official_map() {
        use crate::core::wynntils_cdn::samples::MAPS;
        let mut fixture = Fixture::new("list");
        let mut host = FakeHost::new(4096);
        let dir = fixture.loader.dir.clone();
        fixture.loader.part_list = Some(CachedFetch::maps_in(&dir));
        fixture.loader.update_part_list(&mut host, Moment::now());
        let (url, token) = host.requests.pop().unwrap();
        assert!(url.ends_with("/Reference/maps.json"));
        // Meanwhile, and without the list, the official map is all there is.
        fixture.run(&mut host, &RAGNI, &tile_answer());
        assert!(fixture.shows_everything(&RAGNI));

        let list = response(200, MAPS.into());
        assert!(fixture.loader.on_http_response(&ClientHttpResponseEvent {
            owner: MOD_ID,
            ticket: HttpTicket(1),
            token,
            outcome: &list,
        }));
        let requests = host.requests.len();
        fixture.loader.update_part_list(&mut host, Moment::now());
        assert_eq!(fixture.loader.parts.len(), 2);
        assert_eq!(host.count(), 0);
        assert_eq!(host.requests.len(), requests);
        let north = Camera::new(-1024.0, -5600.0, 1.0);
        assert_eq!(fixture.loader.parts_in_view(&north, &VIEWPORT).len(), 2);
        assert!(fixture.loader.parts_in_view(&RAGNI, &VIEWPORT).is_empty());
    }

    #[test]
    fn parts_are_halved_when_seen_from_afar() {
        for (scale, halvings) in [
            (8.0, 0),
            (0.5, 0),
            (0.26, 0),
            (0.25, 1),
            (0.04, 3),
            (1e-9, 4),
        ] {
            assert_eq!(halvings_for_scale(scale), halvings, "{scale}");
        }
        assert_eq!(file_key(part_key(7, 3)), part_key(7, 0));
        let tile = TileKey::new(TOP_LEVEL, 0, 0);
        assert_eq!((part_index(tile), file_key(tile)), (None, tile));
    }

    #[test]
    fn parts_keep_to_the_budget() {
        let mut fixture = Fixture::new("part_budget");
        let mut host = FakeHost::new(4096);
        // Room for one of the two.
        host.bytes = 256 * 512 * 4 + 1;
        fixture.loader.set_parts(&mut host, parts());
        fixture.run(&mut host, &AMONG_PARTS, &part_answer());
        assert_eq!(host.count(), 1);
    }

    #[test]
    fn the_oldest_files_are_deleted() {
        let fixture = Fixture::new("prune");
        let dir = &fixture.loader.dir;
        assert!(prune(dir, 0).is_err());
        let start = SystemTime::now() - Duration::from_secs(1000);
        for age in 0..4_u64 {
            let file = dir.join(format!("0_0_{age}.png"));
            save(&file, &[0; 10]).unwrap();
            let modified = start + Duration::from_secs(age);
            let file = fs::File::options().write(true).open(file).unwrap();
            file.set_modified(modified).unwrap();
        }
        fs::write(dir.join("notes.txt"), [0; 100]).unwrap();
        prune(dir, 25).unwrap();
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["0_0_2.png", "0_0_3.png", "notes.txt"]);
    }
}
