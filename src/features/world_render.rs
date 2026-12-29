//! Waypoints and lootrun paths drawn in the world, and waypoints marked on the minimap.

use mod_api::{
    ClientHost, DrawContext, MinimapMarker, MinimapMarkersEvent, RenderLevelStage,
    RenderLevelStageEvent, WorldBeam, WorldDepth, WorldLine, WorldText,
};

use crate::core::lootrun::LootrunPath;
use crate::core::waypoints::{Waypoint, WaypointKind};
use crate::features::ui_theme;
use crate::features::war_tracker::{self, RangeVisualizer};
use crate::features::ws_sync::PeerMember;

const WAYPOINT_BEAM_HEIGHT: u32 = 256;
/// How far above its block a waypoint's label floats.
const WAYPOINT_LABEL_HEIGHT: f64 = 3.0;

/// How close to the edges of the screen a waypoint's label can be.
const LABEL_MARGIN: f32 = 4.0;

const PATH_WIDTH: f32 = 2.5;

const PEER_COLOR: u32 = 0xFF55_FFFF;

const CHEST_BEAM_HEIGHT: u32 = 12;
const CHEST_COLOR: u32 = 0xBBFF_D700;
/// How far above its block a chest's label floats.
const CHEST_LABEL_HEIGHT: f64 = 1.5;

/// Draws the beams of the enabled `waypoints`, when `show_waypoints`, and the `lootrun` path, when there is one.
///
/// Called for every stage of a view, it only draws at one. The view refuses geometry over its
/// capacity, which other mods share: what is refused is left out of that frame.
pub fn draw_level(
    event: &mut RenderLevelStageEvent<'_>,
    waypoints: &[Waypoint],
    lootrun: Option<&LootrunPath>,
    show_waypoints: bool,
) {
    if event.stage != RenderLevelStage::AfterTranslucentBlocks {
        return;
    }
    if show_waypoints {
        draw_waypoints(event, waypoints);
    }
    if let Some(path) = lootrun {
        draw_lootrun(event, path);
    }
}

/// Draws the range rings around a player whose feet are at `player_pos`, at the same stage as
/// [`draw_level`].
pub fn draw_ranges(
    event: &mut RenderLevelStageEvent<'_>,
    player_pos: [f64; 3],
    ranges: &RangeVisualizer,
) {
    if event.stage == RenderLevelStage::AfterTranslucentBlocks {
        war_tracker::draw_rings(event.draw, player_pos, ranges);
    }
}

fn draw_waypoints(event: &mut RenderLevelStageEvent<'_>, waypoints: &[Waypoint]) {
    for wp in waypoints.iter().filter(|wp| wp.enabled) {
        let [x, y, z] = block_foot(wp.x, wp.y, wp.z);
        let beam = WorldBeam::new(
            [x, y, z],
            WAYPOINT_BEAM_HEIGHT,
            wp.color,
            WorldDepth::Tested,
        );
        let _ = event.draw.beam(&beam);
    }
}

/// Draws the names and distances of the enabled `waypoints`, when `show`, over their beams.
///
/// They are drawn on the GUI and not in the world, where a label can't be kept on the screen.
pub fn draw_waypoint_labels(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    waypoints: &[Waypoint],
    show: bool,
) {
    if !show || !waypoints.iter().any(|wp| wp.enabled) {
        return;
    }
    if let Some(camera) = host.camera() {
        draw_labels(draw, camera.position, waypoints, |at| host.project(at));
    }
}

