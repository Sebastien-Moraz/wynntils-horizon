//! Where each HUD overlay sits, and the state machine of the editor that moves them.
//!
//! Like in Wynntils, an overlay is stored as an offset from one of nine screen anchors, never as
//! absolute pixels, so a layout survives a change of resolution or GUI scale. Wynntils keeps a
//! screen section and an alignment inside it; here [`Anchor`] is both, as aligning to the section
//! an overlay is in gives the same stability with one setting less.
//!
//! Rectangles are `[x, y, width, height]` in GUI pixels, as `DrawContext::fill` takes them.

use std::fmt::Write as _;

/// The smallest unscaled width and height of an overlay, as in Wynntils.
pub const MIN_SIZE: f32 = 3.0;
pub const MIN_SCALE: f32 = 0.25;
pub const MAX_SCALE: f32 = 4.0;
/// How far from a corner of the selected overlay its resize handle can be grabbed.
pub const HANDLE_REACH: f32 = 4.0;
/// How far an arrow key moves the selected overlay.
pub const NUDGE_STEP: f32 = 1.0;

pub const STATUS: &str = "status";
pub const QUEST: &str = "quest";
pub const LOOTRUN: &str = "lootrun";
pub const RAID: &str = "raid";
pub const BUFFS: &str = "buffs";
pub const DPS: &str = "dps";
pub const EMERALDS: &str = "emeralds";
pub const MINIMAP: &str = "minimap";

/// A cell of the 3×3 screen grid. An overlay aligns to the same side of the screen as its anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Anchor {
    #[default]
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor {
    /// Every anchor, row by row.
    pub const ALL: [Self; 9] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::Center,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    /// The name used in the settings file.
    pub const fn id(self) -> &'static str {
        match self {
            Self::TopLeft => "top_left",
            Self::TopCenter => "top_center",
            Self::TopRight => "top_right",
            Self::MiddleLeft => "middle_left",
            Self::Center => "center",
            Self::MiddleRight => "middle_right",
            Self::BottomLeft => "bottom_left",
            Self::BottomCenter => "bottom_center",
            Self::BottomRight => "bottom_right",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|anchor| anchor.id() == id)
    }

    /// The anchor whose third of the screen, on each axis, holds `point`.
    pub fn containing(viewport: [f32; 2], point: [f32; 2]) -> Self {
        let third = |axis: usize| {
            if point[axis] < viewport[axis] / 3.0 {
                0
            } else if point[axis] < viewport[axis] * 2.0 / 3.0 {
                1
            } else {
                2
            }
        };
        Self::ALL[third(1) * 3 + third(0)]
    }

    /// The top left corner of an overlay of `size` sitting exactly on this anchor.
    fn origin(self, viewport: [f32; 2], size: [f32; 2]) -> [f32; 2] {
        let cell = self as usize;
        let along = |axis: usize, step: usize| (viewport[axis] - size[axis]) * step as f32 / 2.0;
        [along(0, cell % 3), along(1, cell / 3)]
    }
}

/// The placement and look of one overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlaySpec {
    pub id: String,
    pub enabled: bool,
    pub anchor: Anchor,
    /// Pixels right of the anchored position; negative is left.
    pub offset_x: f32,
    /// Pixels below the anchored position; negative is above.
    pub offset_y: f32,
    /// Width before `scale`.
    pub width: f32,
    /// Height before `scale`.
    pub height: f32,
    pub scale: f32,
    /// From 0 (invisible) to 1.
    pub opacity: f32,
    /// Keeps the editor from moving or resizing it.
    pub locked: bool,
}

impl OverlaySpec {
    /// An enabled, unlocked and opaque overlay at its natural scale.
    pub fn new(id: impl Into<String>, anchor: Anchor, offset: [f32; 2], size: [f32; 2]) -> Self {
        Self {
            id: id.into(),
            enabled: true,
            anchor,
            offset_x: offset[0],
            offset_y: offset[1],
            width: size[0],
            height: size[1],
            scale: 1.0,
            opacity: 1.0,
            locked: false,
        }
    }

    /// The rectangle to draw in. It never leaves the viewport: an overlay past an edge is pushed
    /// back in, and one larger than the screen is cut to it.
    pub fn resolve_rect(&self, viewport: [f32; 2]) -> [f32; 4] {
        let viewport = clean_viewport(viewport);
        let size = self.size_in(viewport);
        let origin = self.anchor.origin(viewport, size);
        let place = |axis: usize, offset: f32| {
            let room = viewport[axis] - size[axis];
            clamp(origin[axis] + finite_or(offset, 0.0), 0.0, room)
        };
        [
            place(0, self.offset_x),
            place(1, self.offset_y),
            size[0],
            size[1],
        ]
    }

    /// Replaces out-of-range and non-finite values with usable ones.
    pub fn sanitize(&mut self) {
        self.offset_x = finite_or(self.offset_x, 0.0);
        self.offset_y = finite_or(self.offset_y, 0.0);
        self.width = clean_length(self.width);
        self.height = clean_length(self.height);
        self.scale = clean_scale(self.scale);
        self.opacity = clamp(finite_or(self.opacity, 1.0), 0.0, 1.0);
    }

    fn size_in(&self, viewport: [f32; 2]) -> [f32; 2] {
        let scale = clean_scale(self.scale);
        [
            (clean_length(self.width) * scale).min(viewport[0]),
            (clean_length(self.height) * scale).min(viewport[1]),
        ]
    }

    /// Sets the offsets that put the top left corner at `at`, keeping the anchor.
    fn place_at(&mut self, viewport: [f32; 2], at: [f32; 2]) {
        let origin = self.anchor.origin(viewport, self.size_in(viewport));
        self.offset_x = at[0] - origin[0];
        self.offset_y = at[1] - origin[1];
    }

    /// Puts the top left corner at `at`, anchored to the cell its center ends up in.
    fn reanchor_at(&mut self, viewport: [f32; 2], at: [f32; 2]) {
        let size = self.size_in(viewport);
        let center = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
        self.anchor = Anchor::containing(viewport, center);
        self.place_at(viewport, at);
    }
}

