//! The HUD overlay editor on Horizon's mod screen: drag an overlay to move it, a corner of the
//! selected one to resize it. A dragged overlay is anchored to the cell of the 3×3 grid its center
//! ends up in.
//!
//! The screen only edits. Whoever opens it saves with [`save_layout`] when
//! [`HudEditorScreen::take_dirty`] says so. Escape is left to the game, which closes the screen.

use std::io;
use std::path::{Path, PathBuf};

use mod_api::{DrawContext, Flow, ScreenView};

use crate::core::overlay_layout::{
    self, Corner, Direction, HANDLE_REACH, NUDGE_STEP, OverlayEditor, OverlaySpec,
};
use crate::core::state::HudView;
use crate::features::{config_store, hud, ui_theme};

/// The overlays, bottom-most first.
pub type OverlayLayout = Vec<OverlaySpec>;

const FILE_NAME: &str = "overlay_layout.toml";
const LEFT_BUTTON: i32 = 0;
/// GLFW's control, alt and super bits.
const SHORTCUT_MODIFIERS: u32 = 2 | 4 | 8;

const HELP: &str = "[Drag] Move  [Corner] Resize  [H] Hide/Show  [R] Reset  [Esc] Save & Close";

/// Dark wood, but see-through: the overlays are placed over the world.
const BACKDROP: u32 = 0x9012_0C08;
const GRID: u32 = 0x50D9_A441;
const OUTLINE: u32 = ui_theme::BORDER_BRONZE;
const HIDDEN: u32 = 0xFF5C_4E3C;
const HOVERED: u32 = ui_theme::BORDER_GOLD;
const HOVERED_FILL: u32 = ui_theme::HIGHLIGHT;
const SELECTED: u32 = ui_theme::TEXT_GOLD;
const SELECTED_FILL: u32 = 0x38FF_D479;
const BAR_HEIGHT: f32 = 14.0;

/// The saved layout, or the default one if there is none or it can't be read.
pub fn load_layout() -> OverlayLayout {
    load_from(&layout_path())
}

/// Saves the layout and returns the file it is in.
pub fn save_layout(layout: &OverlayLayout) -> io::Result<PathBuf> {
    let path = layout_path();
    save_to(&path, layout)?;
    Ok(path)
}

fn layout_path() -> PathBuf {
    config_store::data_dir().join(FILE_NAME)
}

fn load_from(path: &Path) -> OverlayLayout {
    overlay_layout::from_toml(&std::fs::read_to_string(path).unwrap_or_default())
}

fn save_to(path: &Path, layout: &[OverlaySpec]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, overlay_layout::to_toml(layout))
}

/// The state of the editor screen.
///
/// `viewport` in the input methods is the GUI's size in GUI pixels, as `DrawContext::size`.
#[derive(Debug)]
pub struct HudEditorScreen {
    layout: OverlayLayout,
    /// Holds a copy of `layout`, brought up to date before each input.
    editor: OverlayEditor,
    /// The viewport of the last pointer input.
    viewport: [f32; 2],
    dirty: bool,
    /// The button held since it was pressed on this screen.
    drag_button: Option<i32>,
}

impl HudEditorScreen {
    pub fn new(layout: OverlayLayout) -> Self {
        let editor = OverlayEditor::new(layout, [0.0, 0.0]);
        Self {
            layout: editor.overlays().to_vec(),
            editor,
            viewport: [0.0, 0.0],
            dirty: false,
            drag_button: None,
        }
    }

    pub fn layout(&self) -> &OverlayLayout {
        &self.layout
    }

    /// The layout, to change from outside the screen. It counts as a change to save.
    #[allow(dead_code)] // Only tests call it so far.
    pub fn layout_mut(&mut self) -> &mut OverlayLayout {
        self.dirty = true;
        self.drag_button = None;
        &mut self.layout
    }

    /// Replaces the layout by one that needs no saving, such as a freshly loaded one.
    #[allow(dead_code)] // Only tests call it so far.
    pub fn set_layout(&mut self, layout: OverlayLayout) {
        *self = Self::new(layout);
    }

