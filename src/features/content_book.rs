//! The fullscreen Wynntils Content Book: Wynncraft's dungeons, raids and boss altars with where
//! they are, and the discoveries announced to the player.
//!
//! The screen changes nothing outside itself. Whoever opens it gives it the player's position and
//! discoveries, and sets the waypoint or closes it as the [`ContentBookAction`] asks.
//!
//! Levels and positions are those of Wynntils' public map data
//! (`Reference/combat_mapfeatures.json` of Wynntils' Static-Storage). Nothing is downloaded at
//! run time.

use std::cell::Cell;

use mod_api::{DrawContext, Flow};

use crate::core::quests::{DiscoveryKind, DiscoveryTracker};
use crate::core::search::SearchBox;
use crate::features::ui_theme;

/// What the content book asks its caller to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentBookAction {
    None,
    Close,
    SetWaypoint { name: String, pos: [i32; 3] },
}

/// The category tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    All,
    Dungeons,
    Raids,
    /// Empty: world events are not in the catalog, and discoveries don't announce them.
    WorldEvents,
    BossAltars,
    Discoveries,
}

impl Tab {
    const ALL: [Self; 6] = [
        Self::All,
        Self::Dungeons,
        Self::Raids,
        Self::WorldEvents,
        Self::BossAltars,
        Self::Discoveries,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Dungeons => "Dungeons",
            Self::Raids => "Raids",
            Self::WorldEvents => "World Events",
            Self::BossAltars => "Boss Altars",
            Self::Discoveries => "Discoveries",
        }
    }

    fn accepts(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::Dungeons => entry.category == Category::Dungeon,
            Self::Raids => entry.category == Category::Raid,
            Self::WorldEvents => false,
            Self::BossAltars => entry.category == Category::BossAltar,
            Self::Discoveries => entry.discovered.is_some(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Dungeon,
    Raid,
    BossAltar,
    /// A discovery that is nothing of the catalog. Its position is not known.
    Discovery,
}

impl Category {
    fn label(self) -> &'static str {
        match self {
            Self::Dungeon => "Dungeon",
            Self::Raid => "Raid",
            Self::BossAltar => "Boss Altar",
            Self::Discovery => "Discovery",
        }
    }

    fn color(self) -> u32 {
        match self {
            Self::Dungeon => 0xFFFF_8C42,
            Self::Raid => 0xFFFF_5555,
            Self::BossAltar => 0xFFF2_D349,
            Self::Discovery => 0xFF55_FFFF,
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Dungeon => "A dungeon. The position is that of its entrance.",
            Self::Raid => "A raid for a party. The position is that of its entrance.",
            Self::BossAltar => "A boss altar, where a boss is summoned with an offering.",
            Self::Discovery => "Announced to you. Its position is not known.",
        }
    }
}

/// Name, combat level and position.
type Place = (&'static str, u32, [i32; 3]);

const DUNGEONS: [Place; 11] = [
    ("Decrepit Sewers", 8, [-926, 62, -1888]),
    ("Infested Pit", 17, [-199, 53, -1854]),
    ("Underworld Crypt", 23, [288, 16, -1952]),
    ("Timelost Sanctum", 27, [-261, 28, -1063]),
    ("Sand-Swept Tomb", 36, [1428, 95, -1830]),
    ("Ice Barrows", 45, [134, 84, -639]),
    ("Undergrowth Ruins", 54, [-642, 73, -854]),
    ("Galleon's Graveyard", 63, [-590, 39, -3534]),
    // Only exists corrupted, and those are entered from The Forgery.
    (LOST_SANCTUARY, 78, [-853, 125, -4904]),
    ("Fallen Factory", 90, [-1655, 81, -2603]),
    ("Eldritch Outlook", 100, [1285, 87, -753]),
];
const LOST_SANCTUARY: &str = "Lost Sanctuary";

const RAIDS: [Place; 4] = [
    ("Nest of the Grootslangs", 54, [-1977, 63, -5635]),
    ("Orphion's Nexus of Light", 79, [-732, 100, -6438]),
    ("The Canyon Colossus", 95, [693, 44, -4448]),
    ("The Nameless Anomaly", 103, [1068, 106, -824]),
];

const BOSS_ALTARS: [Place; 14] = [
    ("Bovine Barn", 20, [469, 45, -2908]),
    ("Rotten Passage", 25, [320, 36, -2036]),
    ("Sunrise Canyon", 40, [1418, 104, -1463]),
    ("Prison of Souls", 45, [50, 72, -487]),
    ("Plague Laboratory", 55, [-1834, 50, -5259]),
    ("Tribal Sanctuary", 57, [-712, 62, -658]),
    ("Magmastream Core", 60, [-1026, 99, -3658]),
    ("Arena of the Legends", 68, [-693, 77, -1069]),
    ("Altar of Sanctification", 70, [-912, 29, -624]),
    ("Challenge of the Blades", 70, [-803, 81, -5395]),
    ("Geyser Pit", 90, [-1574, 31, -3205]),
    ("Aerie of the Recluse", 95, [-1747, 69, -3070]),
    ("Bottomless Pit", 101, [1333, 15, -514]),
    ("Deserter's Refuge", 119, [-1728, 139, -947]),
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    name: String,
    category: Category,
    level: Option<u32>,
    pos: Option<[i32; 3]>,
    discovered: Option<DiscoveryKind>,
}

impl Entry {
    fn description(&self) -> &'static str {
        if self.name == LOST_SANCTUARY {
            "A corrupted dungeon. The position is that of The Forgery, where it is entered."
        } else {
            self.category.description()
        }
    }

    fn distance(&self, from: [f64; 3]) -> Option<f64> {
        let [x, y, z] = self.pos?.map(f64::from);
        Some((x - from[0]).hypot(z - from[2]).hypot(y - from[1]))
    }

    fn matches(&self, needle: &str) -> bool {
        [&self.name, self.category.label(), self.description()]
            .iter()
            .any(|text| text.to_lowercase().contains(needle))
    }
}