/// What Wynncraft's coordinate and compass banner takes of the top right corner.
pub const NATIVE_BANNER_HEIGHT: f32 = 38.0;
/// What Wynncraft's health and mana bars, its spell indicator and the hotbar take of the bottom.
pub const NATIVE_BARS_HEIGHT: f32 = 72.0;

/// The built-in overlays, bottom-most first, clear of Wynncraft's own HUD. Nothing overlaps on a
/// 480×270 GUI (1080p at GUI scale 4).
///
/// The status overlay repeats what Wynncraft's bars show, so it is hidden until it is turned on in
/// the editor, and then sits right above them.
pub fn default_layout() -> Vec<OverlaySpec> {
    const QUEST_TOP: f32 = NATIVE_BANNER_HEIGHT + 4.0;
    const ROOM_FOR_6_LINES: f32 = 76.0;
    let mut status = OverlaySpec::new(
        STATUS,
        Anchor::BottomCenter,
        [0.0, -NATIVE_BARS_HEIGHT - 4.0],
        [118.0, 42.0],
    );
    status.enabled = false;
    vec![
        // Clear of Horizon's FPS counter in the top left corner.
        OverlaySpec::new(MINIMAP, Anchor::TopLeft, [5.0, 18.0], [100.0, 100.0]),
        status,
        OverlaySpec::new(
            QUEST,
            Anchor::TopRight,
            [-5.0, QUEST_TOP],
            [170.0, ROOM_FOR_6_LINES],
        ),
        OverlaySpec::new(
            BUFFS,
            Anchor::TopRight,
            [-5.0, QUEST_TOP + ROOM_FOR_6_LINES + 2.0],
            [170.0, ROOM_FOR_6_LINES],
        ),
        OverlaySpec::new(LOOTRUN, Anchor::MiddleLeft, [5.0, 40.0], [130.0, 60.0]),
        // Wynntils has it on the left, where it would cover the lootrun overlay and the chat.
        OverlaySpec::new(RAID, Anchor::BottomRight, [-5.0, -42.0], [130.0, 28.0]),
        OverlaySpec::new(DPS, Anchor::BottomRight, [-5.0, -23.0], [100.0, 16.0]),
        OverlaySpec::new(EMERALDS, Anchor::BottomRight, [-5.0, -5.0], [100.0, 16.0]),
    ]
}

/// A resizable corner of an overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    const fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    const fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }

    /// Where this corner of `rect` is.
    pub fn of(self, [x, y, w, h]: [f32; 4]) -> [f32; 2] {
        [
            if self.is_left() { x } else { x + w },
            if self.is_top() { y } else { y + h },
        ]
    }
}

/// What part of an overlay the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body,
    Corner(Corner),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// A drag in progress. Each step starts over from `original`, so rounding never builds up and
/// dragging back to the start changes nothing.
#[derive(Clone, Debug)]
struct Drag {
    index: usize,
    part: Part,
    from: [f32; 2],
    original: OverlaySpec,
}

/// The visual layout editor: feed it pointer and key events, draw [`overlays`](Self::overlays).
///
/// Only the selected overlay shows resize handles. Disabled overlays can be selected by id, but
/// the pointer goes through them; locked ones can be selected but not moved or resized.
#[derive(Clone, Debug)]
pub struct OverlayEditor {
    overlays: Vec<OverlaySpec>,
    viewport: [f32; 2],
    grid: Option<f32>,
    selected: Option<usize>,
    drag: Option<Drag>,
}

impl OverlayEditor {
    /// Edits `overlays`, which are drawn in order: the last one is on top.
    pub fn new(mut overlays: Vec<OverlaySpec>, viewport: [f32; 2]) -> Self {
        overlays.iter_mut().for_each(OverlaySpec::sanitize);
        Self {
            overlays,
            viewport: clean_viewport(viewport),
            grid: None,
            selected: None,
            drag: None,
        }
    }

    pub fn overlays(&self) -> &[OverlaySpec] {
        &self.overlays
    }

    pub fn into_overlays(self) -> Vec<OverlaySpec> {
        self.overlays
    }

    /// Follows a change of window size or GUI scale. It ends a drag, whose start is now elsewhere.
    pub fn set_viewport(&mut self, viewport: [f32; 2]) {
        let viewport = clean_viewport(viewport);
        if viewport != self.viewport {
            self.pointer_up();
            self.viewport = viewport;
        }
    }

    pub fn grid(&self) -> Option<f32> {
        self.grid
    }

    /// Snaps what is dragged to multiples of `grid` pixels; `None` moves freely. It can change
    /// during a drag, for a key that suspends snapping.
    pub fn set_grid(&mut self, grid: Option<f32>) {
        self.grid = grid.filter(|step| step.is_finite() && *step > 0.0);
    }

