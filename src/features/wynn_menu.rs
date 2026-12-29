//! The fullscreen Wynntils Hub & Settings menu on Horizon's mod screen: quick launch buttons on the
//! left, the on/off settings on the right. Also exporting and importing the settings.
//!
//! The screen only changes the [`Config`] it is given. Whoever opens it opens the other screens,
//! closes this one, and saves the settings, as the [`MenuAction`] asks.

use std::path::{Path, PathBuf};

use mod_api::{DrawContext, Flow};

use crate::core::config::Config;
use crate::features::{config_store, ui_theme};

/// What the menu asks its caller to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    Close,
    OpenWorldMap,
    OpenHudEditor,
    OpenItemGuide,
    /// A setting was changed and needs saving.
    ConfigChanged,
}

const TITLE: &str = "Wynntils Horizon — Menu & Settings";
const EXPORT_DIR: &str = "exports";
const EXTENSION: &str = ".toml";
const MAX_NAME_LENGTH: usize = 64;

const LEFT_BUTTON: i32 = 0;
/// GLFW's control, alt and super bits.
const SHORTCUT_MODIFIERS: u32 = 2 | 4 | 8;

/// The entry under the pointer.
const HOVERED: u32 = ui_theme::BG_CARD_HOVER;

const PANEL_WIDTH: f32 = 440.0;
const MARGIN: f32 = 4.0;
const PADDING: f32 = 6.0;
const TITLE_HEIGHT: f32 = 16.0;
const HEADER_HEIGHT: f32 = 12.0;
const BUTTON_HEIGHT: f32 = 20.0;
const GAP: f32 = 2.0;
const PILL_WIDTH: f32 = 34.0;
const MIN_ROW_HEIGHT: f32 = 14.0;
const MAX_ROW_HEIGHT: f32 = 24.0;
/// Rows at least this tall have room for the description under the name.
const DESCRIBED_ROW_HEIGHT: f32 = 22.0;

/// The quick launch buttons, top to bottom.
const BUTTONS: [(&str, MenuAction); 4] = [
    ("World Map (M)", MenuAction::OpenWorldMap),
    ("Item Guide", MenuAction::OpenItemGuide),
    ("HUD Overlay Editor", MenuAction::OpenHudEditor),
    ("Close (Esc)", MenuAction::Close),
];

/// An on/off setting of [`Config`].
struct Toggle {
    name: &'static str,
    description: &'static str,
    get: fn(&Config) -> bool,
    field: fn(&mut Config) -> &mut bool,
}

/// Every boolean of [`Config`], top to bottom.
const TOGGLES: [Toggle; 8] = [
    Toggle {
        name: "Wynntils HUD",
        description: "Show the mod's overlays",
        get: |c| c.hud_enabled,
        field: |c| &mut c.hud_enabled,
    },
    Toggle {
        name: "Hide Vanilla HUD",
        description: "Hide the game's own bars",
        get: |c| c.hide_vanilla_hud,
        field: |c| &mut c.hide_vanilla_hud,
    },
    Toggle {
        name: "Rarity Highlights",
        description: "Color item slots by rarity",
        get: |c| c.rarity_highlights,
        field: |c| &mut c.rarity_highlights,
    },
    Toggle {
        name: "Tooltip Rolls",
        description: "Rate stat rolls in tooltips",
        get: |c| c.tooltip_rolls,
        field: |c| &mut c.tooltip_rolls,
    },
    Toggle {
        name: "Spell Macros",
        description: "Cast spells with one key",
        get: |c| c.spell_macros_enabled,
        field: |c| &mut c.spell_macros_enabled,
    },
    Toggle {
        name: "3D Waypoints",
        description: "Show waypoints in the world",
        get: |c| c.show_waypoints_3d,
        field: |c| &mut c.show_waypoints_3d,
    },
    Toggle {
        name: "Minimap Waypoints",
        description: "Show waypoints on the minimap",
        get: |c| c.show_waypoints_minimap,
        field: |c| &mut c.show_waypoints_minimap,
    },
    Toggle {
        name: "Points of Interest",
        description: "Show built-in places",
        get: |c| c.show_pois,
        field: |c| &mut c.show_pois,
    },
];