fn catalog() -> Vec<Entry> {
    [
        (Category::Dungeon, &DUNGEONS[..]),
        (Category::Raid, &RAIDS[..]),
        (Category::BossAltar, &BOSS_ALTARS[..]),
    ]
    .into_iter()
    .flat_map(|(category, places)| {
        places.iter().map(move |&(name, level, pos)| Entry {
            name: name.to_owned(),
            category,
            level: Some(level),
            pos: Some(pos),
            discovered: None,
        })
    })
    .collect()
}

/// The order of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Level,
    /// Nearest first. The same as `Level` while the player's position is not known.
    Distance,
}

impl Sort {
    fn label(self) -> &'static str {
        match self {
            Self::Level => "Sort: Level",
            Self::Distance => "Sort: Distance",
        }
    }
}

const LEFT_BUTTON: i32 = 0;
/// GLFW's modifier bits.
const SHIFT: u32 = 1;
const CONTROL: u32 = 2;
const ALT: u32 = 4;
const SUPER: u32 = 8;

const TITLE: &str = "Wynntils Content Book";
const WAYPOINT_LABEL: &str = "Set Waypoint";
const LEGEND: &str =
    "[Type] Search  [Up/Down] Select  [Enter] Waypoint  [Tab] Category  [Ctrl+S] Sort  [Esc] Close";

const BAR_HEIGHT: f32 = 14.0;
const SEARCH_TOP: f32 = BAR_HEIGHT + 3.0;
const SEARCH_HEIGHT: f32 = 14.0;
const TABS_TOP: f32 = 35.0;
const CHIP_HEIGHT: f32 = 13.0;
const ROW_HEIGHT: f32 = 11.0;
const LINE_HEIGHT: f32 = 10.0;
const BUTTON_HEIGHT: f32 = 18.0;
/// Rows a wheel notch scrolls.
const WHEEL_ROWS: f64 = 3.0;

const SELECTED: u32 = 0x60D9_A441;
const HOVERED: u32 = ui_theme::HIGHLIGHT;
const TEXT: u32 = ui_theme::TEXT_PRIMARY;
const DIMMED: u32 = ui_theme::TEXT_MUTED;
const HIGHLIGHT: u32 = ui_theme::TEXT_GOLD;

/// The state of the Content Book screen, kept while it is closed.
///
/// `viewport` in the input methods is the GUI's size in GUI pixels, as `DrawContext::size`.
#[derive(Debug)]
pub struct ContentBookScreen {
    entries: Vec<Entry>,
    /// Indexes of the entries the tab and the search keep, in the order shown.
    visible: Vec<usize>,
    search: SearchBox,
    tab: Tab,
    sort: Sort,
    player: Option<[f64; 3]>,
    /// Position in `visible`.
    selected: usize,
    /// First row of the list shown.
    scroll: usize,
    /// Of the last frame or pointer input, for what keys scroll.
    viewport: Cell<[f32; 2]>,
}

impl Default for ContentBookScreen {
    fn default() -> Self {
        let mut screen = Self {
            entries: catalog(),
            visible: Vec::new(),
            search: SearchBox::default(),
            tab: Tab::All,
            sort: Sort::Level,
            player: None,
            selected: 0,
            scroll: 0,
            viewport: Cell::new([640.0, 360.0]),
        };
        screen.refilter();
        screen
    }
}