    pub fn selected(&self) -> Option<&OverlaySpec> {
        self.overlays.get(self.selected?)
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Selects an overlay by id. An unknown id leaves the selection alone and returns `false`.
    pub fn select(&mut self, id: &str) -> bool {
        let Some(index) = self.overlays.iter().position(|spec| spec.id == id) else {
            return false;
        };
        self.pointer_up();
        self.selected = Some(index);
        true
    }

    pub fn deselect(&mut self) {
        self.pointer_up();
        self.selected = None;
    }

    /// The overlay under the pointer and which part of it: a handle of the selected overlay, or
    /// else the topmost body.
    pub fn hit_test(&self, at: [f32; 2]) -> Option<(&OverlaySpec, Part)> {
        let (index, part) = self.hit(at)?;
        Some((&self.overlays[index], part))
    }

    fn hit(&self, at: [f32; 2]) -> Option<(usize, Part)> {
        if let Some(index) = self.selected {
            let spec = &self.overlays[index];
            if spec.enabled
                && !spec.locked
                && let Some(corner) = corner_at(spec.resolve_rect(self.viewport), at)
            {
                return Some((index, Part::Corner(corner)));
            }
        }
        let index = self.overlays.iter().rposition(|spec| {
            let [x, y, w, h] = spec.resolve_rect(self.viewport);
            spec.enabled && (x..x + w).contains(&at[0]) && (y..y + h).contains(&at[1])
        })?;
        Some((index, Part::Body))
    }

    /// Selects what is under the pointer and starts dragging it, unless it is locked. Pressing on
    /// nothing deselects. Returns whether an overlay was hit.
    pub fn pointer_down(&mut self, at: [f32; 2]) -> bool {
        self.pointer_up();
        let Some((index, part)) = self.hit(at) else {
            self.selected = None;
            return false;
        };
        self.selected = Some(index);
        let original = self.overlays[index].clone();
        if !original.locked {
            self.drag = Some(Drag {
                index,
                part,
                from: at,
                original,
            });
        }
        true
    }

    /// Moves or resizes the dragged overlay. Returns whether a drag is in progress.
    pub fn pointer_move(&mut self, at: [f32; 2]) -> bool {
        let Some(drag) = &self.drag else {
            return false;
        };
        let delta = [at[0] - drag.from[0], at[1] - drag.from[1]];
        if !delta.iter().all(|moved| moved.is_finite()) {
            return true;
        }
        let mut spec = drag.original.clone();
        if delta != [0.0, 0.0] {
            let rect = spec.resolve_rect(self.viewport);
            match drag.part {
                Part::Body => self.move_from(&mut spec, rect, delta),
                Part::Corner(corner) => self.resize_from(&mut spec, rect, corner, delta),
            }
        }
        self.overlays[drag.index] = spec;
        true
    }

    /// Ends a drag, keeping its result. Returns whether there was one.
    pub fn pointer_up(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// Ends a drag, putting the overlay back where it was. Returns whether there was one.
    pub fn cancel_drag(&mut self) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        self.overlays[drag.index] = drag.original;
        true
    }

    fn move_from(&self, spec: &mut OverlaySpec, rect: [f32; 4], delta: [f32; 2]) {
        let along = |axis: usize| {
            let start = rect[axis];
            if delta[axis] == 0.0 {
                return start;
            }
            let room = self.viewport[axis] - rect[axis + 2];
            clamp(self.snap(start + delta[axis]), 0.0, room)
        };
        let at = [along(0), along(1)];
        spec.reanchor_at(self.viewport, at);
    }

    /// Moves one corner while the opposite one stays in place.
    fn resize_from(&self, spec: &mut OverlaySpec, rect: [f32; 4], corner: Corner, delta: [f32; 2]) {
        let scale = clean_scale(spec.scale);
        let min = MIN_SIZE * scale;
        let along = |axis: usize, drags_start: bool| {
            let (start, end) = (rect[axis], rect[axis] + rect[axis + 2]);
            if drags_start {
                let start = clamp(self.snap(start + delta[axis]), 0.0, end - min);
                (start, end - start)
            } else {
                let limit = self.viewport[axis];
                let end = self.snap(end + delta[axis]).min(limit).max(start + min);
                (start, end - start)
            }
        };
        let mut at = [rect[0], rect[1]];
        if delta[0] != 0.0 {
            let (x, width) = along(0, corner.is_left());
            at[0] = x;
            spec.width = width / scale;
        }
        if delta[1] != 0.0 {
            let (y, height) = along(1, corner.is_top());
            at[1] = y;
            spec.height = height / scale;
        }
        spec.reanchor_at(self.viewport, at);
    }

    fn snap(&self, position: f32) -> f32 {
        match self.grid {
            Some(step) => (position / step).round() * step,
            None => position,
        }
    }

    /// Moves the selected overlay by `step` pixels, ignoring the grid. Returns `false` if there is
    /// none or it is locked.
    pub fn nudge(&mut self, direction: Direction, step: f32) -> bool {
        self.pointer_up();
        let viewport = self.viewport;
        let Some(spec) = self.selected_unlocked().filter(|_| step.is_finite()) else {
            return false;
        };
        let [x, y, w, h] = spec.resolve_rect(viewport);
        let [dx, dy] = match direction {
            Direction::Up => [0.0, -step],
            Direction::Down => [0.0, step],
            Direction::Left => [-step, 0.0],
            Direction::Right => [step, 0.0],
        };
        let at = [
            clamp(x + dx, 0.0, viewport[0] - w),
            clamp(y + dy, 0.0, viewport[1] - h),
        ];
        spec.reanchor_at(viewport, at);
        true
    }

    /// Ties the selected overlay to another anchor without moving it on screen. Returns `false` if
    /// there is none or it is locked.
    pub fn set_anchor(&mut self, anchor: Anchor) -> bool {
        self.pointer_up();
        let viewport = self.viewport;
        let Some(spec) = self.selected_unlocked() else {
            return false;
        };
        let [x, y, ..] = spec.resolve_rect(viewport);
        spec.anchor = anchor;
        spec.place_at(viewport, [x, y]);
        true
    }

    /// Changes other settings of the selected overlay, locked or not: enabled, scale, opacity,
    /// lock. Values are brought back in range, and the id can't change. Returns `false` if nothing
    /// is selected.
    pub fn update_selected(&mut self, change: impl FnOnce(&mut OverlaySpec)) -> bool {
        self.pointer_up();
        let Some(spec) = self.selected.and_then(|index| self.overlays.get_mut(index)) else {
            return false;
        };
        let id = spec.id.clone();
        change(spec);
        spec.id = id;
        spec.sanitize();
        true
    }

    /// Restores the default settings of the selected overlay, locked or not. Returns `false` if
    /// there is none or it isn't built in.
    pub fn reset_selected(&mut self) -> bool {
        self.pointer_up();
        let Some(spec) = self.selected.and_then(|index| self.overlays.get_mut(index)) else {
            return false;
        };
        let Some(default) = default_layout()
            .into_iter()
            .find(|default| default.id == spec.id)
        else {
            return false;
        };
        *spec = default;
        true
    }

    /// Restores the default layout. Overlays that aren't built in are kept as they are, on top.
    pub fn reset_all(&mut self) {
        self.pointer_up();
        let selected = self.selected().map(|spec| spec.id.clone());
        let mut overlays = default_layout();
        for spec in std::mem::take(&mut self.overlays) {
            if overlays.iter().all(|kept| kept.id != spec.id) {
                overlays.push(spec);
            }
        }
        self.selected = selected.and_then(|id| overlays.iter().position(|spec| spec.id == id));
        self.overlays = overlays;
    }

    fn selected_unlocked(&mut self) -> Option<&mut OverlaySpec> {
        self.overlays
            .get_mut(self.selected?)
            .filter(|spec| !spec.locked)
    }
}

/// The corner whose handle is at `at`. Handles take at most a third of each side, so a small
/// overlay can still be grabbed by its middle.
fn corner_at(rect: [f32; 4], at: [f32; 2]) -> Option<Corner> {
    Corner::ALL.into_iter().find(|corner| {
        let position = corner.of(rect);
        let grabs = |axis: usize, is_start: bool| {
            // Positive towards the middle of the overlay.
            let distance = at[axis] - position[axis];
            let inwards = if is_start { distance } else { -distance };
            (-HANDLE_REACH..=HANDLE_REACH.min(rect[axis + 2] / 3.0)).contains(&inwards)
        };
        grabs(0, corner.is_left()) && grabs(1, corner.is_top())
    })
}

/// The layout as `[[overlays]]` tables that [`from_toml`] reads back. The settings parser skips
/// these tables, so they can be appended to the same file.
pub fn to_toml(overlays: &[OverlaySpec]) -> String {
    let mut out = String::new();
    for spec in overlays {
        let mut spec = spec.clone();
        spec.sanitize();
        if !out.is_empty() {
            out.push('\n');
        }
        // Writing to a `String` can't fail.
        let _ = write!(
            out,
            "[[overlays]]\n\
             id = {}\n\
             enabled = {}\n\
             anchor = \"{}\"\n\
             offset_x = {:?}\n\
             offset_y = {:?}\n\
             width = {:?}\n\
             height = {:?}\n\
             scale = {:?}\n\
             opacity = {:?}\n\
             locked = {}\n",
            quote(&spec.id),
            spec.enabled,
            spec.anchor.id(),
            spec.offset_x,
            spec.offset_y,
            spec.width,
            spec.height,
            spec.scale,
            spec.opacity,
            spec.locked,
        );
    }
    out
}

/// Reads the `[[overlays]]` tables of a TOML document, skipping everything else.
///
/// Never fails: a missing or malformed setting keeps its default, and a table without an id is
/// dropped, as is one that isn't built in and has no size. The last table with a given id wins.
/// Built-in overlays the document doesn't have are added with their defaults, below the others.
pub fn from_toml(input: &str) -> Vec<OverlaySpec> {
    let mut tables: Vec<Vec<(&str, &str)>> = Vec::new();
    let mut in_overlay = false;
    for line in input.trim_start_matches('\u{FEFF}').lines() {
        let line = strip_comment(line).trim();
        if line.starts_with('[') {
            in_overlay = is_overlay_header(line);
            if in_overlay {
                tables.push(Vec::new());
            }
        } else if in_overlay
            && let Some(table) = tables.last_mut()
            && let Some((key, value)) = line.split_once('=')
        {
            table.push((key.trim().trim_matches(['"', '\'']), value.trim()));
        }
    }

    let defaults = default_layout();
    let mut read: Vec<OverlaySpec> = Vec::new();
    for spec in tables
        .iter()
        .filter_map(|table| spec_from_table(table, &defaults))
    {
        match read.iter_mut().find(|earlier| earlier.id == spec.id) {
            Some(earlier) => *earlier = spec,
            None => read.push(spec),
        }
    }
    let mut overlays = defaults;
    overlays.retain(|default| read.iter().all(|spec| spec.id != default.id));
    overlays.append(&mut read);
    overlays
}

fn is_overlay_header(line: &str) -> bool {
    line.strip_prefix("[[")
        .and_then(|line| line.strip_suffix("]]"))
        .is_some_and(|name| name.trim() == "overlays")
}

fn spec_from_table(table: &[(&str, &str)], defaults: &[OverlaySpec]) -> Option<OverlaySpec> {
    let value = |name: &str| table.iter().rfind(|(key, _)| *key == name).map(|kv| kv.1);
    let float = |name: &str| value(name).and_then(parse_float);
    let flag = |name: &str| value(name).and_then(|text| text.parse::<bool>().ok());

    let id = value("id")
        .and_then(parse_string)
        .filter(|id| !id.is_empty())?;
    let mut spec = match defaults.iter().find(|default| default.id == id) {
        Some(default) => default.clone(),
        None => {
            let size = [float("width")?, float("height")?];
            OverlaySpec::new(id, Anchor::default(), [0.0, 0.0], size)
        }
    };
    let anchor = value("anchor")
        .and_then(parse_string)
        .and_then(|id| Anchor::from_id(&id));
    spec.anchor = anchor.unwrap_or(spec.anchor);
    spec.enabled = flag("enabled").unwrap_or(spec.enabled);
    spec.locked = flag("locked").unwrap_or(spec.locked);
    for (name, setting) in [
        ("offset_x", &mut spec.offset_x),
        ("offset_y", &mut spec.offset_y),
        ("width", &mut spec.width),
        ("height", &mut spec.height),
        ("scale", &mut spec.scale),
        ("opacity", &mut spec.opacity),
    ] {
        *setting = float(name).unwrap_or(*setting);
    }
    spec.sanitize();
    Some(spec)
}

/// Like `f32::clamp`, but gives `min` instead of panicking when there is no room.
fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.min(max).max(min)
}