/// `project` gives a point's place on the screen, from -1 to 1 with y up, or `None` behind the
/// camera. The labels of waypoints ahead but out of view are kept at the screen's edge.
fn draw_labels(
    draw: &mut dyn DrawContext,
    camera: [f64; 3],
    waypoints: &[Waypoint],
    project: impl Fn([f64; 3]) -> Option<[f32; 3]>,
) {
    let viewport = draw.size();
    for wp in waypoints.iter().filter(|wp| wp.enabled) {
        let [x, y, z] = block_foot(wp.x, wp.y, wp.z);
        let Some([right, up, _]) = project([x, y + WAYPOINT_LABEL_HEIGHT, z]) else {
            continue;
        };
        let dist = wp.distance_to(camera[0], camera[1], camera[2]);
        let label = format!("{} ({})", wp.name, Waypoint::format_distance(dist));
        let [width, height] = ui_theme::pill_size(draw, &label);
        let rect = [
            ((right + 1.0) / 2.0 * viewport[0] - width / 2.0).round(),
            ((1.0 - up) / 2.0 * viewport[1] - height / 2.0).round(),
            width,
            height,
        ];
        let [x, y, ..] = ui_theme::clamp_screen_rect(rect, viewport, LABEL_MARGIN);
        // A beam can be translucent, its label has to be read.
        ui_theme::draw_pill(draw, [x, y], &label, wp.color | 0xFF00_0000);
    }
}

fn draw_lootrun(event: &mut RenderLevelStageEvent<'_>, path: &LootrunPath) {
    let lines: Vec<WorldLine> = path
        .points
        .windows(2)
        .map(|pair| {
            let [from, to] = [pair[0], pair[1]].map(|point| [point.x, point.y, point.z]);
            WorldLine::new(from, to, path.color, PATH_WIDTH, WorldDepth::Tested)
        })
        .collect();
    if !lines.is_empty() {
        let _ = event.draw.lines(&lines);
    }

    for chest in &path.chests {
        let [x, y, z] = block_foot(chest.x, chest.y, chest.z);
        let beam = WorldBeam::new(
            [x, y, z],
            CHEST_BEAM_HEIGHT,
            CHEST_COLOR,
            WorldDepth::Tested,
        );
        let _ = event.draw.beam(&beam);

        // Hidden by walls like its beam, so a long path's chests don't fill the screen.
        let label = WorldText::new(
            [x, y + CHEST_LABEL_HEIGHT, z],
            format!("Chest T{}", chest.tier),
            CHEST_COLOR,
            WorldDepth::Tested,
        );
        let _ = event.draw.text(&label);
    }
}

/// Marks the enabled `waypoints` on the minimap, when `show_minimap`. Those off the map are kept
/// at its rim.
pub fn fill_minimap_markers(
    event: &mut MinimapMarkersEvent<'_>,
    waypoints: &[Waypoint],
    show_minimap: bool,
) {
    if !show_minimap {
        return;
    }
    let enabled = waypoints.iter().filter(|wp| wp.enabled);
    event.markers.extend(enabled.map(|wp| {
        let [x, _, z] = block_foot(wp.x, wp.y, wp.z);
        let mut marker = MinimapMarker::new([x, z]);
        marker.rgb = wp.color & 0x00FF_FFFF;
        marker.label = wp.name.clone();
        marker.clamp_to_edge = true;
        marker
    }));
}

/// Marks the companion server's members on the minimap, at its rim if they are off it.
pub fn fill_minimap_peers(event: &mut MinimapMarkersEvent<'_>, peers: &[&PeerMember]) {
    event.markers.extend(peers.iter().map(|peer| {
        let [x, _, z] = peer.pos;
        let mut marker = MinimapMarker::new([x, z]);
        marker.rgb = PEER_COLOR & 0x00FF_FFFF;
        marker.label = peer.name.clone();
        marker.clamp_to_edge = true;
        marker
    }));
}

/// The members as markers for the world map, named with their health.
pub fn peer_waypoints(peers: &[&PeerMember]) -> Vec<Waypoint> {
    peers
        .iter()
        .map(|peer| {
            let [x, y, z] = peer.pos.map(|axis| axis.floor() as i32);
            let name = format!("{} ({}/{} HP)", peer.name, peer.hp, peer.max_hp);
            let mut marker = Waypoint::new(name, x, y, z, WaypointKind::Custom);
            marker.color = PEER_COLOR;
            marker
        })
        .collect()
}

/// The centre of a block's bottom face.
fn block_foot(x: i32, y: i32, z: i32) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

#[cfg(test)]
mod tests {
    use mod_api::{DrawError, WorldDrawContext, WorldRenderView};

    use super::*;
    use crate::core::lootrun::{ChestNode, PathPoint};

    #[derive(Default)]
    struct Recorder {
        beams: Vec<WorldBeam>,
        texts: Vec<WorldText>,
        batches: Vec<Vec<WorldLine>>,
    }