    /// Whether the layout changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn draw(
        &self,
        draw: &mut dyn DrawContext,
        screen: &ScreenView<'_>,
        hud_view: Option<&HudView>,
    ) {
        self.paint(draw, screen.mouse, hud_view);
    }

    fn paint(&self, draw: &mut dyn DrawContext, mouse: [f32; 2], hud_view: Option<&HudView>) {
        let viewport = draw.size();
        let [width, height] = viewport;
        draw.fill([0.0, 0.0, width, height], BACKDROP);
        for third in [1.0, 2.0] {
            draw.fill([(width * third / 3.0).floor(), 0.0, 1.0, height], GRID);
            draw.fill([0.0, (height * third / 3.0).floor(), width, 1.0], GRID);
        }
        if let Some(view) = hud_view {
            hud::draw_with_layout(draw, view, &self.layout);
        }

        let selected = self.editor.selected().map(|spec| spec.id.as_str());
        let hovered = topmost_at(&self.layout, mouse, viewport, true)
            .or_else(|| topmost_at(&self.layout, mouse, viewport, false))
            .map(|spec| spec.id.as_str());
        for spec in &self.layout {
            let rect = spec.resolve_rect(viewport);
            let is_selected = selected == Some(spec.id.as_str());
            let is_hovered = hovered == Some(spec.id.as_str());
            let color = match (is_selected, is_hovered, spec.enabled) {
                (true, ..) => SELECTED,
                (false, true, _) => HOVERED,
                (false, false, true) => OUTLINE,
                (false, false, false) => HIDDEN,
            };
            if is_selected {
                draw.fill(rect, SELECTED_FILL);
            } else if is_hovered {
                draw.fill(rect, HOVERED_FILL);
            }
            ui_theme::draw_outline(draw, rect, color);
            let state = match (spec.enabled, spec.locked) {
                (false, _) => " (hidden)",
                (true, true) => " (locked)",
                (true, false) => "",
            };
            let label = format!("{}{state}", spec.id);
            let [width, height] = ui_theme::pill_size(draw, &label);
            let tag = [rect[0], rect[1], width.min(rect[2]), height.min(rect[3])];
            ui_theme::draw_toggle_pill(draw, tag, &label, is_selected, is_hovered);
            if is_selected && spec.enabled && !spec.locked {
                for corner in Corner::ALL {
                    draw.fill(handle(rect, corner), SELECTED);
                }
            }
        }

        let bar = [0.0, height - BAR_HEIGHT, width, BAR_HEIGHT];
        ui_theme::draw_header_bar(draw, bar, HELP);
    }

    /// The left button selects what is under the pointer and starts dragging it. A hidden overlay
    /// is selected where nothing shown is in the way, so that it can be shown again.
    pub fn mouse_pressed(&mut self, mouse: [f32; 2], button: i32, viewport: [f32; 2]) -> Flow {
        if button != LEFT_BUTTON {
            return Flow::Continue;
        }
        self.drag_button = Some(button);
        self.edit(viewport, |editor| {
            if !editor.pointer_down(mouse)
                && let Some(id) = topmost_at(editor.overlays(), mouse, viewport, false)
                    .map(|spec| spec.id.clone())
            {
                editor.select(&id);
            }
        });
        Flow::Cancel
    }

    pub fn mouse_dragged(&mut self, mouse: [f32; 2], button: i32, viewport: [f32; 2]) -> Flow {
        if self.drag_button != Some(button) {
            return Flow::Continue;
        }
        self.edit(viewport, |editor| {
            editor.pointer_move(mouse);
        });
        Flow::Cancel
    }

    pub fn mouse_released(&mut self, button: i32) -> Flow {
        if self.drag_button != Some(button) {
            return Flow::Continue;
        }
        self.drag_button = None;
        self.editor.pointer_up();
        Flow::Cancel
    }

    /// R restores the default layout, H hides or shows the selected overlay and the arrows move
    /// it. Everything else, Escape included, is left to the game.
    ///
    /// `key` is vanilla's name for it (`key.keyboard.r`) and `modifiers` are GLFW's bits.
    pub fn key_pressed(&mut self, key: &str, modifiers: u32) -> Flow {
        if modifiers & SHORTCUT_MODIFIERS != 0 {
            return Flow::Continue;
        }
        let direction = match key.strip_prefix("key.keyboard.").unwrap_or(key) {
            "r" => None,
            "h" => {
                self.apply(|editor| {
                    editor.update_selected(|spec| spec.enabled = !spec.enabled);
                });
                return Flow::Cancel;
            }
            "up" => Some(Direction::Up),
            "down" => Some(Direction::Down),
            "left" => Some(Direction::Left),
            "right" => Some(Direction::Right),
            _ => return Flow::Continue,
        };
        self.apply(|editor| match direction {
            Some(direction) => {
                editor.nudge(direction, NUDGE_STEP);
            }
            None => editor.reset_all(),
        });
        Flow::Cancel
    }

    /// Selects the next overlay, or the previous one, as there is no pointer on a gamepad.
    pub fn cycle_selection(&mut self, forward: bool) -> Flow {
        self.apply(|editor| {
            let overlays = editor.overlays();
            let count = overlays.len();
            if count == 0 {
                return;
            }
            let current = editor
                .selected()
                .and_then(|spec| overlays.iter().position(|other| other.id == spec.id));
            let next = match (current, forward) {
                (Some(index), true) => (index + 1) % count,
                (Some(index), false) => (index + count - 1) % count,
                (None, true) => 0,
                (None, false) => count - 1,
            };
            let id = overlays[next].id.clone();
            editor.select(&id);
        });
        Flow::Cancel
    }

    /// Runs `change` on an editor of the current layout in `viewport`.
    fn edit(&mut self, viewport: [f32; 2], change: impl FnOnce(&mut OverlayEditor)) {
        self.viewport = viewport;
        self.apply(|editor| {
            editor.set_viewport(viewport);
            change(editor);
        });
    }

    /// Runs `change` in the last viewport seen, and takes over what it did to the layout.
    fn apply(&mut self, change: impl FnOnce(&mut OverlayEditor)) {
        self.sync();
        change(&mut self.editor);
        if self.editor.overlays() != self.layout.as_slice() {
            self.layout = self.editor.overlays().to_vec();
            self.dirty = true;
        }
    }

    /// Restarts the editor if the layout was changed from outside, keeping the selection.
    fn sync(&mut self) {
        if self.editor.overlays() == self.layout.as_slice() {
            return;
        }
        let selected = self.editor.selected().map(|spec| spec.id.clone());
        self.editor = OverlayEditor::new(std::mem::take(&mut self.layout), self.viewport);
        self.layout = self.editor.overlays().to_vec();
        if let Some(id) = selected {
            self.editor.select(&id);
        }
    }
}