/// The buttons, then the toggles.
const ITEMS: usize = BUTTONS.len() + TOGGLES.len();

/// Where things are in a viewport.
struct Layout {
    panel: [f32; 4],
    button_width: f32,
    row_x: f32,
    row_width: f32,
    row_height: f32,
}

impl Layout {
    fn new([width, height]: [f32; 2]) -> Self {
        let panel_width = (width - 2.0 * MARGIN).clamp(0.0, PANEL_WIDTH);
        let chrome = TITLE_HEIGHT + HEADER_HEIGHT + 2.0 * PADDING;
        let rows = TOGGLES.len() as f32;
        let row_height = ((height - 2.0 * MARGIN - chrome) / rows)
            .floor()
            .clamp(MIN_ROW_HEIGHT, MAX_ROW_HEIGHT);
        let panel_height = chrome + rows * row_height;
        let x = ((width - panel_width) / 2.0).floor();
        let y = ((height - panel_height) / 2.0).floor().max(0.0);
        let button_width = (panel_width * 0.34).floor();
        let row_x = x + button_width + 2.0 * PADDING;
        Self {
            panel: [x, y, panel_width, panel_height],
            button_width,
            row_x,
            row_width: (x + panel_width - PADDING - row_x).max(0.0),
            row_height,
        }
    }

    /// The top of both columns' entries.
    fn top(&self) -> f32 {
        self.panel[1] + TITLE_HEIGHT + PADDING + HEADER_HEIGHT
    }

    /// The rectangle of a button or, after them, of a toggle row.
    fn item(&self, index: usize) -> [f32; 4] {
        match index.checked_sub(BUTTONS.len()) {
            None => [
                self.panel[0] + PADDING,
                self.top() + index as f32 * (BUTTON_HEIGHT + GAP),
                self.button_width,
                BUTTON_HEIGHT,
            ],
            Some(row) => [
                self.row_x,
                self.top() + row as f32 * self.row_height,
                self.row_width,
                self.row_height - GAP,
            ],
        }
    }

    fn item_at(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..ITEMS).find(|&index| contains(self.item(index), mouse))
    }
}

/// The state of the menu screen.
#[derive(Clone, Debug, Default)]
pub struct WynnMenuScreen {
    /// The entry the keyboard is on: a button, or after them a toggle.
    selected: usize,
}

impl WynnMenuScreen {
    /// `mouse` is in GUI pixels, as `ScreenView::mouse`.
    pub fn draw(&self, draw: &mut dyn DrawContext, mouse: [f32; 2], config: &Config) {
        let [width, height] = draw.size();
        let layout = Layout::new([width, height]);
        let [x, y, panel_width, _] = layout.panel;
        draw.fill([0.0, 0.0, width, height], ui_theme::BG_DARK);
        ui_theme::draw_ornate_panel(draw, layout.panel);
        let title = [x + 2.0, y + 2.0, panel_width - 4.0, TITLE_HEIGHT];
        ui_theme::draw_header_bar(draw, title, TITLE);

        let header = y + TITLE_HEIGHT + PADDING;
        for (label, left, width) in [
            ("Quick Launch", x + PADDING, layout.button_width),
            ("Settings", layout.row_x, layout.row_width),
        ] {
            draw.text(label, [left, header], ui_theme::TEXT_GOLD, true);
            ui_theme::draw_divider(draw, [left, header + 9.0], width);
        }

        let hovered = layout.item_at(mouse);
        for index in 0..ITEMS {
            let rect = layout.item(index);
            let hovered = hovered == Some(index);
            if let Some(&(label, _)) = BUTTONS.get(index) {
                ui_theme::draw_button(draw, rect, label, hovered, true);
            } else {
                let toggle = &TOGGLES[index - BUTTONS.len()];
                let described = layout.row_height >= DESCRIBED_ROW_HEIGHT;
                draw_toggle(draw, rect, toggle, (toggle.get)(config), hovered, described);
            }
            // The keyboard's place, which may be elsewhere than the pointer.
            if index == self.selected {
                ui_theme::draw_outline(draw, rect, ui_theme::TEXT_GOLD);
            }
        }
    }

