//! Map tiles: where they are in the world and on screen, which ones a view needs, and which ones
//! stay on the GPU.
//!
//! Tiles form a pyramid. At level 0 a texel is one block, and each level above doubles that, so a
//! level `n` tile covers the same ground as four of level `n - 1`. Every level's tile (0, 0) has
//! its north-west corner at the world's origin; x grows east and z grows south, down the screen.

use std::collections::{BTreeMap, HashMap};

const BYTES_PER_PIXEL: usize = 4;

/// An area of the world in blocks, its `max` edges excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldRect {
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
}

impl WorldRect {
    /// Everything the world map shows: the four provinces, Fruma and the Realm of Light. Quest
    /// instances and the Void are built elsewhere, far outside it.
    pub const WORLD: Self = Self::new(-2560, -6656, 2048, 0);

    pub const fn new(min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> Self {
        Self {
            min_x,
            min_z,
            max_x,
            max_z,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.min_x >= self.max_x || self.min_z >= self.max_z
    }

    pub fn contains(&self, x: f64, z: f64) -> bool {
        x >= f64::from(self.min_x)
            && x < f64::from(self.max_x)
            && z >= f64::from(self.min_z)
            && z < f64::from(self.max_z)
    }
}

/// A province of the world map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Wynn,
    Gavel,
    Corkus,
    SilentExpanse,
}

impl Region {
    /// The Silent Expanse comes first, as Wynn's rectangle surrounds it.
    pub const ALL: [Self; 4] = [Self::SilentExpanse, Self::Corkus, Self::Gavel, Self::Wynn];

    /// The rectangle around the region's guild territories. Borders aren't straight, so a place
    /// right next to one may be on the wrong side.
    pub const fn bounds(self) -> WorldRect {
        match self {
            Self::Wynn => WorldRect::new(-965, -2280, 1490, -240),
            Self::Gavel => WorldRect::new(-2180, -6656, 1600, -4000),
            Self::Corkus => WorldRect::new(-2030, -3430, -1215, -2050),
            Self::SilentExpanse => WorldRect::new(455, -1130, 1400, -320),
        }
    }

    /// The region at a position, `None` at sea, in Fruma and off the map.
    pub fn at(x: f64, z: f64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|region| region.bounds().contains(x, z))
    }
}

/// A tile of the pyramid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileKey {
    pub level: u8,
    pub x: i32,
    pub z: i32,
}

impl TileKey {
    pub const fn new(level: u8, x: i32, z: i32) -> Self {
        Self { level, x, z }
    }

    /// The tile one level up that covers this one, to draw while this one loads.
    pub fn parent(self) -> Self {
        Self::new(
            self.level.saturating_add(1),
            self.x.div_euclid(2),
            self.z.div_euclid(2),
        )
    }

    /// The four tiles one level down, in the order [`RgbaImage::overview`] takes them: north-west,
    /// north-east, south-west, south-east. `None` at level 0.
    pub fn children(self) -> Option<[Self; 4]> {
        let level = self.level.checked_sub(1)?;
        let (x, z) = (self.x.saturating_mul(2), self.z.saturating_mul(2));
        let (east, south) = (x.saturating_add(1), z.saturating_add(1));
        Some([
            Self::new(level, x, z),
            Self::new(level, east, z),
            Self::new(level, x, south),
            Self::new(level, east, south),
        ])
    }
}

/// Where the map is drawn, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ScreenRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
}

/// What the map looks at: the world position in the viewport's center, and the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f64,
    pub z: f64,
    /// Screen pixels per block. The unit is the viewport's: with GUI pixels, levels are picked as
    /// if the GUI scale were 1.
    pub scale: f64,
}

impl Camera {
    pub const fn new(x: f64, z: f64, scale: f64) -> Self {
        Self { x, z, scale }
    }

    pub fn world_to_screen(&self, viewport: &ScreenRect, x: f64, z: f64) -> (f64, f64) {
        let (center_x, center_y) = viewport.center();
        (
            center_x + (x - self.x) * self.scale,
            center_y + (z - self.z) * self.scale,
        )
    }

    /// The world `(x, z)` under a screen position.
    pub fn screen_to_world(&self, viewport: &ScreenRect, x: f64, y: f64) -> (f64, f64) {
        let (center_x, center_y) = viewport.center();
        (
            self.x + (x - center_x) / self.scale,
            self.z + (y - center_y) / self.scale,
        )
    }

    /// Whether anything can be drawn with it.
    fn sees(&self, viewport: &ScreenRect) -> bool {
        let numbers = [self.x, self.z, self.scale, viewport.x, viewport.y];
        numbers.iter().all(|number| number.is_finite())
            && self.scale > 0.0
            && viewport.width > 0.0
            && viewport.height > 0.0
    }
}

/// How the world is cut into tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileGrid {
    tile_size: u32,
    max_level: u8,
    bounds: WorldRect,
}

impl TileGrid {
    pub const MAX_TILE_SIZE: u32 = 4096;
    pub const MAX_LEVEL: u8 = 12;