impl ContentBookScreen {
    /// Merges the discoveries into the catalog: one named like a catalog entry marks it, the
    /// others are listed on their own. Replaces what an earlier call merged.
    pub fn set_discoveries(&mut self, tracker: &DiscoveryTracker) {
        let selected = self.selected_entry().map(|entry| entry.name.clone());
        let mut entries = catalog();
        for found in tracker.discoveries() {
            let known = entries
                .iter_mut()
                .find(|entry| entry.name.eq_ignore_ascii_case(&found.name));
            match known {
                Some(entry) => entry.discovered = Some(found.kind),
                None => entries.push(Entry {
                    name: found.name.clone(),
                    category: Category::Discovery,
                    level: None,
                    pos: None,
                    discovered: Some(found.kind),
                }),
            }
        }
        if entries == self.entries {
            return;
        }
        self.entries = entries;
        self.visible = self.filtered();
        let kept = self
            .visible
            .iter()
            .position(|&index| Some(&self.entries[index].name) == selected.as_ref());
        self.selected = kept.unwrap_or(0);
        self.reveal();
    }

    /// Where the player is, for distances.
    pub fn set_player(&mut self, player: Option<[f64; 3]>) {
        self.player = player;
        if self.sort == Sort::Distance {
            self.resort();
        }
    }

    pub fn draw(&self, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let size = draw.size();
        self.viewport.set(size);
        draw.fill([0.0, 0.0, size[0], size[1]], ui_theme::BG_DARK);
        ui_theme::draw_ornate_panel(draw, [0.0, 0.0, size[0], size[1]]);
        let title = format!("{TITLE} - {} entries", self.visible.len());
        let bar = [2.0, 2.0, size[0] - 4.0, BAR_HEIGHT - 2.0];
        ui_theme::draw_header_bar(draw, bar, &title);
        draw_footer(draw, size, LEGEND);

        self.draw_search(draw, size);
        let sort = sort_rect(size);
        ui_theme::draw_button(draw, sort, self.sort.label(), contains(sort, mouse), true);
        for (tab, rect) in tab_rects(size) {
            let hovered = contains(rect, mouse);
            ui_theme::draw_toggle_pill(draw, rect, tab.label(), tab == self.tab, hovered);
        }
        self.draw_list(draw, size, mouse);
        self.draw_details(draw, size, mouse);
    }

    fn draw_search(&self, draw: &mut dyn DrawContext, size: [f32; 2]) {
        let rect = search_rect(size);
        let [x, y, width, height] = rect;
        let frame = [x - 1.0, y - 1.0, width + 2.0, height + 2.0];
        draw.fill(rect, ui_theme::BG_TROUGH);
        ui_theme::draw_outline(draw, frame, ui_theme::BORDER_GOLD);
        let text = self.search.text();
        // The end of a long text is what shows, where it is typed.
        let mut shown = text;
        while !shown.is_empty() && draw.text_width(shown) > width - 8.0 {
            let mut chars = shown.chars();
            chars.next();
            shown = chars.as_str();
        }
        if text.is_empty() {
            draw.text("Search", [x + 3.0, y + 3.0], DIMMED, false);
        } else {
            draw.text(shown, [x + 3.0, y + 3.0], TEXT, false);
        }
        let before: String = text.chars().take(self.search.cursor()).collect();
        let hidden = draw.text_width(text) - draw.text_width(shown);
        let caret = (draw.text_width(&before) - hidden).max(0.0);
        draw.fill([x + 3.0 + caret, y + 2.0, 1.0, height - 4.0], TEXT);
    }

    fn draw_list(&self, draw: &mut dyn DrawContext, size: [f32; 2], mouse: [f32; 2]) {
        let [x, y, width, height] = list_rect(size);
        draw_panel(draw, [x, y, width, height]);
        if self.visible.is_empty() {
            let message = match self.tab {
                Tab::WorldEvents => "No world events known",
                _ if !self.search.text().is_empty() => "No matching entries",
                Tab::Discoveries => "No discoveries yet",
                _ => "No entries",
            };
            draw_clipped(draw, message, [x + 3.0, y + 2.0], width - 6.0, DIMMED);
            return;
        }
        // The window may have shrunk since the last input.
        let start = self.scroll.min(self.max_scroll(size));
        let shown = self.visible.iter().enumerate().skip(start).take(rows(size));
        for (row, (position, &index)) in shown.enumerate() {
            let rect = [x, y + row as f32 * ROW_HEIGHT, width, ROW_HEIGHT];
            draw_row(draw, rect, position == self.selected, contains(rect, mouse));
            let entry = &self.entries[index];
            let right = match (self.sort, self.player.and_then(|at| entry.distance(at))) {
                (Sort::Distance, Some(distance)) => format_distance(distance),
                _ => entry.level.map_or_else(String::new, |l| format!("Lv. {l}")),
            };
            let right_width = draw.text_width(&right);
            let top = rect[1] + 2.0;
            let name_width = width - right_width - 11.0;
            let color = entry.category.color();
            draw_clipped(draw, &entry.name, [x + 4.0, top], name_width, color);
            draw.text(&right, [x + width - right_width - 3.0, top], DIMMED, true);
        }
    }