    impl WorldDrawContext for Recorder {
        fn lines(&mut self, lines: &[WorldLine]) -> Result<(), DrawError> {
            self.batches.push(lines.to_vec());
            Ok(())
        }

        fn beam(&mut self, beam: &WorldBeam) -> Result<(), DrawError> {
            self.beams.push(*beam);
            Ok(())
        }

        fn text(&mut self, text: &WorldText) -> Result<(), DrawError> {
            self.texts.push(text.clone());
            Ok(())
        }
    }

    fn drawn(
        stage: RenderLevelStage,
        waypoints: &[Waypoint],
        lootrun: Option<&LootrunPath>,
        show_waypoints: bool,
    ) -> Recorder {
        let mut draw = Recorder::default();
        let view = WorldRenderView::new([10.0, 64.0, -20.0], 0.0, 0);
        let mut event = RenderLevelStageEvent {
            stage,
            view: &view,
            draw: &mut draw,
        };
        draw_level(&mut event, waypoints, lootrun, show_waypoints);
        draw
    }

    /// An enabled waypoint 42 blocks from the camera, and a disabled one.
    fn waypoints() -> [Waypoint; 2] {
        let mut shown = Waypoint::new("Ragni", 52, 64, -20, WaypointKind::Custom);
        shown.color = 0x8012_3456;
        let mut hidden = Waypoint::new("Detlas", 0, 0, 0, WaypointKind::Poi);
        hidden.enabled = false;
        [shown, hidden]
    }

    fn path(points: &[[f64; 3]]) -> LootrunPath {
        LootrunPath {
            name: "test".into(),
            points: points
                .iter()
                .map(|&[x, y, z]| PathPoint { x, y, z })
                .collect(),
            chests: vec![ChestNode {
                x: -3,
                y: 70,
                z: 4,
                tier: 3,
                note: None,
            }],
            color: 0xFF00_FF00,
        }
    }

    #[test]
    fn enabled_waypoints_get_a_beam() {
        let draw = drawn(
            RenderLevelStage::AfterTranslucentBlocks,
            &waypoints(),
            None,
            true,
        );
        assert_eq!(
            draw.beams,
            [WorldBeam::new(
                [52.5, 64.0, -19.5],
                256,
                0x8012_3456,
                WorldDepth::Tested
            )]
        );
        // The label is on the GUI.
        assert!(draw.texts.is_empty());
        assert!(draw.batches.is_empty());
    }

    /// A 480×270 GUI; every character is 6 pixels wide.
    #[derive(Default)]
    struct Gui {
        fills: Vec<([f32; 4], u32)>,
        texts: Vec<(String, u32)>,
    }