    /// A grid of `tile_size`-pixel square tiles over `bounds`, with levels 0 to `max_level`.
    /// `None` unless the size is a power of two, so tiles halve exactly, and both are at most
    /// [`Self::MAX_TILE_SIZE`] and [`Self::MAX_LEVEL`].
    pub fn new(tile_size: u32, max_level: u8, bounds: WorldRect) -> Option<Self> {
        let valid = tile_size.is_power_of_two()
            && tile_size <= Self::MAX_TILE_SIZE
            && max_level <= Self::MAX_LEVEL;
        valid.then_some(Self {
            tile_size,
            max_level,
            bounds,
        })
    }

    pub fn tile_size(&self) -> u32 {
        self.tile_size
    }

    pub fn max_level(&self) -> u8 {
        self.max_level
    }

    /// GPU bytes of one RGBA tile.
    pub fn tile_bytes(&self) -> u64 {
        u64::from(self.tile_size).pow(2) * BYTES_PER_PIXEL as u64
    }

    /// The side of a level's tiles, in blocks. Levels past the last one count as the last.
    pub fn tile_span(&self, level: u8) -> u32 {
        self.tile_size << level.min(self.max_level)
    }

    /// The level to draw at `scale` pixels per block: the coarsest that still has a texel for
    /// every pixel, or the nearest there is.
    pub fn level_for_scale(&self, scale: f64) -> u8 {
        // The cast saturates: at 0 when zoomed in, and for a scale that isn't a number.
        let level = (1.0 / scale).log2().floor() as u8;
        level.min(self.max_level)
    }

    /// The tile holding a world position, whether or not the map covers it.
    pub fn tile_at(&self, level: u8, x: f64, z: f64) -> TileKey {
        let level = level.min(self.max_level);
        let span = f64::from(self.tile_span(level));
        TileKey::new(level, (x / span).floor() as i32, (z / span).floor() as i32)
    }

    /// A world position in a tile's texels, from its north-west corner. It is outside
    /// `0..tile_size` if the tile doesn't hold the position.
    pub fn world_to_texel(&self, key: TileKey, x: f64, z: f64) -> (f64, f64) {
        let (origin_x, origin_z) = self.tile_origin(key);
        let blocks = self.blocks_per_texel(key.level);
        ((x - origin_x) / blocks, (z - origin_z) / blocks)
    }

    /// The world `(x, z)` of a position in a tile's texels.
    pub fn texel_to_world(&self, key: TileKey, x: f64, y: f64) -> (f64, f64) {
        let (origin_x, origin_z) = self.tile_origin(key);
        let blocks = self.blocks_per_texel(key.level);
        (origin_x + x * blocks, origin_z + y * blocks)
    }

    /// Where a tile is drawn.
    pub fn tile_on_screen(
        &self,
        key: TileKey,
        viewport: &ScreenRect,
        camera: &Camera,
    ) -> ScreenRect {
        let (origin_x, origin_z) = self.tile_origin(key);
        let (x, y) = camera.world_to_screen(viewport, origin_x, origin_z);
        let side = f64::from(self.tile_span(key.level)) * camera.scale;
        ScreenRect::new(x, y, side, side)
    }

    /// The tiles to have for a view: those in the viewport, nearest to its center first, then the
    /// `margin` rings of tiles around it, to load before the map is dragged there. Tiles outside
    /// the grid's bounds are left out.
    pub fn visible_tiles(
        &self,
        viewport: &ScreenRect,
        camera: &Camera,
        margin: u32,
    ) -> Vec<TileKey> {
        if self.bounds.is_empty() || !camera.sees(viewport) {
            return Vec::new();
        }
        let level = self.level_for_scale(camera.scale);
        let span = f64::from(self.tile_span(level));
        let (left, top) = camera.screen_to_world(viewport, viewport.x, viewport.y);
        let (right, bottom) = camera.screen_to_world(
            viewport,
            viewport.x + viewport.width,
            viewport.y + viewport.height,
        );
        let seen_x = TileRange::covering(left, right, span);
        let seen_z = TileRange::covering(top, bottom, span);
        let map_x = TileRange::covering(self.bounds.min_x.into(), self.bounds.max_x.into(), span);
        let map_z = TileRange::covering(self.bounds.min_z.into(), self.bounds.max_z.into(), span);
        let wanted_x = seen_x.grow(margin).clip(map_x);
        let wanted_z = seen_z.grow(margin).clip(map_z);

        let (center_x, center_z) = (camera.x / span, camera.z / span);
        let mut tiles = Vec::new();
        for z in wanted_z.first..=wanted_z.last {
            for x in wanted_x.first..=wanted_x.last {
                let prefetched = !(seen_x.contains(x) && seen_z.contains(z));
                let distance =
                    (x as f64 + 0.5 - center_x).powi(2) + (z as f64 + 0.5 - center_z).powi(2);
                // Clipped to the bounds, which are `i32`.
                tiles.push((
                    prefetched,
                    distance,
                    TileKey::new(level, x as i32, z as i32),
                ));
            }
        }
        tiles.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        tiles.into_iter().map(|(_, _, key)| key).collect()
    }

    fn blocks_per_texel(&self, level: u8) -> f64 {
        f64::from(1_u32 << level.min(self.max_level))
    }

    fn tile_origin(&self, key: TileKey) -> (f64, f64) {
        let span = f64::from(self.tile_span(key.level));
        (f64::from(key.x) * span, f64::from(key.z) * span)
    }
}