fn finite_or(value: f32, default: f32) -> f32 {
    if value.is_finite() { value } else { default }
}

fn clean_length(length: f32) -> f32 {
    finite_or(length, MIN_SIZE).max(MIN_SIZE)
}

fn clean_scale(scale: f32) -> f32 {
    clamp(finite_or(scale, 1.0), MIN_SCALE, MAX_SCALE)
}

fn clean_viewport(viewport: [f32; 2]) -> [f32; 2] {
    viewport.map(|length| finite_or(length, 0.0).max(0.0))
}

/// The line up to a `#` that isn't in a string.
fn strip_comment(line: &str) -> &str {
    let mut quote = None;
    let mut escaped = false;
    for (start, c) in line.char_indices() {
        match quote {
            _ if escaped => escaped = false,
            Some('"') if c == '\\' => escaped = true,
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '#' => return &line[..start],
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None => {}
        }
    }
    line
}

fn parse_float(value: &str) -> Option<f32> {
    let float: f32 = value.replace('_', "").parse().ok()?;
    float.is_finite().then_some(float)
}

/// A `'literal'` string, or a `"basic"` one with the escapes [`quote`] writes.
fn parse_string(value: &str) -> Option<String> {
    if let Some(literal) = value.strip_prefix('\'') {
        let literal = literal.strip_suffix('\'')?;
        return (!literal.contains('\'')).then(|| literal.to_owned());
    }
    let mut chars = value.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return chars.as_str().is_empty().then_some(out),
            '\\' => match chars.next()? {
                c @ ('"' | '\\') => out.push(c),
                'u' => {
                    let mut code = 0;
                    for _ in 0..4 {
                        code = code << 4 | chars.next()?.to_digit(16)?;
                    }
                    out.push(char::from_u32(code)?);
                }
                _ => return None,
            },
            c => out.push(c),
        }
    }
}