    /// A left click on a button or a toggle row activates it. `viewport` is the GUI's size in GUI
    /// pixels, as `DrawContext::size`.
    pub fn mouse_pressed(
        &mut self,
        mouse: [f32; 2],
        button: i32,
        viewport: [f32; 2],
        config: &mut Config,
    ) -> (Flow, MenuAction) {
        if button != LEFT_BUTTON {
            return (Flow::Continue, MenuAction::None);
        }
        let action = match Layout::new(viewport).item_at(mouse) {
            Some(index) => {
                self.selected = index;
                self.activate(config)
            }
            None => MenuAction::None,
        };
        (Flow::Cancel, action)
    }

    /// Up and Down move the highlight, Enter and Space activate it, and Escape closes the menu.
    /// Everything else is left to the game.
    ///
    /// `key` is vanilla's name for it (`key.keyboard.up`) and `modifiers` are GLFW's bits.
    pub fn key_pressed(
        &mut self,
        key: &str,
        modifiers: u32,
        config: &mut Config,
    ) -> (Flow, MenuAction) {
        if modifiers & SHORTCUT_MODIFIERS != 0 {
            return (Flow::Continue, MenuAction::None);
        }
        let action = match key.strip_prefix("key.keyboard.").unwrap_or(key) {
            "up" => {
                self.selected = (self.selected + ITEMS - 1) % ITEMS;
                MenuAction::None
            }
            "down" => {
                self.selected = (self.selected + 1) % ITEMS;
                MenuAction::None
            }
            "enter" | "keypad.enter" | "space" => self.activate(config),
            "escape" => MenuAction::Close,
            _ => return (Flow::Continue, MenuAction::None),
        };
        (Flow::Cancel, action)
    }

    /// Flips the selected toggle, or returns what the selected button asks for.
    fn activate(&self, config: &mut Config) -> MenuAction {
        match self.selected.checked_sub(BUTTONS.len()) {
            Some(row) => {
                let value = (TOGGLES[row].field)(config);
                *value = !*value;
                MenuAction::ConfigChanged
            }
            None => BUTTONS[self.selected].1,
        }
    }
}

/// Saves the settings as `exports/<name>.toml` in the mod's directory and returns that file. An
/// earlier export of the same name is replaced.
pub fn export_config_file(config: &Config, name: &str) -> Result<PathBuf, String> {
    export_config_file_in(&config_store::data_dir(), config, name)
}

/// [`export_config_file`] with `config_dir` as the mod's directory.
pub fn export_config_file_in(
    config_dir: &Path,
    config: &Config,
    name: &str,
) -> Result<PathBuf, String> {
    let path = export_path(config_dir, name)?;
    std::fs::create_dir_all(config_dir.join(EXPORT_DIR))
        .and_then(|()| std::fs::write(&path, config.to_toml()))
        .map_err(|error| format!("can't write {}: {error}", path.display()))?;
    Ok(path)
}

/// Reads back the settings exported as `name`.
pub fn import_config_file(name: &str) -> Result<Config, String> {
    import_config_file_in(&config_store::data_dir(), name)
}

/// [`import_config_file`] with `config_dir` as the mod's directory.
pub fn import_config_file_in(config_dir: &Path, name: &str) -> Result<Config, String> {
    let path = export_path(config_dir, name)?;
    let toml = std::fs::read_to_string(&path)
        .map_err(|error| format!("can't read {}: {error}", path.display()))?;
    // `from_toml` never fails, so a file of something else would silently reset every setting.
    if !has_settings_table(&toml) {
        return Err(format!("{} holds no settings", path.display()));
    }
    Ok(Config::from_toml(&toml))
}