    fn draw_details(&self, draw: &mut dyn DrawContext, size: [f32; 2], mouse: [f32; 2]) {
        let [x, y, width, height] = detail_rect(size);
        draw_panel(draw, [x, y, width, height]);
        let Some(entry) = self.selected_entry() else {
            return;
        };
        let mut lines = vec![
            (entry.name.clone(), entry.category.color()),
            (entry.category.label().to_owned(), DIMMED),
        ];
        if let Some(level) = entry.level {
            lines.push((format!("Combat Level: {level}"), TEXT));
        }
        if let Some([x, y, z]) = entry.pos {
            lines.push((format!("Coords: {x}, {y}, {z}"), TEXT));
        }
        if let Some(distance) = self.player.and_then(|at| entry.distance(at)) {
            lines.push((format!("Distance: {}", format_distance(distance)), TEXT));
        }
        if let Some(kind) = entry.discovered {
            lines.push((discovery_label(kind).to_owned(), HIGHLIGHT));
        }
        lines.push((String::new(), TEXT));
        let measure = |text: &str| draw.text_width(text);
        for line in ui_theme::wrap_text(entry.description(), width - 8.0, measure) {
            lines.push((line.to_owned(), DIMMED));
        }

        let button = button_rect(size);
        let mut top = y + 3.0;
        for (line, color) in &lines {
            if top + LINE_HEIGHT > button[1] {
                break;
            }
            // An empty line sets the description apart.
            if line.is_empty() {
                ui_theme::draw_divider(draw, [x + 4.0, top + 4.0], (width - 8.0).max(0.0));
            } else {
                draw_clipped(draw, line, [x + 4.0, top], width - 8.0, *color);
            }
            top += LINE_HEIGHT;
        }

        let hovered = contains(button, mouse);
        ui_theme::draw_button(draw, button, WAYPOINT_LABEL, hovered, entry.pos.is_some());
    }

    /// The left button picks a tab, the sort, a row or `Set Waypoint`.
    pub fn mouse_pressed(
        &mut self,
        mouse: [f32; 2],
        button: i32,
        viewport: [f32; 2],
    ) -> (Flow, ContentBookAction) {
        if button != LEFT_BUTTON {
            return (Flow::Continue, ContentBookAction::None);
        }
        self.viewport.set(viewport);
        let mut action = ContentBookAction::None;
        if let Some((tab, _)) = tab_rects(viewport).find(|(_, rect)| contains(*rect, mouse)) {
            self.show(tab);
        } else if contains(sort_rect(viewport), mouse) {
            self.toggle_sort();
        } else if contains(button_rect(viewport), mouse) {
            action = self.waypoint();
        } else if contains(list_rect(viewport), mouse) {
            let row = ((mouse[1] - list_rect(viewport)[1]) / ROW_HEIGHT) as usize;
            let position = self.scroll.min(self.max_scroll(viewport)) + row;
            if row < rows(viewport) && position < self.visible.len() {
                self.selected = position;
            }
        }
        (Flow::Cancel, action)
    }

    /// Scrolls the list. Positive is up.
    pub fn mouse_scrolled(&mut self, _mouse: [f32; 2], delta_y: f64, viewport: [f32; 2]) -> Flow {
        self.viewport.set(viewport);
        let delta = (-delta_y * WHEEL_ROWS).round() as isize;
        let max = self.max_scroll(viewport);
        self.scroll = self.scroll.min(max).saturating_add_signed(delta).min(max);
        Flow::Cancel
    }

    /// Escape clears the search, and without one closes the screen. Other keys don't reach the
    /// game either, as the player may be typing.
    ///
    /// `key` is vanilla's name for it (`key.keyboard.up`) and `modifiers` are GLFW's bits.
    pub fn key_pressed(&mut self, key: &str, modifiers: u32) -> (Flow, ContentBookAction) {
        // AltGr is Control and Alt on some systems, and types characters.
        let control = modifiers & (CONTROL | ALT) == CONTROL;
        let page = rows(self.viewport.get()).max(1) as isize;
        let mut action = ContentBookAction::None;
        match key.strip_prefix("key.keyboard.").unwrap_or(key) {
            "escape" if self.search.text().is_empty() => action = ContentBookAction::Close,
            "escape" => self.edit(SearchBox::clear),
            "enter" | "keypad.enter" if modifiers & (CONTROL | ALT | SUPER) == 0 => {
                action = self.waypoint();
            }
            "tab" => {
                let at = Tab::ALL.iter().position(|&tab| tab == self.tab);
                let step = if modifiers & SHIFT != 0 {
                    Tab::ALL.len() - 1
                } else {
                    1
                };
                self.show(Tab::ALL[(at.unwrap_or(0) + step) % Tab::ALL.len()]);
            }
            "s" if control => self.toggle_sort(),
            "backspace" if control => self.edit(SearchBox::backspace_word),
            "backspace" => self.edit(SearchBox::backspace),
            "delete" => self.edit(SearchBox::delete),
            "u" if control => self.edit(SearchBox::clear),
            "a" if control => self.search.select_all(),
            "left" => self.search.move_left(),
            "right" => self.search.move_right(),
            "home" => self.search.move_home(),
            "end" => self.search.move_end(),
            "up" => self.move_selection(-1),
            "down" => self.move_selection(1),
            "page.up" => self.move_selection(-page),
            "page.down" => self.move_selection(page),
            _ => {}
        }
        (Flow::Cancel, action)
    }