/// Tile coordinates along one axis, both ends included; none if `last < first`.
#[derive(Clone, Copy, Debug)]
struct TileRange {
    first: i64,
    last: i64,
}

impl TileRange {
    /// The tiles that `min..max` overlaps, in blocks. One it merely touches isn't among them.
    fn covering(min: f64, max: f64, span: f64) -> Self {
        Self {
            first: (min / span).floor() as i64,
            last: ((max / span).ceil() as i64).saturating_sub(1),
        }
    }

    fn grow(self, margin: u32) -> Self {
        Self {
            first: self.first.saturating_sub(margin.into()),
            last: self.last.saturating_add(margin.into()),
        }
    }

    fn clip(self, other: Self) -> Self {
        Self {
            first: self.first.max(other.first),
            last: self.last.min(other.last),
        }
    }

    fn contains(self, tile: i64) -> bool {
        (self.first..=self.last).contains(&tile)
    }
}

/// How much a [`TileCache`] may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileBudget {
    pub tiles: u32,
    pub bytes: u64,
}

impl TileBudget {
    /// All that Horizon grants one mod (`DYNAMIC_TEXTURE_MOD_IMAGES` and
    /// `DYNAMIC_TEXTURE_MOD_BYTES`), for all of its textures together.
    pub const HORIZON: Self = Self::new(4096, 512 << 20);

    pub const fn new(tiles: u32, bytes: u64) -> Self {
        Self { tiles, bytes }
    }

    /// The tighter of both budgets on each count.
    pub fn min(self, other: Self) -> Self {
        Self::new(self.tiles.min(other.tiles), self.bytes.min(other.bytes))
    }
}

#[derive(Debug)]
struct CachedTile<T> {
    handle: T,
    bytes: u64,
    used: u64,
}

/// Handles of the tiles on the GPU, the least recently used of which make room for new ones.
///
/// Every handle that leaves the cache is returned, for its texture to be freed. Horizon refuses a
/// texture that would pass its budget, so uploading a tile takes three steps: free what
/// [`Self::make_room`] returns, create the texture, then [`Self::insert`] it.
#[derive(Debug)]
pub struct TileCache<T> {
    tiles: HashMap<TileKey, CachedTile<T>>,
    /// The keys of `tiles` by when they were last used.
    order: BTreeMap<u64, TileKey>,
    clock: u64,
    bytes: u64,
    budget: TileBudget,
}

impl<T> TileCache<T> {
    pub fn new(budget: TileBudget) -> Self {
        Self {
            tiles: HashMap::new(),
            order: BTreeMap::new(),
            clock: 0,
            bytes: 0,
            budget,
        }
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Bytes of all the tiles held.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn budget(&self) -> TileBudget {
        self.budget
    }

    pub fn contains(&self, key: &TileKey) -> bool {
        self.tiles.contains_key(key)
    }

    /// A tile's handle, marking the tile as just used.
    pub fn get(&mut self, key: &TileKey) -> Option<&T> {
        let tile = self.tiles.get_mut(key)?;
        self.order.remove(&tile.used);
        self.clock += 1;
        tile.used = self.clock;
        self.order.insert(self.clock, *key);
        Some(&tile.handle)
    }

    /// Evicts tiles until one of `bytes` fits. Nothing is evicted for a tile that never will,
    /// which [`Self::accepts`] tells.
    #[must_use = "the textures of evicted tiles must be freed"]
    pub fn make_room(&mut self, bytes: u64) -> Vec<(TileKey, T)> {
        if !self.accepts(bytes) {
            return Vec::new();
        }
        self.shrink_to(TileBudget::new(
            self.budget.tiles - 1,
            self.budget.bytes - bytes,
        ))
    }

    /// Whether a tile of `bytes` fits in the budget, were the cache empty.
    pub fn accepts(&self, bytes: u64) -> bool {
        self.budget.tiles > 0 && bytes <= self.budget.bytes
    }

    /// Adds a tile as just used, and returns the handles that are no longer held: the one `key`
    /// had, those evicted, and `handle` itself if the budget can't take it at all.
    ///
    /// The handle `key` had is returned even if it equals the new one. For new pixels in the same
    /// texture, update it in place and leave the cache alone.
    #[must_use = "the textures of evicted tiles must be freed"]
    pub fn insert(&mut self, key: TileKey, handle: T, bytes: u64) -> Vec<(TileKey, T)> {
        let mut evicted: Vec<_> = self
            .remove(&key)
            .map(|old| (key, old))
            .into_iter()
            .collect();
        if !self.accepts(bytes) {
            evicted.push((key, handle));
            return evicted;
        }
        evicted.extend(self.make_room(bytes));
        self.clock += 1;
        self.order.insert(self.clock, key);
        self.bytes += bytes;
        let used = self.clock;
        self.tiles.insert(
            key,
            CachedTile {
                handle,
                bytes,
                used,
            },
        );
        evicted
    }

    #[must_use = "the texture of a removed tile must be freed"]
    pub fn remove(&mut self, key: &TileKey) -> Option<T> {
        let tile = self.tiles.remove(key)?;
        self.order.remove(&tile.used);
        self.bytes -= tile.bytes;
        Some(tile.handle)
    }

    /// Empties the cache, least recently used first.
    #[must_use = "the textures of removed tiles must be freed"]
    pub fn clear(&mut self) -> Vec<(TileKey, T)> {
        self.shrink_to(TileBudget::new(0, 0))
    }

    /// Changes the budget, and evicts what no longer fits.
    #[must_use = "the textures of evicted tiles must be freed"]
    pub fn set_budget(&mut self, budget: TileBudget) -> Vec<(TileKey, T)> {
        self.budget = budget;
        self.shrink_to(budget)
    }

    /// The most the cache could hold given what `dynamic_texture_budget()` says is left, which
    /// already excludes its own tiles. The mod's other textures share that room, so pass
    /// [`Self::set_budget`] the [`TileBudget::min`] of this and the share meant for the map.
    pub fn attainable_budget(&self, remaining: TileBudget) -> TileBudget {
        let held = u32::try_from(self.len()).unwrap_or(u32::MAX);
        TileBudget::new(
            remaining.tiles.saturating_add(held),
            remaining.bytes.saturating_add(self.bytes),
        )
    }

    fn shrink_to(&mut self, limit: TileBudget) -> Vec<(TileKey, T)> {
        let mut evicted = Vec::new();
        while (self.len() > limit.tiles as usize || self.bytes > limit.bytes)
            && let Some((_, key)) = self.order.pop_first()
        {
            evicted.extend(self.remove(&key).map(|handle| (key, handle)));
        }
        evicted
    }
}

/// How [`RgbaImage::resize`] samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// One source pixel each, colors untouched.
    Nearest,
    /// The four nearest source pixels, blended. Halving averages every pixel exactly once; below
    /// half the size some are skipped, so halve repeatedly instead.
    Bilinear,
}