fn has_settings_table(toml: &str) -> bool {
    toml.trim_start_matches('\u{FEFF}').lines().any(|line| {
        let header = line.split('#').next().unwrap_or_default().trim();
        matches!(
            header,
            "[hud]" | "[features]" | "[inventory]" | "[[waypoints]]"
        )
    })
}

/// The file of the export called `name`, with or without its extension. Names that look like
/// paths are refused; other characters than ASCII letters, digits, `-` and `_` become `_`.
fn export_path(config_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let stem = name.strip_suffix(EXTENSION).unwrap_or(name);
    if stem.is_empty() {
        return Err("the name is empty".to_owned());
    }
    if stem.contains(['/', '\\', ':']) || stem.contains("..") || stem.starts_with('.') {
        return Err(format!("{name:?} is not a file name"));
    }
    let sanitized: String = stem
        .chars()
        .take(MAX_NAME_LENGTH)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    Ok(config_dir
        .join(EXPORT_DIR)
        .join(format!("{sanitized}{EXTENSION}")))
}

/// Draws as much of `text` as fits in `width`.
fn draw_clipped(draw: &mut dyn DrawContext, text: &str, at: [f32; 2], width: f32, color: u32) {
    let mut shown = text;
    while !shown.is_empty() && draw.text_width(shown) > width {
        let mut chars = shown.chars();
        chars.next_back();
        shown = chars.as_str();
    }
    draw.text(shown, at, color, true);
}

/// A setting's card: its name, what it does if `described`, and its state.
fn draw_toggle(
    draw: &mut dyn DrawContext,
    rect: [f32; 4],
    toggle: &Toggle,
    on: bool,
    hovered: bool,
    described: bool,
) {
    ui_theme::draw_card(draw, rect);
    if hovered {
        draw.fill(ui_theme::inset(rect, 2.0), HOVERED);
        ui_theme::draw_outline(draw, ui_theme::inset(rect, 1.0), ui_theme::BORDER_GOLD);
    }
    let [left, top, width, height] = rect;
    let text_width = width - PILL_WIDTH - 12.0;
    let name_y = if described {
        top + 3.0
    } else {
        top + ((height - ui_theme::TEXT_HEIGHT) / 2.0).floor()
    };
    let name_color = if hovered {
        ui_theme::TEXT_GOLD
    } else {
        ui_theme::TEXT_PRIMARY
    };
    let at = [left + 5.0, name_y];
    draw_clipped(draw, toggle.name, at, text_width, name_color);
    if described {
        let at = [left + 5.0, top + 12.0];
        draw_clipped(
            draw,
            toggle.description,
            at,
            text_width,
            ui_theme::TEXT_MUTED,
        );
    }
    let pill_height = (height - 2.0).min(ui_theme::PILL_HEIGHT);
    let pill = [
        left + width - PILL_WIDTH - 4.0,
        top + ((height - pill_height) / 2.0).floor(),
        PILL_WIDTH,
        pill_height,
    ];
    let label = if on { "[ON]" } else { "[OFF]" };
    ui_theme::draw_toggle_pill(draw, pill, label, on, hovered);
}