fn quote(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => {
                // Every control character is below U+00A0. Writing to a `String` can't fail.
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::config::Config;

    const VIEW: [f32; 2] = [480.0, 270.0];

    fn spec(anchor: Anchor, offset: [f32; 2], size: [f32; 2]) -> OverlaySpec {
        OverlaySpec::new("test", anchor, offset, size)
    }

    /// An editor with one 100×50 overlay at (100, 100).
    fn editor() -> OverlayEditor {
        let spec = spec(Anchor::TopLeft, [100.0, 100.0], [100.0, 50.0]);
        OverlayEditor::new(vec![spec], VIEW)
    }

    fn rect(editor: &OverlayEditor) -> [f32; 4] {
        editor.overlays()[0].resolve_rect(editor.viewport)
    }

    #[track_caller]
    fn assert_rect(actual: [f32; 4], expected: [f32; 4]) {
        let close = actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() < 1e-3);
        assert!(close, "{actual:?} is not {expected:?}");
    }

    /// Selects the overlay and drags it from one point to another.
    fn drag(editor: &mut OverlayEditor, from: [f32; 2], to: [f32; 2]) {
        assert!(editor.select("test"));
        assert!(editor.pointer_down(from));
        assert!(editor.pointer_move(to));
        assert!(editor.pointer_up());
    }

    #[test]
    fn anchors_align_to_their_side_of_the_screen() {
        let expected = [
            [0.0, 0.0],
            [190.0, 0.0],
            [380.0, 0.0],
            [0.0, 110.0],
            [190.0, 110.0],
            [380.0, 110.0],
            [0.0, 220.0],
            [190.0, 220.0],
            [380.0, 220.0],
        ];
        for (anchor, [x, y]) in Anchor::ALL.into_iter().zip(expected) {
            let rect = spec(anchor, [0.0, 0.0], [100.0, 50.0]).resolve_rect(VIEW);
            assert_eq!(rect, [x, y, 100.0, 50.0], "{anchor:?}");
        }
    }

    #[test]
    fn anchor_ids_round_trip() {
        for anchor in Anchor::ALL {
            assert_eq!(Anchor::from_id(anchor.id()), Some(anchor));
        }
        assert_eq!(Anchor::from_id("middle"), None);
    }

    #[test]
    fn anchor_containing_a_point() {
        let view = [300.0, 300.0];
        for (index, anchor) in Anchor::ALL.into_iter().enumerate() {
            let point = [index % 3, index / 3].map(|cell| cell as f32 * 100.0 + 50.0);
            assert_eq!(Anchor::containing(view, point), anchor);
        }
        assert_eq!(Anchor::containing(view, [100.0, 99.0]), Anchor::TopCenter);
        assert_eq!(Anchor::containing(view, [-5.0, 900.0]), Anchor::BottomLeft);
    }

    #[test]
    fn offsets_and_scale_apply() {
        let mut spec = spec(Anchor::BottomRight, [-5.0, -10.0], [100.0, 50.0]);
        assert_eq!(spec.resolve_rect(VIEW), [375.0, 210.0, 100.0, 50.0]);
        spec.scale = 2.0;
        assert_eq!(spec.resolve_rect(VIEW), [275.0, 160.0, 200.0, 100.0]);
    }

    #[test]
    fn rect_is_clamped_to_the_viewport() {
        let size = [100.0, 50.0];
        let rect = |offset| spec(Anchor::Center, offset, size).resolve_rect(VIEW);
        assert_eq!(rect([-999.0, -999.0]), [0.0, 0.0, 100.0, 50.0]);
        assert_eq!(rect([999.0, 999.0]), [380.0, 220.0, 100.0, 50.0]);

        let large = spec(Anchor::BottomRight, [-20.0, -20.0], [900.0, 50.0]);
        assert_eq!(large.resolve_rect(VIEW), [0.0, 200.0, 480.0, 50.0]);
    }

    #[test]
    fn bad_numbers_never_escape() {
        let mut bad = spec(Anchor::Center, [f32::NAN, f32::INFINITY], [f32::NAN, -4.0]);
        bad.scale = f32::NAN;
        bad.opacity = f32::NAN;
        assert_eq!(bad.resolve_rect(VIEW), [238.5, 133.5, 3.0, 3.0]);
        assert_eq!(bad.resolve_rect([0.0, 0.0]), [0.0; 4]);
        assert_eq!(bad.resolve_rect([f32::NAN, -10.0]), [0.0; 4]);

        bad.sanitize();
        assert_eq!((bad.offset_x, bad.offset_y), (0.0, 0.0));
        assert_eq!((bad.width, bad.height), (MIN_SIZE, MIN_SIZE));
        assert_eq!((bad.scale, bad.opacity), (1.0, 1.0));
        bad.scale = 100.0;
        bad.opacity = -1.0;
        bad.sanitize();
        assert_eq!((bad.scale, bad.opacity), (MAX_SCALE, 0.0));
    }

    #[test]
    fn default_layout_has_every_overlay_once_without_overlap() {
        let layout = default_layout();
        let mut ids: Vec<&str> = layout.iter().map(|spec| spec.id.as_str()).collect();
        ids.sort_unstable();
        let expected = [BUFFS, DPS, EMERALDS, LOOTRUN, MINIMAP, QUEST, RAID, STATUS];
        assert_eq!(ids, expected);

        for view in [VIEW, [640.0, 360.0], [960.0, 540.0]] {
            for (index, a) in layout.iter().enumerate() {
                let [ax, ay, aw, ah] = a.resolve_rect(view);
                assert_eq!([aw, ah], [a.width, a.height]);
                for b in &layout[index + 1..] {
                    let [bx, by, bw, bh] = b.resolve_rect(view);
                    let apart = ax + aw <= bx || bx + bw <= ax || ay + ah <= by || by + bh <= ay;
                    assert!(apart, "{} covers {} on {view:?}", a.id, b.id);
                }
            }
        }
    }

    #[test]
    fn default_layout_is_clear_of_the_native_hud() {
        let layout = default_layout();
        for view in [VIEW, [640.0, 360.0], [960.0, 540.0]] {
            let [width, height] = view;
            let native = [
                [width - 170.0, 0.0, 170.0, NATIVE_BANNER_HEIGHT],
                [
                    width / 2.0 - 100.0,
                    height - NATIVE_BARS_HEIGHT,
                    200.0,
                    NATIVE_BARS_HEIGHT,
                ],
            ];
            for spec in &layout {
                let [x, y, w, h] = spec.resolve_rect(view);
                for [nx, ny, nw, nh] in native {
                    let apart = x + w <= nx || nx + nw <= x || y + h <= ny || ny + nh <= y;
                    assert!(apart, "{} covers the native HUD on {view:?}", spec.id);
                }
            }
        }
        let rect = |id: &str| {
            let spec = layout.iter().find(|spec| spec.id == id).unwrap();
            spec.resolve_rect(VIEW)
        };
        assert_eq!(rect(QUEST), [305.0, 42.0, 170.0, 76.0]);
        assert_eq!(rect(STATUS), [181.0, 152.0, 118.0, 42.0]);
        // Only the bars Wynncraft draws itself are off.
        let hidden: Vec<&str> = layout
            .iter()
            .filter(|spec| !spec.enabled)
            .map(|spec| spec.id.as_str())
            .collect();
        assert_eq!(hidden, [STATUS]);
    }

    #[test]
    fn selects_by_id_and_by_pointer() {
        let mut editor = OverlayEditor::new(default_layout(), VIEW);
        assert!(editor.selected().is_none());
        assert!(editor.select(RAID));
        assert!(!editor.select("nope"));
        assert_eq!(editor.selected().map(|s| s.id.as_str()), Some(RAID));

        assert!(editor.pointer_down([50.0, 60.0]));
        assert_eq!(editor.selected().map(|s| s.id.as_str()), Some(MINIMAP));
        assert!(!editor.pointer_down([240.0, 20.0]));
        assert!(editor.selected().is_none());
        assert!(!editor.is_dragging());

        editor.select(QUEST);
        editor.deselect();
        assert!(editor.selected().is_none());
    }

    #[test]
    fn the_topmost_enabled_overlay_is_hit() {
        let at = |id: &str| OverlaySpec::new(id, Anchor::TopLeft, [0.0, 0.0], [50.0, 50.0]);
        let mut editor = OverlayEditor::new(vec![at("low"), at("high")], VIEW);
        let hit = |editor: &OverlayEditor| {
            let hit = editor.hit_test([25.0, 25.0]);
            hit.map(|(spec, part)| (spec.id.clone(), part))
        };
        assert_eq!(hit(&editor), Some(("high".to_owned(), Part::Body)));
        editor.select("high");
        editor.update_selected(|spec| spec.enabled = false);
        assert_eq!(hit(&editor), Some(("low".to_owned(), Part::Body)));
        // A hidden overlay has no handles, even selected.
        assert_eq!(
            editor.hit_test([50.0, 50.0]).map(|(_, part)| part),
            None,
            "the far edges are outside"
        );
    }

    #[test]
    fn only_the_selected_overlay_has_handles() {
        let mut editor = editor();
        let part = |editor: &OverlayEditor, at| editor.hit_test(at).map(|(_, part)| part);
        assert_eq!(part(&editor, [101.0, 101.0]), Some(Part::Body));
        editor.select("test");
        for corner in Corner::ALL {
            let at = corner.of([100.0, 100.0, 100.0, 50.0]);
            assert_eq!(part(&editor, at), Some(Part::Corner(corner)));
        }
        assert_eq!(
            part(&editor, [97.0, 97.0]),
            Some(Part::Corner(Corner::TopLeft))
        );
        assert_eq!(part(&editor, [95.0, 97.0]), None);
        assert_eq!(part(&editor, [105.0, 105.0]), Some(Part::Body));
    }

    #[test]
    fn a_tiny_overlay_can_still_be_moved() {
        let tiny = spec(Anchor::TopLeft, [100.0, 100.0], [6.0, 6.0]);
        let mut editor = OverlayEditor::new(vec![tiny], VIEW);
        drag(&mut editor, [103.0, 103.0], [113.0, 103.0]);
        assert_rect(rect(&editor), [110.0, 100.0, 6.0, 6.0]);
    }

    #[test]
    fn dragging_moves_and_reanchors() {
        let mut editor = editor();
        drag(&mut editor, [150.0, 120.0], [400.0, 230.0]);
        assert_rect(rect(&editor), [350.0, 210.0, 100.0, 50.0]);
        let moved = &editor.overlays()[0];
        assert_eq!(moved.anchor, Anchor::BottomRight);
        assert_eq!((moved.offset_x, moved.offset_y), (-30.0, -10.0));
        // It stays by its corner on another screen.
        assert_rect(
            moved.resolve_rect([960.0, 540.0]),
            [830.0, 480.0, 100.0, 50.0],
        );
    }

    #[test]
    fn dragging_stops_at_the_edges() {
        let mut editor = editor();
        drag(&mut editor, [150.0, 120.0], [-500.0, 900.0]);
        assert_rect(rect(&editor), [0.0, 220.0, 100.0, 50.0]);
    }

    #[test]
    fn a_click_or_a_drag_back_changes_nothing() {
        let mut editor = editor();
        editor.set_grid(Some(7.0));
        let before = editor.overlays().to_vec();
        editor.pointer_down([150.0, 120.0]);
        editor.pointer_up();
        assert_eq!(editor.overlays(), before);

        editor.pointer_down([150.0, 120.0]);
        editor.pointer_move([300.0, 200.0]);
        assert_ne!(editor.overlays(), before);
        editor.pointer_move([f32::NAN, 0.0]);
        editor.pointer_move([150.0, 120.0]);
        assert_eq!(editor.overlays(), before);
    }

    #[test]
    fn cancelling_a_drag_restores_the_overlay() {
        let mut editor = editor();
        let before = editor.overlays().to_vec();
        assert!(!editor.cancel_drag());
        editor.pointer_down([150.0, 120.0]);
        editor.pointer_move([300.0, 200.0]);
        assert!(editor.cancel_drag());
        assert_eq!(editor.overlays(), before);
        assert!(!editor.pointer_move([0.0, 0.0]));
        assert!(!editor.pointer_up());
    }

    #[test]
    fn grid_snaps_only_the_axes_that_move() {
        let mut editor = editor();
        editor.set_grid(Some(8.0));
        drag(&mut editor, [150.0, 120.0], [161.0, 120.0]);
        assert_rect(rect(&editor), [112.0, 100.0, 100.0, 50.0]);

        // Suspended during a drag, then back.
        editor.pointer_down([150.0, 120.0]);
        editor.set_grid(None);
        editor.pointer_move([153.0, 121.0]);
        assert_rect(rect(&editor), [115.0, 101.0, 100.0, 50.0]);
        editor.set_grid(Some(8.0));
        editor.pointer_move([153.0, 121.0]);
        assert_rect(rect(&editor), [112.0, 104.0, 100.0, 50.0]);

        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            editor.set_grid(Some(bad));
            assert_eq!(editor.grid(), None);
        }
    }

    #[test]
    fn each_corner_resizes_from_the_opposite_one() {
        let start = [100.0, 100.0, 100.0, 50.0];
        let expected = [
            (Corner::TopLeft, [110.0, 105.0, 90.0, 45.0]),
            (Corner::TopRight, [100.0, 105.0, 110.0, 45.0]),
            (Corner::BottomLeft, [110.0, 100.0, 90.0, 55.0]),
            (Corner::BottomRight, [100.0, 100.0, 110.0, 55.0]),
        ];
        for (corner, expected) in expected {
            let mut editor = editor();
            let [x, y] = corner.of(start);
            drag(&mut editor, [x, y], [x + 10.0, y + 5.0]);
            assert_rect(rect(&editor), expected);
        }
    }

    #[test]
    fn resizing_respects_minimum_viewport_grid_and_scale() {
        let mut small = editor();
        drag(&mut small, [100.0, 100.0], [400.0, 400.0]);
        assert_rect(rect(&small), [197.0, 147.0, 3.0, 3.0]);

        let mut large = editor();
        drag(&mut large, [200.0, 150.0], [900.0, 900.0]);
        assert_rect(rect(&large), [100.0, 100.0, 380.0, 170.0]);

        let mut snapped = editor();
        snapped.set_grid(Some(16.0));
        drag(&mut snapped, [200.0, 150.0], [210.0, 150.0]);
        assert_rect(rect(&snapped), [100.0, 100.0, 108.0, 50.0]);

        let mut scaled = editor();
        scaled.select("test");
        scaled.update_selected(|spec| spec.scale = 2.0);
        drag(&mut scaled, [300.0, 200.0], [320.0, 210.0]);
        assert_rect(rect(&scaled), [100.0, 100.0, 220.0, 110.0]);
        let spec = &scaled.overlays()[0];
        assert_eq!((spec.width, spec.height, spec.scale), (110.0, 55.0, 2.0));
    }

    #[test]
    fn resizing_one_axis_keeps_a_length_the_screen_cuts() {
        let wide = spec(Anchor::TopLeft, [0.0, 100.0], [900.0, 50.0]);
        let mut editor = OverlayEditor::new(vec![wide], VIEW);
        drag(&mut editor, [480.0, 150.0], [480.0, 160.0]);
        let spec = &editor.overlays()[0];
        assert_eq!((spec.width, spec.height), (900.0, 60.0));
    }

    #[test]
    fn locked_overlays_are_selected_but_stay_put() {
        let mut editor = editor();
        editor.select("test");
        editor.update_selected(|spec| spec.locked = true);
        let before = editor.overlays().to_vec();
        assert!(editor.pointer_down([100.0, 100.0]));
        assert!(!editor.is_dragging());
        assert!(!editor.pointer_move([300.0, 200.0]));
        assert!(!editor.nudge(Direction::Left, NUDGE_STEP));
        assert!(!editor.set_anchor(Anchor::Center));
        assert_eq!(editor.overlays(), before);
        assert!(editor.selected().is_some());

        editor.update_selected(|spec| spec.locked = false);
        assert!(editor.nudge(Direction::Left, NUDGE_STEP));
    }

    #[test]
    fn nudges_the_selection() {
        let mut editor = editor();
        assert!(!editor.nudge(Direction::Up, NUDGE_STEP));
        editor.select("test");
        editor.set_grid(Some(50.0));
        for (direction, step, at) in [
            (Direction::Right, 1.0, [101.0, 100.0]),
            (Direction::Down, 10.0, [101.0, 110.0]),
            (Direction::Left, 2.0, [99.0, 110.0]),
            (Direction::Up, 999.0, [99.0, 0.0]),
        ] {
            assert!(editor.nudge(direction, step));
            assert_rect(rect(&editor), [at[0], at[1], 100.0, 50.0]);
        }
        assert!(!editor.nudge(Direction::Up, f32::NAN));
    }

    #[test]
    fn nudging_acts_on_what_is_visible() {
        let far = spec(Anchor::TopLeft, [9999.0, 0.0], [100.0, 50.0]);
        let mut editor = OverlayEditor::new(vec![far], VIEW);
        editor.select("test");
        editor.nudge(Direction::Left, 1.0);
        assert_rect(rect(&editor), [379.0, 0.0, 100.0, 50.0]);
    }

    #[test]
    fn changing_the_anchor_keeps_the_place() {
        let mut editor = editor();
        assert!(!editor.set_anchor(Anchor::Center));
        editor.select("test");
        for anchor in Anchor::ALL {
            assert!(editor.set_anchor(anchor));
            assert_eq!(editor.overlays()[0].anchor, anchor);
            assert_rect(rect(&editor), [100.0, 100.0, 100.0, 50.0]);
        }
    }

    #[test]
    fn updates_are_sanitized_and_keep_the_id() {
        let mut editor = editor();
        assert!(!editor.update_selected(|_| panic!("nothing is selected")));
        editor.select("test");
        assert!(editor.update_selected(|spec| {
            spec.id.clear();
            spec.opacity = 3.0;
            spec.scale = 0.0;
        }));
        let spec = &editor.overlays()[0];
        assert_eq!(spec.id, "test");
        assert_eq!((spec.opacity, spec.scale), (1.0, MIN_SCALE));
    }

    #[test]
    fn a_change_of_viewport_ends_the_drag() {
        let mut editor = editor();
        editor.pointer_down([150.0, 120.0]);
        editor.set_viewport(VIEW);
        assert!(editor.is_dragging());
        editor.set_viewport([960.0, 540.0]);
        assert!(!editor.is_dragging());
        assert_rect(rect(&editor), [100.0, 100.0, 100.0, 50.0]);
    }

    #[test]
    fn resets_one_overlay() {
        let mut editor = OverlayEditor::new(default_layout(), VIEW);
        assert!(!editor.reset_selected());
        editor.select(QUEST);
        editor.nudge(Direction::Down, 30.0);
        editor.select(DPS);
        editor.nudge(Direction::Up, 30.0);
        editor.update_selected(|spec| spec.locked = true);
        assert!(editor.reset_selected());
        let changed: Vec<&str> = editor
            .overlays()
            .iter()
            .zip(default_layout())
            .filter(|(spec, default)| *spec != default)
            .map(|(spec, _)| spec.id.as_str())
            .collect();
        assert_eq!(changed, [QUEST]);

        let mut custom = self::editor();
        custom.select("test");
        assert!(!custom.reset_selected());
    }

    #[test]
    fn resets_everything_but_custom_overlays() {
        let custom = spec(Anchor::Center, [1.0, 2.0], [30.0, 40.0]);
        let mut overlays = default_layout();
        overlays.insert(0, custom.clone());
        overlays.pop();
        let mut editor = OverlayEditor::new(overlays, VIEW);
        editor.select(MINIMAP);
        editor.nudge(Direction::Down, 30.0);
        editor.reset_all();
        let mut expected = default_layout();
        expected.push(custom);
        assert_eq!(editor.overlays(), expected);
        assert_eq!(editor.selected().map(|s| s.id.as_str()), Some(MINIMAP));
        assert_eq!(editor.into_overlays(), expected);
    }

    #[test]
    fn writes_the_documented_format() {
        let spec = OverlaySpec::new(QUEST, Anchor::TopRight, [-5.0, 5.5], [180.0, 50.0]);
        assert_eq!(
            to_toml(&[spec]),
            r#"[[overlays]]
id = "quest"
enabled = true
anchor = "top_right"
offset_x = -5.0
offset_y = 5.5
width = 180.0
height = 50.0
scale = 1.0
opacity = 1.0
locked = false
"#
        );
        assert_eq!(to_toml(&[]), "");
    }

    #[test]
    fn layouts_round_trip_in_order() {
        let mut layout = default_layout();
        layout.reverse();
        for (spec, anchor) in layout.iter_mut().zip(Anchor::ALL) {
            spec.anchor = anchor;
            spec.offset_x = 0.1;
            spec.offset_y = -1e-7;
            spec.width = 1e20;
            spec.scale = 1.3;
            spec.opacity = 0.35;
            spec.enabled = false;
            spec.locked = true;
        }
        let id = "a \"b\" \\ # é\n\t[x] = 'y'";
        layout.push(OverlaySpec::new(id, Anchor::Center, [0.0; 2], [9.0; 2]));
        assert_eq!(from_toml(&to_toml(&layout)), layout);
    }

    #[test]
    fn missing_overlays_get_their_defaults() {
        assert_eq!(from_toml(""), default_layout());
        assert_eq!(from_toml("[hud]\nid = \"quest\"\n"), default_layout());

        let read = from_toml("[[overlays]]\nid = 'quest'\nenabled = false\n");
        let mut expected = default_layout();
        let index = expected.iter().position(|s| s.id == QUEST).unwrap();
        let mut quest = expected.remove(index);
        quest.enabled = false;
        expected.push(quest);
        assert_eq!(read, expected);
    }

    #[test]
    fn malformed_settings_are_skipped() {
        let read = from_toml(
            "\u{FEFF}offset_x = 1\r\n\
             [[ overlays ]] # comment\r\n\
             id = \"dps\" # \"quoted\"\r\n\
             anchor = \"nowhere\"\r\n\
             offset_x = nan\r\n\
             offset_y = -1_0\r\n\
             width = wide\r\n\
             height = -5\r\n\
             scale = 99\r\n\
             enabled = 1\r\n\
             garbage\r\n\
             [other]\r\n\
             opacity = 0.5\r\n\
             [[overlays]]\n\
             width = 10\n\
             height = 10\n\
             [[overlays]]\n\
             id = \"no size\"\n\
             [[overlays]]\n\
             id = \"\"\n\
             width = 10\n\
             height = 10\n",
        );
        assert_eq!(read.len(), default_layout().len());
        let default = default_layout().into_iter().find(|s| s.id == DPS).unwrap();
        let expected = OverlaySpec {
            offset_y: -10.0,
            height: MIN_SIZE,
            scale: MAX_SCALE,
            ..default
        };
        assert_eq!(read.last(), Some(&expected));
    }

    #[test]
    fn the_last_of_duplicate_tables_wins() {
        let table = |x| format!("[[overlays]]\nid = \"raid\"\noffset_x = {x}\n");
        let read = from_toml(&(table(1) + &table(2)));
        let raids: Vec<f32> = read
            .iter()
            .filter(|spec| spec.id == RAID)
            .map(|spec| spec.offset_x)
            .collect();
        assert_eq!(raids, [2.0]);
    }

    #[test]
    fn shares_a_file_with_the_settings() {
        let config = Config {
            hud_x: 12.0,
            locked_slots: vec![3],
            ..Config::default()
        };
        let mut layout = default_layout();
        layout[0].offset_x = 77.0;
        let file = config.to_toml() + "\n" + &to_toml(&layout);
        assert_eq!(Config::from_toml(&file), config);
        assert_eq!(from_toml(&file), layout);
    }
}