    impl DrawContext for Gui {
        fn size(&self) -> [f32; 2] {
            [480.0, 270.0]
        }
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn text_scaled(&mut self, text: &str, _: [f32; 2], argb: u32, _: bool, _: f32) {
            self.texts.push((text.to_owned(), argb));
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    fn labels(projected: Option<[f32; 3]>) -> Gui {
        let mut gui = Gui::default();
        draw_labels(&mut gui, [10.0, 64.0, -20.0], &waypoints(), |at| {
            assert_eq!(at, [52.5, 67.0, -19.5]);
            projected
        });
        gui
    }

    /// The left, top, right and bottom of everything filled.
    fn bounds(gui: &Gui) -> [f32; 4] {
        let start = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        gui.fills.iter().fold(start, |b, ([x, y, w, h], _)| {
            [b[0].min(*x), b[1].min(*y), b[2].max(x + w), b[3].max(y + h)]
        })
    }

    #[test]
    fn labels_are_pills_over_their_waypoint() {
        let gui = labels(Some([0.0, 0.0, 0.5]));
        assert_eq!(gui.texts, [("Ragni (42m)".to_owned(), 0xFF12_3456)]);
        // 11 characters and the padding, in the middle of the screen.
        assert_eq!(bounds(&gui), [202.0, 129.0, 278.0, 142.0]);
        for color in [ui_theme::PILL_LABEL_BG, ui_theme::BORDER_GOLD] {
            assert!(gui.fills.iter().any(|(_, c)| *c == color));
        }
    }

    #[test]
    fn labels_are_kept_on_the_screen() {
        for at in [[-1.0, 1.0], [1.0, -1.0], [40.0, 0.0], [0.0, -40.0]] {
            let [left, top, right, bottom] = bounds(&labels(Some([at[0], at[1], 0.5])));
            assert!(left >= 4.0 && top >= 4.0, "{at:?}");
            assert!(right <= 476.0 && bottom <= 266.0, "{at:?}");
        }
        assert!(labels(None).fills.is_empty(), "it is behind the camera");
    }

    #[test]
    fn a_lootrun_is_drawn_without_the_waypoints() {
        let path = path(&[[0.0; 3], [1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
        let draw = drawn(
            RenderLevelStage::AfterTranslucentBlocks,
            &waypoints(),
            Some(&path),
            false,
        );
        let line = |from, to| WorldLine::new(from, to, 0xFF00_FF00, 2.5, WorldDepth::Tested);
        assert_eq!(
            draw.batches,
            [vec![
                line([0.0; 3], [1.0, 2.0, 3.0]),
                line([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]),
            ]]
        );
        assert_eq!(
            draw.beams,
            [WorldBeam::new(
                [-2.5, 70.0, 4.5],
                12,
                0xBBFF_D700,
                WorldDepth::Tested
            )]
        );
        assert_eq!(draw.texts.len(), 1);
        assert_eq!(draw.texts[0].text, "Chest T3");
    }

    #[test]
    fn a_path_of_one_point_has_no_line() {
        let path = path(&[[0.0; 3]]);
        let draw = drawn(
            RenderLevelStage::AfterTranslucentBlocks,
            &[],
            Some(&path),
            true,
        );
        assert!(draw.batches.is_empty());
        assert_eq!(draw.beams.len(), 1);
    }

    #[test]
    fn other_stages_draw_nothing() {
        let path = path(&[[0.0; 3], [1.0; 3]]);
        for stage in RenderLevelStage::ALL {
            let draw = drawn(stage, &waypoints(), Some(&path), true);
            let expected = stage == RenderLevelStage::AfterTranslucentBlocks;
            assert_eq!(!draw.beams.is_empty(), expected, "{stage:?}");
            assert_eq!(draw.texts.len(), usize::from(expected), "{stage:?}");
            assert_eq!(!draw.batches.is_empty(), expected, "{stage:?}");
        }
    }

    #[test]
    fn peers_are_marked_on_both_maps() {
        let peer = PeerMember {
            name: "Salted".into(),
            world: "WC1".into(),
            pos: [10.5, 64.0, -0.5],
            hp: 50,
            max_hp: 100,
            mana: 0,
            max_mana: 0,
            last_seen_secs: 0,
        };
        let mut markers = Vec::new();
        let mut event = MinimapMarkersEvent {
            markers: &mut markers,
        };
        fill_minimap_peers(&mut event, &[&peer]);
        let mut expected = MinimapMarker::new([10.5, -0.5]);
        expected.rgb = 0x55_FFFF;
        expected.label = "Salted".into();
        expected.clamp_to_edge = true;
        assert_eq!(markers, [expected]);

        let shown = peer_waypoints(&[&peer]);
        assert_eq!(shown[0].name, "Salted (50/100 HP)");
        assert_eq!([shown[0].x, shown[0].y, shown[0].z], [10, 64, -1]);
    }

    #[test]
    fn enabled_waypoints_are_added_to_the_minimap() {
        let other = MinimapMarker::new([1.0, 2.0]);
        let mut markers = vec![other.clone()];
        let mut event = MinimapMarkersEvent {
            markers: &mut markers,
        };
        fill_minimap_markers(&mut event, &waypoints(), false);
        assert_eq!(event.markers.len(), 1);
        fill_minimap_markers(&mut event, &waypoints(), true);

        let mut expected = MinimapMarker::new([52.5, -19.5]);
        expected.rgb = 0x12_3456;
        expected.label = "Ragni".into();
        expected.clamp_to_edge = true;
        assert_eq!(markers, [other, expected]);
    }
}