    pub fn char_typed(&mut self, c: char) -> Flow {
        self.edit(|search| {
            // The box only types once focused.
            search.focus();
            search.insert_char(c);
        });
        Flow::Cancel
    }

    /// The waypoint of the selected entry, if it has a position.
    fn waypoint(&self) -> ContentBookAction {
        match self.selected_entry() {
            Some(Entry {
                name,
                pos: Some(pos),
                ..
            }) => ContentBookAction::SetWaypoint {
                name: name.clone(),
                pos: *pos,
            },
            _ => ContentBookAction::None,
        }
    }

    fn show(&mut self, tab: Tab) {
        self.tab = tab;
        self.refilter();
    }

    fn toggle_sort(&mut self) {
        self.sort = match self.sort {
            Sort::Level => Sort::Distance,
            Sort::Distance => Sort::Level,
        };
        self.resort();
    }

    /// Changes the search text, and filters again if it did change.
    fn edit(&mut self, change: impl FnOnce(&mut SearchBox)) {
        let before = self.search.text().to_owned();
        change(&mut self.search);
        if self.search.text() != before {
            self.refilter();
        }
    }

    /// The entries to show, in order.
    fn filtered(&self) -> Vec<usize> {
        let needle = self.search.text().trim().to_lowercase();
        let mut visible: Vec<usize> = (0..self.entries.len())
            .filter(|&index| {
                let entry = &self.entries[index];
                self.tab.accepts(entry) && entry.matches(&needle)
            })
            .collect();
        let by_level = |index: usize| {
            let entry = &self.entries[index];
            (entry.level.unwrap_or(u32::MAX), entry.name.to_lowercase())
        };
        visible.sort_by_cached_key(|&index| by_level(index));
        if self.sort == Sort::Distance
            && let Some(player) = self.player
        {
            // Stable: entries without a position stay in level order, after the others.
            let distance = |index: usize| {
                self.entries[index]
                    .distance(player)
                    .unwrap_or(f64::INFINITY)
            };
            visible.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        }
        visible
    }

    /// Filters again and goes back to the top.
    fn refilter(&mut self) {
        self.visible = self.filtered();
        self.selected = 0;
        self.scroll = 0;
    }

    /// Orders again, keeping the same entry selected.
    fn resort(&mut self) {
        let visible = self.filtered();
        if visible == self.visible {
            return;
        }
        let selected = self.visible.get(self.selected).copied();
        self.selected = visible
            .iter()
            .position(|&index| Some(index) == selected)
            .unwrap_or(0);
        self.visible = visible;
        self.reveal();
    }

    fn selected_entry(&self) -> Option<&Entry> {
        let index = *self.visible.get(self.selected)?;
        self.entries.get(index)
    }

    fn move_selection(&mut self, by: isize) {
        let Some(last) = self.visible.len().checked_sub(1) else {
            return;
        };
        self.selected = self.selected.saturating_add_signed(by).min(last);
        self.reveal();
    }

    /// Scrolls the list so that the selection shows.
    fn reveal(&mut self) {
        let rows = rows(self.viewport.get()).max(1);
        let lowest = (self.selected + 1).saturating_sub(rows);
        self.scroll = self.scroll.clamp(lowest, self.selected);
    }

    fn max_scroll(&self, viewport: [f32; 2]) -> usize {
        self.visible.len().saturating_sub(rows(viewport))
    }
}

fn discovery_label(kind: DiscoveryKind) -> &'static str {
    match kind {
        DiscoveryKind::Territory => "Territory discovered",
        DiscoveryKind::World => "World discovery",
        DiscoveryKind::Secret => "Secret discovery",
    }
}

fn format_distance(blocks: f64) -> String {
    crate::core::waypoints::Waypoint::format_distance(blocks)
}

/// The width of a chip. It follows from the label's length, so that clicks can be placed without
/// measuring text.
fn chip_width(label: &str) -> f32 {
    label.len() as f32 * 6.0 + 8.0
}