/// The topmost overlay at `at`, among those shown or among the hidden ones.
fn topmost_at(
    overlays: &[OverlaySpec],
    at: [f32; 2],
    viewport: [f32; 2],
    enabled: bool,
) -> Option<&OverlaySpec> {
    overlays.iter().rev().find(|spec| {
        let [x, y, w, h] = spec.resolve_rect(viewport);
        spec.enabled == enabled && (x..x + w).contains(&at[0]) && (y..y + h).contains(&at[1])
    })
}

/// The square marking a corner, inside the overlay.
fn handle(rect: [f32; 4], corner: Corner) -> [f32; 4] {
    let [x, y] = corner.of(rect);
    let inwards = |at: f32, start: f32| if at > start { at - HANDLE_REACH } else { at };
    [
        inwards(x, rect[0]),
        inwards(y, rect[1]),
        HANDLE_REACH,
        HANDLE_REACH,
    ]
}

#[cfg(test)]
mod tests {
    use mod_api::GuiClipRefusal;

    use super::*;
    use crate::core::overlay_layout::{Anchor, DPS, QUEST, STATUS, default_layout};
    use crate::core::state::Bar;

    const VIEW: [f32; 2] = [480.0, 270.0];
    /// Inside the quest overlay of the default layout, at (305, 42) and 170×76.
    const ON_QUEST: [f32; 2] = [390.0, 80.0];