/// Straight-alpha RGBA pixels, row by row from the top, as `create_dynamic_texture` takes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl RgbaImage {
    /// `None` if a side is 0 or `pixels` isn't `width * height * 4` bytes.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let bytes = u64::from(width)
            .checked_mul(height.into())?
            .checked_mul(BYTES_PER_PIXEL as u64)?;
        (bytes > 0 && pixels.len() as u64 == bytes).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }

    /// The color at `(x, y)`, `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        (x < self.width && y < self.height).then(|| self.at(x as usize, y as usize))
    }

    /// The image at another size, of at least one pixel a side.
    pub fn resize(&self, width: u32, height: u32, filter: Filter) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let columns = samples(self.width, width, filter);
        let rows = samples(self.height, height, filter);
        let mut pixels = Vec::with_capacity(columns.len() * rows.len() * BYTES_PER_PIXEL);
        for row in &rows {
            for column in &columns {
                pixels.extend(match filter {
                    Filter::Nearest => self.at(column.first, row.first),
                    Filter::Bilinear => self.blend(column, row),
                });
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// The `tile_size`-pixel square tile above four others, given in [`TileKey::children`]'s
    /// order. Missing ones are left transparent.
    pub fn overview(tile_size: u32, children: [Option<&Self>; 4], filter: Filter) -> Self {
        let tile_size = tile_size.max(2).next_multiple_of(2);
        let half = tile_size / 2;
        let row_bytes = tile_size as usize * BYTES_PER_PIXEL;
        let half_bytes = row_bytes / 2;
        let mut pixels = vec![0; row_bytes * tile_size as usize];
        for (index, child) in children.into_iter().enumerate() {
            let Some(child) = child else { continue };
            let child = child.resize(half, half, filter);
            let left = index % 2 * half_bytes;
            let top = index / 2 * half as usize;
            for (row, source) in child.pixels.chunks_exact(half_bytes).enumerate() {
                let start = (top + row) * row_bytes + left;
                pixels[start..start + half_bytes].copy_from_slice(source);
            }
        }
        Self {
            width: tile_size,
            height: tile_size,
            pixels,
        }
    }

    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let start = (y * self.width as usize + x) * BYTES_PER_PIXEL;
        let pixel = &self.pixels[start..start + BYTES_PER_PIXEL];
        [pixel[0], pixel[1], pixel[2], pixel[3]]
    }

    /// Colors count by their opacity, or transparent pixels would darken the map's edges.
    fn blend(&self, column: &Sample, row: &Sample) -> [u8; 4] {
        let corners = [
            (
                column.first,
                row.first,
                (1.0 - column.mix) * (1.0 - row.mix),
            ),
            (column.second, row.first, column.mix * (1.0 - row.mix)),
            (column.first, row.second, (1.0 - column.mix) * row.mix),
            (column.second, row.second, column.mix * row.mix),
        ];
        let mut color = [0.0_f32; 3];
        let mut alpha = 0.0;
        for (x, y, weight) in corners {
            let [r, g, b, a] = self.at(x, y);
            let opacity = f32::from(a) * weight;
            alpha += opacity;
            for (sum, channel) in color.iter_mut().zip([r, g, b]) {
                *sum += f32::from(channel) * opacity;
            }
        }
        if alpha <= 0.0 {
            return [0; 4];
        }
        let [r, g, b] = color.map(|sum| (sum / alpha).round() as u8);
        [r, g, b, alpha.round() as u8]
    }
}

/// What one pixel along an axis is made of: two source pixels, and the second's share.
struct Sample {
    first: usize,
    second: usize,
    mix: f32,
}