/// The tabs, on as many rows as the viewport's width needs.
fn tab_rects([width, _]: [f32; 2]) -> impl Iterator<Item = (Tab, [f32; 4])> {
    Tab::ALL.iter().scan([4.0, TABS_TOP], move |at, &tab| {
        let chip = chip_width(tab.label());
        if at[0] > 4.0 && at[0] + chip > width - 4.0 {
            *at = [4.0, at[1] + CHIP_HEIGHT + 2.0];
        }
        let rect = [at[0], at[1], chip, CHIP_HEIGHT];
        at[0] += chip + 2.0;
        Some((tab, rect))
    })
}

fn search_rect([width, _]: [f32; 2]) -> [f32; 4] {
    let sort = chip_width(Sort::Distance.label());
    let search = (width - sort - 14.0).clamp(0.0, 200.0);
    [4.0, SEARCH_TOP, search, SEARCH_HEIGHT]
}

/// Right of the search box, wide enough for either label.
fn sort_rect(size: [f32; 2]) -> [f32; 4] {
    let [x, y, width, height] = search_rect(size);
    let sort = chip_width(Sort::Distance.label());
    [x + width + 6.0, y, sort, height]
}

fn list_rect(size: [f32; 2]) -> [f32; 4] {
    let tabs_bottom = tab_rects(size).fold(TABS_TOP, |bottom, (_, r)| bottom.max(r[1] + r[3]));
    let top = tabs_bottom + 4.0;
    let width = (size[0] * 0.45).min(240.0).floor();
    let height = (size[1] - top - BAR_HEIGHT - 2.0).max(0.0);
    [4.0, top, width, height]
}

fn detail_rect(size: [f32; 2]) -> [f32; 4] {
    let [x, y, width, height] = list_rect(size);
    let left = x + width + 4.0;
    [left, y, (size[0] - left - 4.0).max(0.0), height]
}

/// `Set Waypoint`, at the bottom of the detail panel.
fn button_rect(size: [f32; 2]) -> [f32; 4] {
    let [x, y, width, height] = detail_rect(size);
    let top = y + height - BUTTON_HEIGHT - 3.0;
    [x + 3.0, top, (width - 6.0).max(0.0), BUTTON_HEIGHT]
}

/// How many rows of the list fit.
fn rows(size: [f32; 2]) -> usize {
    (list_rect(size)[3] / ROW_HEIGHT) as usize
}

/// The keys, along the bottom of the screen, shrunk where they don't fit.
fn draw_footer(draw: &mut dyn DrawContext, [width, height]: [f32; 2], text: &str) {
    let top = height - BAR_HEIGHT;
    let bar = [2.0, top, width - 4.0, BAR_HEIGHT - 2.0];
    draw.fill(bar, ui_theme::BG_HEADER);
    ui_theme::draw_divider(draw, [2.0, top], width - 4.0);
    let scale = ((width - 12.0) / draw.text_width(text).max(1.0)).clamp(0.0, 1.0);
    let at = [
        6.0,
        top + 2.0 + (ui_theme::TEXT_HEIGHT * (1.0 - scale) / 2.0).floor(),
    ];
    draw.text_scaled(text, at, DIMMED, true, scale);
}

/// The card of a panel. Its frame is around `rect`, so that the content has all of it.
fn draw_panel(draw: &mut dyn DrawContext, [x, y, width, height]: [f32; 4]) {
    ui_theme::draw_card(draw, [x - 2.0, y - 2.0, width + 4.0, height + 4.0]);
}

/// What tells a list's selected row, and the one under the pointer, from the others.
fn draw_row(draw: &mut dyn DrawContext, rect: [f32; 4], selected: bool, hovered: bool) {
    if selected {
        draw.fill(rect, SELECTED);
        draw.fill([rect[0], rect[1], 2.0, rect[3]], ui_theme::BORDER_GOLD);
    } else if hovered {
        draw.fill(rect, HOVERED);
    }
}

/// Text cut at its end to fit in `width`.
fn draw_clipped(draw: &mut dyn DrawContext, text: &str, at: [f32; 2], width: f32, color: u32) {
    let mut shown = text;
    while !shown.is_empty() && draw.text_width(shown) > width {
        let mut chars = shown.chars();
        chars.next_back();
        shown = chars.as_str();
    }
    draw.text(shown, at, color, true);
}