fn contains([x, y, width, height]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    (x..x + width).contains(&mx) && (y..y + height).contains(&my)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::waypoints::{Waypoint, WaypointKind};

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

    fn paint(screen: &WynnMenuScreen, size: [f32; 2], mouse: [f32; 2], c: &Config) -> Recorder {
        let mut drawn = Recorder {
            size,
            ..Recorder::default()
        };
        screen.draw(&mut drawn, mouse, c);
        drawn
    }

    fn middle(index: usize, viewport: [f32; 2]) -> [f32; 2] {
        let [x, y, w, h] = Layout::new(viewport).item(index);
        [x + w / 2.0, y + h / 2.0]
    }

    fn key(screen: &mut WynnMenuScreen, name: &str, config: &mut Config) -> (Flow, MenuAction) {
        screen.key_pressed(&format!("key.keyboard.{name}"), 0, config)
    }

    #[test]
    fn keyboard_navigates_wraps_and_activates() {
        let mut screen = WynnMenuScreen::default();
        let mut config = Config::default();
        for (keys, action) in [
            (0, MenuAction::OpenWorldMap),
            (1, MenuAction::OpenItemGuide),
            (1, MenuAction::OpenHudEditor),
            (1, MenuAction::Close),
        ] {
            for _ in 0..keys {
                assert_eq!(
                    key(&mut screen, "down", &mut config),
                    (Flow::Cancel, MenuAction::None)
                );
            }
            assert_eq!(
                key(&mut screen, "enter", &mut config),
                (Flow::Cancel, action)
            );
        }
        assert_eq!(config, Config::default());

        key(&mut screen, "down", &mut config);
        for name in ["enter", "space", "keypad.enter"] {
            assert_eq!(
                key(&mut screen, name, &mut config),
                (Flow::Cancel, MenuAction::ConfigChanged)
            );
        }
        assert!(!config.hud_enabled);

        screen.selected = 0;
        key(&mut screen, "up", &mut config);
        assert_eq!(screen.selected, ITEMS - 1);
        key(&mut screen, "down", &mut config);
        assert_eq!(screen.selected, 0);
    }

    #[test]
    fn escape_closes_and_other_keys_are_left_to_the_game() {
        let mut screen = WynnMenuScreen::default();
        let mut config = Config::default();
        assert_eq!(
            key(&mut screen, "escape", &mut config),
            (Flow::Cancel, MenuAction::Close)
        );
        let ignored = (Flow::Continue, MenuAction::None);
        assert_eq!(key(&mut screen, "e", &mut config), ignored);
        assert_eq!(
            screen.key_pressed("key.keyboard.enter", 2, &mut config),
            ignored
        );
        assert_eq!(config, Config::default());
    }

    #[test]
    fn clicks_activate_what_is_under_the_mouse() {
        for viewport in [VIEW, SMALL] {
            let mut screen = WynnMenuScreen::default();
            let mut config = Config::default();
            for (index, (_, action)) in BUTTONS.into_iter().enumerate() {
                let at = middle(index, viewport);
                assert_eq!(
                    screen.mouse_pressed(at, 0, viewport, &mut config),
                    (Flow::Cancel, action)
                );
            }
            assert_eq!(config, Config::default());

            for (row, toggle) in TOGGLES.iter().enumerate() {
                let at = middle(BUTTONS.len() + row, viewport);
                let before = (toggle.get)(&config);
                assert_eq!(
                    screen.mouse_pressed(at, 0, viewport, &mut config),
                    (Flow::Cancel, MenuAction::ConfigChanged)
                );
                assert_ne!((toggle.get)(&config), before, "{}", toggle.name);
                assert_eq!(screen.selected, BUTTONS.len() + row);
            }

            let before = config.clone();
            assert_eq!(
                screen.mouse_pressed([1.0, 1.0], 0, viewport, &mut config),
                (Flow::Cancel, MenuAction::None)
            );
            assert_eq!(
                screen.mouse_pressed(middle(4, viewport), 1, viewport, &mut config),
                (Flow::Continue, MenuAction::None)
            );
            assert_eq!(config, before);
        }
    }

    #[test]
    fn every_boolean_setting_has_a_toggle() {
        let booleans = |config: &Config| -> Vec<String> {
            config
                .to_toml()
                .lines()
                .filter(|line| line.ends_with("= true") || line.ends_with("= false"))
                .map(str::to_owned)
                .collect()
        };
        let default = Config::default();
        assert_eq!(booleans(&default).len(), TOGGLES.len());

        let mut config = default.clone();
        for toggle in &TOGGLES {
            let value = (toggle.field)(&mut config);
            *value = !*value;
        }
        for (before, after) in booleans(&default).iter().zip(booleans(&config)) {
            assert_ne!(before, &after);
        }
    }

    #[test]
    fn draws_titles_buttons_and_pills_on_screen() {
        let screen = WynnMenuScreen::default();
        let config = Config::default();
        let drawn = paint(&screen, VIEW, middle(1, VIEW), &config);
        for text in [TITLE, "Quick Launch", "Settings", "Show built-in places"] {
            assert!(drawn.texts.iter().any(|t| t == text), "{text}");
        }
        for (label, _) in BUTTONS {
            assert!(drawn.texts.iter().any(|t| t == label), "{label}");
        }
        let on = TOGGLES.iter().filter(|t| (t.get)(&config)).count();
        let count = |label: &str| drawn.texts.iter().filter(|t| *t == label).count();
        assert_eq!((count("[ON]"), count("[OFF]")), (on, TOGGLES.len() - on));
        assert!(drawn.fills.contains(&(Layout::new(VIEW).item(1), HOVERED)));
        let toggle = BUTTONS.len() + 2;
        let drawn = paint(&screen, VIEW, middle(toggle, VIEW), &config);
        let inside = ui_theme::inset(Layout::new(VIEW).item(toggle), 2.0);
        assert!(drawn.fills.contains(&(inside, HOVERED)));

        for viewport in [VIEW, SMALL] {
            for (rect, _) in paint(&screen, viewport, [0.0, 0.0], &config).fills {
                let [x, y, w, h] = rect;
                assert!(x >= 0.0 && y >= 0.0, "{rect:?}");
                assert!(x + w <= viewport[0] && y + h <= viewport[1], "{rect:?}");
            }
        }
    }

    /// A directory of this test's own, not created yet.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_wynn_menu_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn exported_settings_are_imported_back() {
        let dir = test_dir("round_trip");
        let mut config = Config {
            hud_enabled: false,
            show_pois: true,
            waypoints: vec![Waypoint::new("Bank", 1, 2, 3, WaypointKind::Custom)],
            ..Config::default()
        };
        config.toggle_locked_slot(7);

        let path = export_config_file_in(&dir, &config, " my set.up ").unwrap();
        assert_eq!(path, dir.join("exports").join("my_set_up.toml"));
        for name in ["my set.up", "my_set_up", "my_set_up.toml"] {
            assert_eq!(import_config_file_in(&dir, name), Ok(config.clone()));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn paths_are_refused() {
        let dir = test_dir("traversal");
        for name in [
            "",
            "  ",
            ".toml",
            ".",
            "..",
            "../escape",
            "a/../../b",
            "/etc/passwd",
            "sub/name",
            "..\\up",
            "C:name",
            ".hidden",
        ] {
            let config = Config::default();
            assert!(
                export_config_file_in(&dir, &config, name).is_err(),
                "{name}"
            );
            assert!(import_config_file_in(&dir, name).is_err(), "{name}");
        }
        assert!(!dir.exists());
    }

    #[test]
    fn missing_or_foreign_files_are_not_imported() {
        let dir = test_dir("invalid");
        assert!(import_config_file_in(&dir, "absent").is_err());

        let exports = dir.join(EXPORT_DIR);
        std::fs::create_dir_all(&exports).unwrap();
        for content in [&b""[..], b"not settings", b"[other]\nx = 1", b"[hud]\n\xFF"] {
            std::fs::write(exports.join("bad.toml"), content).unwrap();
            assert!(import_config_file_in(&dir, "bad").is_err(), "{content:?}");
        }
        std::fs::write(exports.join("partial.toml"), "[hud] # mine\nx = 9").unwrap();
        let config = import_config_file_in(&dir, "partial").unwrap();
        assert_eq!(config.hud_x, 9.0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