fn samples(source: u32, target: u32, filter: Filter) -> Vec<Sample> {
    let last = source as usize - 1;
    let ratio = f64::from(source) / f64::from(target);
    (0..target)
        .map(|index| {
            // Pixel centers are half a pixel in.
            let center = (f64::from(index) + 0.5) * ratio;
            match filter {
                Filter::Nearest => {
                    let first = (center as usize).min(last);
                    Sample {
                        first,
                        second: first,
                        mix: 0.0,
                    }
                }
                Filter::Bilinear => {
                    let position = (center - 0.5).clamp(0.0, last as f64);
                    let first = position as usize;
                    Sample {
                        first,
                        second: (first + 1).min(last),
                        mix: position.fract() as f32,
                    }
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const VIEWPORT: ScreenRect = ScreenRect::new(10.0, 20.0, 800.0, 600.0);

    fn grid() -> TileGrid {
        TileGrid::new(512, 4, WorldRect::WORLD).unwrap()
    }

    fn key(x: i32) -> TileKey {
        TileKey::new(0, x, 0)
    }

    fn cache(tiles: u32, bytes: u64) -> TileCache<i32> {
        TileCache::new(TileBudget::new(tiles, bytes))
    }

    /// Fills a cache with tiles 0 to `count`, whose handles are their x.
    fn filled(tiles: u32, bytes: u64, count: i32, each: u64) -> TileCache<i32> {
        let mut cache = cache(tiles, bytes);
        for x in 0..count {
            assert!(cache.insert(key(x), x, each).is_empty());
        }
        cache
    }

    fn handles(evicted: Vec<(TileKey, i32)>) -> Vec<i32> {
        evicted.into_iter().map(|(_, handle)| handle).collect()
    }

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    fn image(width: u32, height: u32, pixels: &[[u8; 4]]) -> RgbaImage {
        RgbaImage::new(width, height, pixels.concat()).unwrap()
    }

    #[test]
    fn regions_hold_their_cities() {
        for (name, x, z, region) in [
            ("Ragni", -830.0, -1580.0, Region::Wynn),
            ("Detlas", 470.0, -1580.0, Region::Wynn),
            ("Nemract", 95.0, -2200.0, Region::Wynn),
            ("Almuj", 930.0, -1930.0, Region::Wynn),
            ("Troms", -815.0, -960.0, Region::Wynn),
            ("Cinfras", -440.0, -4920.0, Region::Gavel),
            ("Rodoroc", 1065.0, -5130.0, Region::Gavel),
            ("Llevigar", -1985.0, -4524.0, Region::Gavel),
            ("Corkus City", -1620.0, -2870.0, Region::Corkus),
            ("Lutho", 1005.0, -765.0, Region::SilentExpanse),
        ] {
            assert_eq!(Region::at(x, z), Some(region), "{name}");
        }
    }

    #[test]
    fn places_outside_the_provinces_have_no_region() {
        assert_eq!(Region::at(55.0, -3170.0), None, "Selchar, at sea");
        assert_eq!(Region::at(-1900.0, -1300.0), None, "Fruma");
        assert_eq!(Region::at(13500.0, -4000.0), None, "the Void");
        assert_eq!(Region::at(f64::NAN, 0.0), None);
    }

    #[test]
    fn regions_are_on_the_map() {
        let world = WorldRect::WORLD;
        for region in Region::ALL {
            let bounds = region.bounds();
            assert!(!bounds.is_empty());
            assert!(bounds.min_x >= world.min_x && bounds.max_x <= world.max_x);
            assert!(bounds.min_z >= world.min_z && bounds.max_z <= world.max_z);
        }
    }

    #[test]
    fn rect_excludes_its_max_edges() {
        let rect = WorldRect::new(-1, -1, 1, 1);
        assert!(rect.contains(-1.0, -1.0));
        assert!(rect.contains(0.999, 0.999));
        assert!(!rect.contains(1.0, 0.0));
        assert!(!rect.contains(0.0, 1.0));
        assert!(WorldRect::new(0, 0, 0, 5).is_empty());
    }

    #[test]
    fn grid_refuses_sizes_and_levels_it_cannot_halve_or_hold() {
        let new = |size, level| TileGrid::new(size, level, WorldRect::WORLD);
        assert!(new(0, 0).is_none());
        assert!(new(500, 0).is_none());
        assert!(new(8192, 0).is_none());
        assert!(new(512, 13).is_none());
        assert!(new(4096, 12).is_some());
        assert_eq!(new(1024, 3).unwrap().tile_bytes(), 4 << 20);
    }

    #[test]
    fn negative_positions_round_towards_the_north_west() {
        let grid = grid();
        assert_eq!(grid.tile_at(0, 0.0, 0.0), TileKey::new(0, 0, 0));
        assert_eq!(grid.tile_at(0, -0.5, -512.0), TileKey::new(0, -1, -1));
        assert_eq!(grid.tile_at(0, 511.9, -512.1), TileKey::new(0, 0, -2));
        assert_eq!(grid.tile_at(1, -1025.0, 1023.0), TileKey::new(1, -2, 0));
    }

    #[test]
    fn texels_and_world_positions_round_trip() {
        let grid = grid();
        for level in 0..=grid.max_level() {
            for (x, z) in [(-830.25, -1580.5), (0.0, 0.0), (2047.0, -6655.0)] {
                let tile = grid.tile_at(level, x, z);
                let (u, v) = grid.world_to_texel(tile, x, z);
                assert!((0.0..512.0).contains(&u) && (0.0..512.0).contains(&v));
                assert!(close(grid.texel_to_world(tile, u, v), (x, z)));
            }
        }
    }

    #[test]
    fn texels_cover_more_blocks_at_higher_levels() {
        let tile = TileKey::new(2, -1, 0);
        assert_eq!(grid().tile_span(2), 2048);
        assert_eq!(grid().texel_to_world(tile, 0.0, 0.0), (-2048.0, 0.0));
        assert_eq!(grid().texel_to_world(tile, 1.0, 1.0), (-2044.0, 4.0));
    }

    #[test]
    fn camera_is_centered_and_round_trips() {
        let camera = Camera::new(-440.0, -4920.0, 2.5);
        let center = camera.world_to_screen(&VIEWPORT, -440.0, -4920.0);
        assert_eq!(center, (410.0, 320.0));
        let south_east = camera.world_to_screen(&VIEWPORT, -430.0, -4918.0);
        assert_eq!(south_east, (435.0, 325.0));

        let (x, z) = camera.screen_to_world(&VIEWPORT, 33.0, 44.0);
        assert!(close(camera.world_to_screen(&VIEWPORT, x, z), (33.0, 44.0)));
    }

    #[test]
    fn neighboring_tiles_meet_on_screen() {
        let grid = grid();
        let camera = Camera::new(100.0, -300.0, 0.75);
        let tile = grid.tile_on_screen(TileKey::new(0, 0, -1), &VIEWPORT, &camera);
        let east = grid.tile_on_screen(TileKey::new(0, 1, -1), &VIEWPORT, &camera);
        assert_eq!((tile.width, tile.height), (384.0, 384.0));
        assert!(close((tile.x + tile.width, tile.y), (east.x, east.y)));
    }

    #[test]
    fn level_keeps_a_texel_for_every_pixel() {
        let grid = grid();
        for (scale, level) in [
            (10.0, 0),
            (1.0, 0),
            (0.51, 0),
            (0.5, 1),
            (0.3, 1),
            (0.25, 2),
            (0.001, 4),
            (0.0, 4),
            (f64::NAN, 0),
            (-1.0, 0),
        ] {
            assert_eq!(grid.level_for_scale(scale), level, "{scale}");
        }
    }

    #[test]
    fn parents_and_children_agree() {
        for tile in [TileKey::new(1, -3, 2), TileKey::new(3, 0, -1)] {
            for child in tile.children().unwrap() {
                assert_eq!(child.parent(), tile);
            }
        }
        assert_eq!(key(0).children(), None);
        let first = TileKey::new(1, -1, -1).children().unwrap()[0];
        assert_eq!(first, TileKey::new(0, -2, -2));
    }

    #[test]
    fn only_tiles_in_the_viewport_are_visible() {
        // 800x600 blocks around (0, -1024): x -400..400, z -1324..-724.
        let camera = Camera::new(0.0, -1024.0, 1.0);
        let tiles = grid().visible_tiles(&VIEWPORT, &camera, 0);
        let expected = [(-1, -3), (0, -3), (-1, -2), (0, -2)];
        assert_eq!(tiles.len(), expected.len());
        for (x, z) in expected {
            assert!(tiles.contains(&TileKey::new(0, x, z)));
        }
    }

    #[test]
    fn a_tile_the_viewport_only_touches_is_not_visible() {
        let viewport = ScreenRect::new(0.0, 0.0, 512.0, 512.0);
        let camera = Camera::new(256.0, -256.0, 1.0);
        let tiles = grid().visible_tiles(&viewport, &camera, 0);
        assert_eq!(tiles, [TileKey::new(0, 0, -1)]);
    }

    #[test]
    fn margin_follows_the_visible_tiles() {
        let camera = Camera::new(0.0, -2048.0, 1.0);
        let visible = grid().visible_tiles(&VIEWPORT, &camera, 0);
        let all = grid().visible_tiles(&VIEWPORT, &camera, 1);
        assert_eq!(all.len(), 16);
        assert_eq!(all[..visible.len()], visible);
        let unique: HashSet<_> = all.iter().collect();
        assert_eq!(unique.len(), all.len());
    }

    #[test]
    fn tiles_nearest_to_the_center_come_first() {
        let viewport = ScreenRect::new(0.0, 0.0, 2000.0, 2000.0);
        let camera = Camera::new(-440.0, -2920.0, 1.0);
        let tiles = grid().visible_tiles(&viewport, &camera, 0);
        assert_eq!(tiles[0], grid().tile_at(0, camera.x, camera.z));
    }

    #[test]
    fn tiles_stay_within_the_map() {
        let everything = Camera::new(0.0, -3000.0, 0.01);
        let tiles = grid().visible_tiles(&VIEWPORT, &everything, 3);
        // Level 4 tiles are 8192 blocks wide.
        assert_eq!(tiles.len(), 2);
        assert!(tiles.iter().all(|tile| tile.level == 4 && tile.z == -1));

        let away = Camera::new(20_000.0, 20_000.0, 1.0);
        assert!(grid().visible_tiles(&VIEWPORT, &away, 1).is_empty());
        let edge = Camera::new(2047.0, -1.0, 1.0);
        let tiles = grid().visible_tiles(&VIEWPORT, &edge, 1);
        assert!(tiles.iter().all(|tile| tile.x <= 3 && tile.z <= -1));
        assert!(!tiles.is_empty());
    }

    #[test]
    fn nothing_is_visible_through_a_broken_view() {
        let camera = Camera::new(0.0, -1000.0, 1.0);
        for viewport in [
            ScreenRect::new(0.0, 0.0, 0.0, 100.0),
            ScreenRect::new(0.0, 0.0, 100.0, -1.0),
            ScreenRect::new(0.0, 0.0, f64::NAN, 100.0),
        ] {
            assert!(grid().visible_tiles(&viewport, &camera, 1).is_empty());
        }
        for (x, scale) in [(0.0, 0.0), (0.0, -1.0), (0.0, f64::NAN), (f64::NAN, 1.0)] {
            let camera = Camera::new(x, -1000.0, scale);
            assert!(grid().visible_tiles(&VIEWPORT, &camera, 1).is_empty());
        }
        let nowhere = TileGrid::new(512, 0, WorldRect::new(0, 0, 0, 0)).unwrap();
        assert!(nowhere.visible_tiles(&VIEWPORT, &camera, 5).is_empty());
    }

    #[test]
    fn full_hd_view_fits_the_horizon_budget() {
        let screen = ScreenRect::new(0.0, 0.0, 1920.0, 1080.0);
        for size in [512, 1024] {
            let grid = TileGrid::new(size, 4, WorldRect::WORLD).unwrap();
            for scale in [0.05, 0.13, 0.26, 0.51, 1.0, 10.0] {
                let camera = Camera::new(0.0, -3000.0, scale);
                let tiles = grid.visible_tiles(&screen, &camera, 1).len() as u64;
                assert!(tiles <= TileBudget::HORIZON.tiles.into());
                assert!(tiles * grid.tile_bytes() <= TileBudget::HORIZON.bytes);
            }
        }
    }

    #[test]
    fn cache_evicts_the_least_recently_used_past_its_count() {
        let mut cache = filled(3, 1000, 3, 10);
        assert_eq!(cache.get(&key(0)), Some(&0));
        assert_eq!(handles(cache.insert(key(3), 3, 10)), [1]);
        assert_eq!(handles(cache.insert(key(4), 4, 10)), [2]);
        assert!(cache.contains(&key(0)));
        assert_eq!((cache.len(), cache.bytes()), (3, 30));
    }

    #[test]
    fn cache_evicts_as_many_as_the_bytes_need() {
        let mut cache = filled(100, 100, 4, 25);
        assert_eq!(handles(cache.insert(key(9), 9, 60)), [0, 1, 2]);
        assert_eq!((cache.len(), cache.bytes()), (2, 85));
    }

    #[test]
    fn looking_a_tile_up_without_using_it_keeps_its_age() {
        let mut cache = filled(2, 100, 2, 10);
        assert!(cache.contains(&key(0)));
        assert_eq!(cache.get(&key(7)), None);
        assert_eq!(handles(cache.insert(key(2), 2, 10)), [0]);
    }

    #[test]
    fn room_is_made_before_the_upload() {
        let mut cache = filled(2, 100, 2, 50);
        assert_eq!(handles(cache.make_room(50)), [0]);
        assert_eq!((cache.len(), cache.bytes()), (1, 50));
        assert!(cache.make_room(50).is_empty());
        assert!(cache.insert(key(2), 2, 50).is_empty());
    }

    #[test]
    fn replacing_a_tile_returns_its_old_handle_only() {
        let mut cache = filled(2, 100, 2, 50);
        assert_eq!(cache.insert(key(0), 10, 40), [(key(0), 0)]);
        assert_eq!(cache.get(&key(0)), Some(&10));
        assert_eq!((cache.len(), cache.bytes()), (2, 90));
    }

    #[test]
    fn a_tile_past_the_whole_budget_comes_straight_back() {
        let mut full = filled(2, 100, 2, 50);
        assert!(!full.accepts(101));
        assert!(full.make_room(101).is_empty());
        assert_eq!(handles(full.insert(key(5), 5, 101)), [5]);
        assert_eq!((full.len(), full.bytes()), (2, 100));

        assert_eq!(handles(cache(0, 100).insert(key(5), 5, 1)), [5]);
    }

    #[test]
    fn removing_gives_the_room_back() {
        let mut cache = filled(3, 100, 3, 30);
        assert_eq!(cache.remove(&key(1)), Some(1));
        assert_eq!(cache.remove(&key(1)), None);
        assert_eq!(cache.bytes(), 60);
        assert_eq!(handles(cache.clear()), [0, 2]);
        assert!(cache.is_empty());
        assert_eq!(cache.bytes(), 0);
    }

    #[test]
    fn a_smaller_budget_applies_at_once() {
        let mut cache = filled(4, 100, 4, 25);
        assert_eq!(handles(cache.set_budget(TileBudget::new(3, 60))), [0, 1]);
        assert_eq!(cache.budget(), TileBudget::new(3, 60));
        assert_eq!(cache.bytes(), 50);
    }

    #[test]
    fn budget_counts_what_the_cache_already_holds() {
        let cache = filled(4, 1000, 3, 100);
        // Other textures left room for 2 more tiles.
        let attainable = cache.attainable_budget(TileBudget::new(2, 200));
        assert_eq!(attainable, TileBudget::new(5, 500));
        assert_eq!(attainable.min(cache.budget()), TileBudget::new(4, 500));
    }

    #[test]
    fn cache_never_passes_its_budget_or_loses_a_handle() {
        let mut cache = cache(7, 500);
        let mut live = HashSet::new();
        let mut seed = 12345_u64;
        for handle in 0..2000 {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let tile = key((seed >> 33) as i32 % 20);
            if (seed >> 60).is_multiple_of(3) {
                cache.get(&tile);
            }
            live.insert(handle);
            for (_, freed) in cache.insert(tile, handle, (seed >> 40) % 600) {
                assert!(live.remove(&freed), "{freed} was freed twice");
            }
            assert!(cache.len() <= 7 && cache.bytes() <= 500);
            assert_eq!(cache.len(), live.len());
            assert_eq!(cache.order.len(), live.len());
        }
        let left: HashSet<_> = handles(cache.clear()).into_iter().collect();
        assert_eq!(left, live);
    }

    #[test]
    fn image_checks_its_length() {
        assert!(RgbaImage::new(2, 1, vec![0; 8]).is_some());
        assert!(RgbaImage::new(2, 1, vec![0; 7]).is_none());
        assert!(RgbaImage::new(0, 1, Vec::new()).is_none());
        assert!(RgbaImage::new(u32::MAX, u32::MAX, Vec::new()).is_none());
    }

    #[test]
    fn pixels_are_read_row_by_row() {
        let image = image(2, 2, &[[1; 4], [2; 4], [3; 4], [4; 4]]);
        assert_eq!(image.pixel(1, 0), Some([2; 4]));
        assert_eq!(image.pixel(0, 1), Some([3; 4]));
        assert_eq!(image.pixel(2, 0), None);
        assert_eq!(image.pixel(0, 2), None);
    }

    #[test]
    fn same_size_changes_nothing() {
        let image = image(2, 2, &[[9, 8, 7, 6], [5; 4], [255; 4], [1, 2, 3, 0]]);
        assert_eq!(image.resize(2, 2, Filter::Nearest), image);
        let blended = image.resize(2, 2, Filter::Bilinear);
        assert_eq!(blended.pixels()[..12], image.pixels()[..12]);
        assert_eq!(blended.pixel(1, 1), Some([0; 4]), "invisible color");
    }

    #[test]
    fn halving_averages_each_block_of_four() {
        let pixels: Vec<_> = [0, 10, 100, 100, 20, 30, 100, 104]
            .map(|v| [v, v, v, 255])
            .to_vec();
        let half = image(4, 2, &pixels).resize(2, 1, Filter::Bilinear);
        assert_eq!(
            half,
            image(2, 1, &[[15, 15, 15, 255], [101, 101, 101, 255]])
        );
    }

    #[test]
    fn nearest_keeps_source_colors() {
        let pixels: Vec<_> = (0..16).map(|v| [v, 0, 0, 255]).collect();
        let half = image(4, 4, &pixels).resize(2, 2, Filter::Nearest);
        let reds: Vec<_> = half.pixels().iter().step_by(4).copied().collect();
        assert_eq!(reds, [5, 7, 13, 15]);
    }

    #[test]
    fn transparent_pixels_do_not_darken_the_edges() {
        let edge = image(2, 1, &[[200, 100, 50, 255], [0, 0, 0, 0]]);
        let half = edge.resize(1, 1, Filter::Bilinear);
        assert_eq!(half.pixel(0, 0), Some([200, 100, 50, 128]));
    }

    #[test]
    fn odd_and_single_pixel_images_resize() {
        let row = image(3, 1, &[[0, 0, 0, 255], [90, 0, 0, 255], [0, 0, 0, 255]]);
        let one = row.resize(0, 0, Filter::Bilinear);
        assert_eq!((one.width(), one.height()), (1, 1));
        assert_eq!(one.pixel(0, 0), Some([90, 0, 0, 255]));

        let single = image(1, 1, &[[7, 8, 9, 255]]);
        for filter in [Filter::Nearest, Filter::Bilinear] {
            let grown = single.resize(3, 2, filter);
            assert_eq!(grown.into_pixels(), [7, 8, 9, 255].repeat(6));
        }
    }

    #[test]
    fn overview_puts_each_child_in_its_corner() {
        let children = [1, 2, 3].map(|v| image(4, 4, &[[v, v, v, 255]; 16]));
        let [north_west, north_east, south_east] = &children;
        let overview = RgbaImage::overview(
            4,
            [Some(north_west), Some(north_east), None, Some(south_east)],
            Filter::Bilinear,
        );
        assert_eq!((overview.width(), overview.height()), (4, 4));
        for (x, y, expected) in [
            (0, 0, [1, 1, 1, 255]),
            (1, 1, [1, 1, 1, 255]),
            (2, 0, [2, 2, 2, 255]),
            (3, 1, [2, 2, 2, 255]),
            (0, 2, [0; 4]),
            (1, 3, [0; 4]),
            (2, 2, [3, 3, 3, 255]),
            (3, 3, [3, 3, 3, 255]),
        ] {
            assert_eq!(overview.pixel(x, y), Some(expected), "({x}, {y})");
        }
    }
}