fn contains([x, y, width, height]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + width && my >= y && my < y + height
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f32; 2] = [640.0, 360.0];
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

    fn paint(screen: &ContentBookScreen, size: [f32; 2]) -> Recorder {
        let mut drawn = Recorder {
            size,
            ..Recorder::default()
        };
        screen.draw(&mut drawn, [0.0, 0.0]);
        drawn
    }

    fn names(screen: &ContentBookScreen) -> Vec<&str> {
        let name = |&i: &usize| screen.entries[i].name.as_str();
        screen.visible.iter().map(name).collect()
    }

    fn selected(screen: &ContentBookScreen) -> &str {
        &screen.selected_entry().unwrap().name
    }

    fn key(screen: &mut ContentBookScreen, name: &str) -> ContentBookAction {
        let (flow, action) = screen.key_pressed(&format!("key.keyboard.{name}"), 0);
        assert_eq!(flow, Flow::Cancel);
        action
    }

    fn type_text(screen: &mut ContentBookScreen, text: &str) {
        for c in text.chars() {
            assert_eq!(screen.char_typed(c), Flow::Cancel);
        }
    }

    fn click(
        screen: &mut ContentBookScreen,
        [x, y, width, height]: [f32; 4],
        viewport: [f32; 2],
    ) -> ContentBookAction {
        let middle = [x + width / 2.0, y + height / 2.0];
        let (flow, action) = screen.mouse_pressed(middle, LEFT_BUTTON, viewport);
        assert_eq!(flow, Flow::Cancel);
        action
    }

    fn click_tab(screen: &mut ContentBookScreen, wanted: Tab, viewport: [f32; 2]) {
        let (_, rect) = tab_rects(viewport).find(|(t, _)| *t == wanted).unwrap();
        click(screen, rect, viewport);
    }

    fn discoveries(lines: &[&str]) -> DiscoveryTracker {
        let mut tracker = DiscoveryTracker::new();
        for line in lines {
            assert!(tracker.observe_chat(line).is_some(), "{line}");
        }
        tracker
    }

    #[test]
    fn tabs_filter_by_category() {
        for viewport in [VIEW, SMALL] {
            let mut screen = ContentBookScreen::default();
            for (tab, count) in [
                (Tab::Dungeons, DUNGEONS.len()),
                (Tab::Raids, RAIDS.len()),
                (Tab::WorldEvents, 0),
                (Tab::BossAltars, BOSS_ALTARS.len()),
                (Tab::Discoveries, 0),
                (Tab::All, DUNGEONS.len() + RAIDS.len() + BOSS_ALTARS.len()),
            ] {
                click_tab(&mut screen, tab, viewport);
                assert_eq!((screen.tab, screen.visible.len()), (tab, count));
            }
        }
        let mut screen = ContentBookScreen::default();
        key(&mut screen, "tab");
        assert_eq!(screen.tab, Tab::Dungeons);
        screen.key_pressed("key.keyboard.tab", SHIFT);
        screen.key_pressed("key.keyboard.tab", SHIFT);
        assert_eq!(screen.tab, Tab::Discoveries);
    }

    #[test]
    fn typing_searches_within_the_tab() {
        let mut screen = ContentBookScreen::default();
        type_text(&mut screen, "SANCT");
        assert_eq!(
            names(&screen),
            [
                "Timelost Sanctum",
                "Tribal Sanctuary",
                "Altar of Sanctification",
                "Lost Sanctuary",
            ]
        );
        click_tab(&mut screen, Tab::BossAltars, VIEW);
        assert_eq!(
            names(&screen),
            ["Tribal Sanctuary", "Altar of Sanctification"]
        );
        assert_eq!(key(&mut screen, "backspace"), ContentBookAction::None);
        assert_eq!(screen.search.text(), "SANC");
        assert_eq!(key(&mut screen, "escape"), ContentBookAction::None);
        assert_eq!(names(&screen).len(), BOSS_ALTARS.len());
        assert_eq!(key(&mut screen, "escape"), ContentBookAction::Close);

        type_text(&mut screen, "nothing like it");
        assert!(names(&screen).is_empty());
        assert_eq!(key(&mut screen, "down"), ContentBookAction::None);
        assert_eq!(key(&mut screen, "enter"), ContentBookAction::None);
    }

    #[test]
    fn discoveries_are_merged_once() {
        let mut screen = ContentBookScreen::default();
        let total = screen.entries.len();
        let tracker = discoveries(&[
            "Area Discovered: ice barrows",
            "Secret Discovery: Hidden Cave",
            "World Discovery: Hidden Cave",
        ]);
        screen.set_discoveries(&tracker);
        screen.set_discoveries(&tracker);
        assert_eq!(screen.entries.len(), total + 1);
        click_tab(&mut screen, Tab::Discoveries, VIEW);
        assert_eq!(names(&screen), ["Ice Barrows", "Hidden Cave"]);
        click_tab(&mut screen, Tab::Dungeons, VIEW);
        assert_eq!(screen.visible.len(), DUNGEONS.len());

        screen.set_discoveries(&DiscoveryTracker::new());
        assert_eq!(screen.entries, catalog());
    }

    #[test]
    fn merging_keeps_the_selection() {
        let mut screen = ContentBookScreen::default();
        type_text(&mut screen, "ice barrows");
        screen.set_discoveries(&discoveries(&["Area Discovered: Ragni"]));
        assert_eq!(selected(&screen), "Ice Barrows");
    }

    #[test]
    fn sorts_by_level_or_distance() {
        let mut screen = ContentBookScreen::default();
        screen.set_discoveries(&discoveries(&["Area Discovered: Ragni"]));
        assert_eq!(names(&screen)[0], "Decrepit Sewers");
        assert_eq!(names(&screen).last(), Some(&"Ragni"));

        // Without a position, distance order is level order.
        let by_level = screen.visible.clone();
        screen.key_pressed("key.keyboard.s", CONTROL);
        assert_eq!(screen.sort, Sort::Distance);
        assert_eq!(screen.visible, by_level);

        screen.set_player(Some([1285.0, 87.0, -753.0]));
        assert_eq!(names(&screen)[0], "Eldritch Outlook");
        assert_eq!(names(&screen).last(), Some(&"Ragni"));
        // The same entry stays selected.
        assert_eq!(selected(&screen), "Decrepit Sewers");
        let player = [1285.0, 87.0, -753.0];
        let distances: Vec<f64> = screen
            .visible
            .iter()
            .filter_map(|&i| screen.entries[i].distance(player))
            .collect();
        assert!(distances.is_sorted_by(|a, b| a <= b), "{distances:?}");

        click(&mut screen, sort_rect(VIEW), VIEW);
        assert_eq!(screen.visible, by_level);
    }

    #[test]
    fn enter_and_the_button_set_the_waypoint() {
        let wanted = ContentBookAction::SetWaypoint {
            name: "Infested Pit".to_owned(),
            pos: [-199, 53, -1854],
        };
        for viewport in [VIEW, SMALL] {
            let mut screen = ContentBookScreen::default();
            let [x, y, width, _] = list_rect(viewport);
            click(
                &mut screen,
                [x, y + ROW_HEIGHT, width, ROW_HEIGHT],
                viewport,
            );
            assert_eq!(selected(&screen), "Infested Pit");
            assert_eq!(click(&mut screen, button_rect(viewport), viewport), wanted);
            assert_eq!(key(&mut screen, "enter"), wanted);
            assert_eq!(
                screen.mouse_pressed([0.0, 0.0], 1, viewport),
                (Flow::Continue, ContentBookAction::None)
            );
        }
    }

    #[test]
    fn an_entry_without_a_position_sets_no_waypoint() {
        let mut screen = ContentBookScreen::default();
        screen.set_discoveries(&discoveries(&["Area Discovered: Ragni"]));
        type_text(&mut screen, "ragni");
        assert_eq!(key(&mut screen, "enter"), ContentBookAction::None);
        assert_eq!(
            click(&mut screen, button_rect(VIEW), VIEW),
            ContentBookAction::None
        );
        assert!(
            paint(&screen, VIEW)
                .fills
                .contains(&(button_rect(VIEW), ui_theme::PILL_INACTIVE_BG))
        );
    }

    #[test]
    fn keys_and_wheel_stay_within_the_list() {
        let mut screen = ContentBookScreen::default();
        paint(&screen, SMALL);
        let total = screen.visible.len();
        for _ in 0..total + 5 {
            key(&mut screen, "down");
        }
        let last = (total - 1, total - rows(SMALL));
        assert_eq!((screen.selected, screen.scroll), last);
        screen.mouse_scrolled([10.0, 100.0], 1000.0, SMALL);
        assert_eq!(screen.scroll, 0);
        screen.mouse_scrolled([10.0, 100.0], -1.0, SMALL);
        assert_eq!(screen.scroll, 3);
    }

    #[test]
    fn tabs_rows_and_the_button_show_the_pointer() {
        let screen = ContentBookScreen::default();
        let idle = paint(&screen, VIEW).fills;
        let [x, y, width, _] = list_rect(VIEW);
        let row = [x, y + ROW_HEIGHT, width, ROW_HEIGHT];
        let (_, tab) = tab_rects(VIEW).nth(1).unwrap();
        for [x, y, ..] in [row, tab, sort_rect(VIEW), button_rect(VIEW)] {
            let mut drawn = Recorder {
                size: VIEW,
                ..Recorder::default()
            };
            screen.draw(&mut drawn, [x + 4.0, y + 4.0]);
            assert_ne!(drawn.fills, idle);
        }
    }

    #[test]
    fn draws_details_within_the_screen() {
        let mut screen = ContentBookScreen::default();
        screen.set_player(Some([-926.0, 62.0, -1788.0]));
        let drawn = paint(&screen, VIEW);
        for text in [
            "Decrepit Sewers",
            "Combat Level: 8",
            "Coords: -926, 62, -1888",
            "Distance: 100m",
            WAYPOINT_LABEL,
        ] {
            assert!(drawn.texts.iter().any(|t| t == text), "{text}");
        }
        for viewport in [VIEW, SMALL] {
            for (rect, _) in paint(&screen, viewport).fills {
                let [x, y, w, h] = rect;
                assert!(x >= 0.0 && y >= 0.0, "{rect:?}");
                assert!(x + w <= viewport[0] && y + h <= viewport[1], "{rect:?}");
            }
        }
    }
}