    fn screen() -> HudEditorScreen {
        HudEditorScreen::new(default_layout())
    }

    fn spec<'a>(screen: &'a HudEditorScreen, id: &str) -> &'a OverlaySpec {
        screen.layout().iter().find(|spec| spec.id == id).unwrap()
    }

    fn rect(screen: &HudEditorScreen, id: &str) -> [f32; 4] {
        spec(screen, id).resolve_rect(VIEW)
    }

    fn click(screen: &mut HudEditorScreen, at: [f32; 2]) {
        assert_eq!(screen.mouse_pressed(at, 0, VIEW), Flow::Cancel);
        assert_eq!(screen.mouse_released(0), Flow::Cancel);
    }

    fn drag(screen: &mut HudEditorScreen, from: [f32; 2], to: [f32; 2]) {
        assert_eq!(screen.mouse_pressed(from, 0, VIEW), Flow::Cancel);
        assert_eq!(screen.mouse_dragged(to, 0, VIEW), Flow::Cancel);
        assert_eq!(screen.mouse_released(0), Flow::Cancel);
    }

    fn key(screen: &mut HudEditorScreen, name: &str) -> Flow {
        screen.key_pressed(&format!("key.keyboard.{name}"), 0)
    }

    #[test]
    fn layouts_are_saved_and_loaded_back() {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_overlay_editor_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join(FILE_NAME);
        assert_eq!(load_from(&path), default_layout());

        let mut screen = screen();
        drag(&mut screen, ON_QUEST, [100.0, 150.0]);
        key(&mut screen, "h");
        save_to(&path, screen.layout()).unwrap();
        // The file keeps the drawing order, so nothing differs.
        assert_eq!(&load_from(&path), screen.layout());

        std::fs::write(&path, b"\xFF").unwrap();
        assert_eq!(load_from(&path), default_layout());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dragging_moves_and_reanchors() {
        let mut screen = screen();
        drag(&mut screen, ON_QUEST, [90.0, 220.0]);
        assert_eq!(rect(&screen, QUEST), [5.0, 182.0, 170.0, 76.0]);
        assert_eq!(spec(&screen, QUEST).anchor, Anchor::BottomLeft);
        assert!(screen.take_dirty());
        assert!(!screen.take_dirty());

        // The button is up: moving does nothing more.
        let after = screen.layout().clone();
        assert_eq!(screen.mouse_dragged(ON_QUEST, 0, VIEW), Flow::Continue);
        assert_eq!(screen.mouse_released(0), Flow::Continue);
        assert_eq!(screen.layout(), &after);
    }

    #[test]
    fn a_click_and_other_buttons_change_nothing() {
        let mut screen = screen();
        click(&mut screen, ON_QUEST);
        assert_eq!(screen.mouse_pressed(ON_QUEST, 1, VIEW), Flow::Continue);
        assert_eq!(screen.mouse_dragged([9.0, 9.0], 1, VIEW), Flow::Continue);
        assert_eq!(screen.mouse_released(1), Flow::Continue);
        assert_eq!(screen.layout(), &default_layout());
        assert!(!screen.take_dirty());
    }

    #[test]
    fn a_corner_of_the_selection_resizes() {
        let mut screen = screen();
        click(&mut screen, ON_QUEST);
        drag(&mut screen, [305.0, 118.0], [285.0, 138.0]);
        assert_eq!(rect(&screen, QUEST), [285.0, 42.0, 190.0, 96.0]);
        assert!(screen.take_dirty());
    }

    #[test]
    fn h_hides_and_shows_the_selection() {
        let mut screen = screen();
        assert_eq!(key(&mut screen, "h"), Flow::Cancel);
        assert!(!screen.take_dirty(), "nothing is selected");

        click(&mut screen, ON_QUEST);
        key(&mut screen, "h");
        assert!(!spec(&screen, QUEST).enabled);
        assert!(screen.take_dirty());

        // Still reachable by the pointer after selecting something else.
        click(&mut screen, [240.0, 20.0]);
        click(&mut screen, ON_QUEST);
        key(&mut screen, "h");
        assert!(spec(&screen, QUEST).enabled);
    }

    #[test]
    fn the_selection_cycles_both_ways() {
        let mut screen = screen();
        let ids: Vec<String> = screen.layout().iter().map(|spec| spec.id.clone()).collect();
        let selected = |screen: &HudEditorScreen| screen.editor.selected().unwrap().id.clone();
        for id in ids.iter().chain(&ids[..1]) {
            screen.cycle_selection(true);
            assert_eq!(selected(&screen), *id);
        }
        screen.cycle_selection(false);
        assert_eq!(Some(&selected(&screen)), ids.last());
        assert!(!screen.take_dirty());
    }

    #[test]
    fn arrows_nudge_and_r_resets() {
        let mut screen = screen();
        click(&mut screen, ON_QUEST);
        assert_eq!(key(&mut screen, "left"), Flow::Cancel);
        assert_eq!(key(&mut screen, "down"), Flow::Cancel);
        assert_eq!(rect(&screen, QUEST), [304.0, 43.0, 170.0, 76.0]);
        screen.take_dirty();

        assert_eq!(key(&mut screen, "r"), Flow::Cancel);
        assert_eq!(screen.layout(), &default_layout());
        assert!(screen.take_dirty());
    }

    #[test]
    fn escape_and_shortcuts_are_left_to_the_game() {
        let mut screen = screen();
        click(&mut screen, ON_QUEST);
        assert_eq!(key(&mut screen, "escape"), Flow::Continue);
        assert_eq!(key(&mut screen, "e"), Flow::Continue);
        assert_eq!(screen.key_pressed("key.keyboard.h", 2), Flow::Continue);
        assert_eq!(screen.layout(), &default_layout());
    }

    #[test]
    fn changes_from_outside_are_edited_on() {
        let mut screen = screen();
        click(&mut screen, ON_QUEST);
        let quest = screen.layout_mut().iter_mut().find(|s| s.id == QUEST);
        quest.unwrap().offset_x = -20.0;
        assert!(screen.take_dirty());

        key(&mut screen, "left");
        assert_eq!(rect(&screen, QUEST), [289.0, 42.0, 170.0, 76.0]);

        screen.set_layout(default_layout());
        assert!(!screen.take_dirty());
        assert_eq!(screen.layout(), &default_layout());
    }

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
        fn push_clip(&mut self, _: [f32; 4]) -> Result<(), GuiClipRefusal> {
            Ok(())
        }
        fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
            Ok(())
        }
    }

    #[test]
    fn draws_the_grid_boxes_handles_preview_and_help() {
        let mut screen = screen();
        click(&mut screen, ON_QUEST);
        key(&mut screen, "h");
        click(&mut screen, [430.0, 235.0]);
        // Hidden by default.
        let status = screen.layout_mut().iter_mut().find(|s| s.id == STATUS);
        status.unwrap().enabled = true;
        let view = HudView {
            health: Some(Bar {
                label: "50/100".into(),
                fraction: 0.5,
            }),
            ..HudView::default()
        };
        let mut drawn = Recorder::default();
        screen.paint(&mut drawn, [0.0, 0.0], Some(&view));

        assert_eq!(drawn.fills[0], ([0.0, 0.0, 480.0, 270.0], BACKDROP));
        assert_eq!(drawn.fills.iter().filter(|(_, c)| *c == GRID).count(), 4);
        for spec in screen.layout() {
            assert!(drawn.texts.iter().any(|text| text.starts_with(&spec.id)));
        }
        for text in ["50/100", "quest (hidden)", HELP] {
            assert!(drawn.texts.iter().any(|drawn| drawn == text), "{text}");
        }
        let [x, y, w, h] = rect(&screen, DPS);
        let handle = [x + w - 4.0, y + h - 4.0, 4.0, 4.0];
        assert!(drawn.fills.contains(&(handle, SELECTED)));

        let hovered = (rect(&screen, QUEST), HOVERED_FILL);
        assert!(!drawn.fills.contains(&hovered));
        let mut drawn = Recorder::default();
        screen.paint(&mut drawn, ON_QUEST, None);
        assert!(drawn.fills.contains(&hovered));
    }
}
