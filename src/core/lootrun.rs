//! Lootrun paths: a recorded 3D trail, the chests along it, and their text file format.
//!
//! One entry per line, fields separated by whitespace or a comma:
//!
//! ```text
//! # comment
//! P 100.5 64 -200.25
//! 101.5, 64, -200.25
//! C 103 65 -198 3 behind the waterfall
//! ```
//!
//! The path's name and color are not part of the format.

use std::fmt::Write;

/// ARGB color given to paths read from text.
pub const DEFAULT_PATH_COLOR: u32 = 0xFFFF_E070;

/// A recorded point must be farther than this from the previous one, in blocks.
const MIN_POINT_SPACING: f64 = 0.5;

/// A point of the trail, in world coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl PathPoint {
    fn distance_to(self, other: Self) -> f64 {
        let (dx, dy, dz) = (self.x - other.x, self.y - other.y, self.z - other.z);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// A loot chest, at its block coordinates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChestNode {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub tier: u8,
    pub note: Option<String>,
}

impl ChestNode {
    fn position(&self) -> PathPoint {
        PathPoint {
            x: f64::from(self.x),
            y: f64::from(self.y),
            z: f64::from(self.z),
        }
    }
}

/// A lootrun trail with its chests. `color` is ARGB.
#[derive(Clone, Debug, PartialEq)]
pub struct LootrunPath {
    pub name: String,
    pub points: Vec<PathPoint>,
    pub chests: Vec<ChestNode>,
    pub color: u32,
}

impl LootrunPath {
    /// Length of the trail in blocks: the sum of its straight segments.
    pub fn total_length(&self) -> f64 {
        self.points
            .windows(2)
            .map(|pair| pair[0].distance_to(pair[1]))
            .sum()
    }

    /// Index of the trail point closest to a position, and its distance in blocks.
    ///
    /// The earliest point wins a tie. `None` if the trail is empty.
    pub fn nearest_point_index(&self, x: f64, y: f64, z: f64) -> Option<(usize, f64)> {
        let origin = PathPoint { x, y, z };
        self.points
            .iter()
            .map(|point| point.distance_to(origin))
            .enumerate()
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    /// Chests at most `radius` blocks away from a position, in path order.
    ///
    /// Distances are measured to the chest's block coordinates, not to the block's center.
    pub fn chests_within(&self, x: f64, y: f64, z: f64, radius: f64) -> Vec<&ChestNode> {
        let origin = PathPoint { x, y, z };
        self.chests
            .iter()
            .filter(|chest| chest.position().distance_to(origin) <= radius)
            .collect()
    }

    /// Writes the points, then the chests, in the format [`Self::from_text`] reads.
    ///
    /// Notes are trimmed and kept on one line.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        // Writing to a `String` never fails.
        for PathPoint { x, y, z } in &self.points {
            let _ = writeln!(text, "P {x} {y} {z}");
        }
        for chest in &self.chests {
            let ChestNode { x, y, z, tier, .. } = chest;
            let _ = write!(text, "C {x} {y} {z} {tier}");
            if let Some(note) = &chest.note {
                let note = note.replace(['\r', '\n'], " ");
                let note = note.trim();
                if !note.is_empty() {
                    let _ = write!(text, " {note}");
                }
            }
            text.push('\n');
        }
        text
    }

    /// Reads a path from text, skipping comments and malformed lines.
    ///
    /// Points are kept as written, however close they are. The color is [`DEFAULT_PATH_COLOR`].
    pub fn from_text(name: &str, input: &str) -> Self {
        let mut path = Self {
            name: name.to_owned(),
            points: Vec::new(),
            chests: Vec::new(),
            color: DEFAULT_PATH_COLOR,
        };
        for line in input.lines().map(str::trim) {
            if line.starts_with('#') {
                continue;
            }
            if let Some(chest) = parse_chest(line) {
                path.add_chest(chest);
            } else if let Some(point) = parse_point(line) {
                path.points.push(point);
            }
        }
        path
    }

    /// Records a position, unless it is within 0.5 blocks of the last point or not finite.
    pub fn add_point(&mut self, x: f64, y: f64, z: f64) {
        let point = PathPoint { x, y, z };
        let too_close = self
            .points
            .last()
            .is_some_and(|last| last.distance_to(point) <= MIN_POINT_SPACING);
        if point.is_finite() && !too_close {
            self.points.push(point);
        }
    }

    /// Adds a chest, unless one is already known at the same block. The known one is kept as is.
    pub fn add_chest(&mut self, chest: ChestNode) {
        let known = self
            .chests
            .iter()
            .any(|other| (other.x, other.y, other.z) == (chest.x, chest.y, chest.z));
        if !known {
            self.chests.push(chest);
        }
    }
}

/// Parses `P x y z` or `x y z`.
fn parse_point(line: &str) -> Option<PathPoint> {
    let mut rest = match split_field(line) {
        ("P", rest) => rest,
        _ => line,
    };
    let point = PathPoint {
        x: next_number(&mut rest)?,
        y: next_number(&mut rest)?,
        z: next_number(&mut rest)?,
    };
    (rest.is_empty() && point.is_finite()).then_some(point)
}

/// Parses `C x y z tier [note]`.
fn parse_chest(line: &str) -> Option<ChestNode> {
    let ("C", mut rest) = split_field(line) else {
        return None;
    };
    Some(ChestNode {
        x: next_number(&mut rest)?,
        y: next_number(&mut rest)?,
        z: next_number(&mut rest)?,
        tier: next_number(&mut rest)?,
        note: (!rest.is_empty()).then(|| rest.to_owned()),
    })
}

/// Takes the next field off `rest` and parses it.
fn next_number<T: std::str::FromStr>(rest: &mut &str) -> Option<T> {
    let (field, tail) = split_field(rest);
    *rest = tail;
    field.parse().ok()
}

/// Splits a trimmed line after its first field, dropping the whitespace or comma that ends it.
///
/// Only a comma touching the field is a separator, so a note may itself start with one.
fn split_field(line: &str) -> (&str, &str) {
    let end = line
        .find(|c: char| c == ',' || c.is_whitespace())
        .unwrap_or(line.len());
    let (field, rest) = line.split_at(end);
    (field, rest.strip_prefix(',').unwrap_or(rest).trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64, z: f64) -> PathPoint {
        PathPoint { x, y, z }
    }

    fn chest(x: i32, y: i32, z: i32, tier: u8, note: Option<&str>) -> ChestNode {
        ChestNode {
            x,
            y,
            z,
            tier,
            note: note.map(str::to_owned),
        }
    }

    fn path(points: &[PathPoint], chests: &[ChestNode]) -> LootrunPath {
        LootrunPath {
            name: "test".to_owned(),
            points: points.to_vec(),
            chests: chests.to_vec(),
            color: DEFAULT_PATH_COLOR,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn length_sums_the_segments() {
        let run = path(
            &[
                point(0.0, 0.0, 0.0),
                point(3.0, 4.0, 0.0),
                point(3.0, 4.0, -12.0),
                point(1.0, 3.0, -10.0),
            ],
            &[],
        );
        assert_close(run.total_length(), 5.0 + 12.0 + 3.0);
    }

    #[test]
    fn length_needs_two_points() {
        assert_close(path(&[], &[]).total_length(), 0.0);
        assert_close(path(&[point(5.0, 6.0, 7.0)], &[]).total_length(), 0.0);
    }

    #[test]
    fn finds_the_nearest_point() {
        let run = path(
            &[
                point(0.0, 64.0, 0.0),
                point(10.0, 64.0, 0.0),
                point(10.0, 80.0, 0.0),
            ],
            &[],
        );
        let (index, distance) = run.nearest_point_index(13.0, 68.0, 0.0).unwrap();
        assert_eq!(index, 1);
        assert_close(distance, 5.0);
        assert_eq!(run.nearest_point_index(10.0, 79.0, 0.0), Some((2, 1.0)));
    }

    #[test]
    fn nearest_point_prefers_the_earliest_on_a_tie() {
        let run = path(&[point(-1.0, 0.0, 0.0), point(1.0, 0.0, 0.0)], &[]);
        assert_eq!(run.nearest_point_index(0.0, 0.0, 0.0), Some((0, 1.0)));
    }

    #[test]
    fn an_empty_path_has_no_nearest_point() {
        assert_eq!(path(&[], &[]).nearest_point_index(0.0, 0.0, 0.0), None);
    }

    #[test]
    fn finds_chests_within_an_inclusive_radius() {
        let run = path(
            &[],
            &[
                chest(3, 4, 0, 1, None),
                chest(0, 0, 6, 2, None),
                chest(0, -2, 0, 3, None),
            ],
        );
        let tiers = |radius| -> Vec<u8> {
            run.chests_within(0.0, 0.0, 0.0, radius)
                .iter()
                .map(|chest| chest.tier)
                .collect()
        };
        assert_eq!(tiers(5.0), [1, 3]);
        assert_eq!(tiers(4.99), [3]);
        assert_eq!(tiers(100.0), [1, 2, 3]);
        assert!(tiers(1.0).is_empty());
        assert!(tiers(-10.0).is_empty());
    }

    #[test]
    fn recording_skips_points_close_to_the_last_one() {
        let mut run = path(&[], &[]);
        run.add_point(0.0, 64.0, 0.0);
        run.add_point(0.0, 64.0, 0.0);
        run.add_point(0.3, 64.0, 0.3);
        run.add_point(0.5, 64.0, 0.0);
        assert_eq!(run.points, [point(0.0, 64.0, 0.0)]);

        run.add_point(0.6, 64.0, 0.0);
        // Only the last point counts: walking back over the trail is recorded.
        run.add_point(0.0, 64.0, 0.0);
        assert_eq!(
            run.points,
            [
                point(0.0, 64.0, 0.0),
                point(0.6, 64.0, 0.0),
                point(0.0, 64.0, 0.0)
            ]
        );
    }

    #[test]
    fn slow_movement_is_still_recorded() {
        let mut run = path(&[], &[]);
        for step in 0..=8 {
            run.add_point(f64::from(step) * 0.25, 0.0, 0.0);
        }
        let xs: Vec<f64> = run.points.iter().map(|point| point.x).collect();
        assert_eq!(xs, [0.0, 0.75, 1.5]);
    }

    #[test]
    fn recording_skips_points_that_are_not_finite() {
        let mut run = path(&[], &[]);
        run.add_point(f64::NAN, 0.0, 0.0);
        run.add_point(0.0, f64::INFINITY, 0.0);
        assert!(run.points.is_empty());
    }

    #[test]
    fn chests_are_unique_per_block() {
        let mut run = path(&[], &[]);
        run.add_chest(chest(1, 2, 3, 1, Some("first")));
        run.add_chest(chest(1, 2, 3, 4, None));
        run.add_chest(chest(1, 2, 4, 4, None));
        assert_eq!(
            run.chests,
            [chest(1, 2, 3, 1, Some("first")), chest(1, 2, 4, 4, None)]
        );
    }

    #[test]
    fn writes_one_entry_per_line() {
        let run = path(
            &[point(100.5, 64.0, -200.25)],
            &[
                chest(1, 2, -3, 4, Some("top floor")),
                chest(5, 6, 7, 1, None),
            ],
        );
        assert_eq!(
            run.to_text(),
            "P 100.5 64 -200.25\nC 1 2 -3 4 top floor\nC 5 6 7 1\n"
        );
        assert_eq!(path(&[], &[]).to_text(), "");
    }

    #[test]
    fn text_round_trips() {
        let run = path(
            &[
                point(0.1 + 0.2, 64.0, -1.0 / 3.0),
                point(0.4, 64.0, -1.0 / 3.0),
                point(1e-12, -64.0, 3e7),
            ],
            &[
                chest(
                    i32::MIN,
                    -64,
                    i32::MAX,
                    4,
                    Some("hidden,  up 2 # ladders é"),
                ),
                chest(1, 2, 3, 0, Some(", leading comma")),
                chest(1, 2, 4, 255, None),
            ],
        );
        assert_eq!(LootrunPath::from_text("test", &run.to_text()), run);
    }

    #[test]
    fn notes_stay_on_one_line() {
        let run = path(
            &[],
            &[
                chest(1, 2, 3, 1, Some(" two\nlines\r\n")),
                chest(4, 5, 6, 1, Some(" \n ")),
            ],
        );
        assert_eq!(
            LootrunPath::from_text("test", &run.to_text()).chests,
            [
                chest(1, 2, 3, 1, Some("two lines")),
                chest(4, 5, 6, 1, None)
            ]
        );
    }

    #[test]
    fn reads_every_line_format() {
        let run = LootrunPath::from_text(
            "canyon",
            "# P 9 9 9\r\n\r\nP 1 2.5 -3\r\n  4 5 6  \r\n7, 8, 9\n10,11,12\nP\t13\t14\t15\n\
             C 1 2 3 4\nC 5, 6, 7, 2, by the tree\n  # done",
        );
        assert_eq!(run.name, "canyon");
        assert_eq!(run.color, DEFAULT_PATH_COLOR);
        assert_eq!(
            run.points,
            [
                point(1.0, 2.5, -3.0),
                point(4.0, 5.0, 6.0),
                point(7.0, 8.0, 9.0),
                point(10.0, 11.0, 12.0),
                point(13.0, 14.0, 15.0)
            ]
        );
        assert_eq!(
            run.chests,
            [
                chest(1, 2, 3, 4, None),
                chest(5, 6, 7, 2, Some("by the tree"))
            ]
        );
    }

    #[test]
    fn reading_drops_duplicate_chests() {
        let run = LootrunPath::from_text("test", "C 1 2 3 4 kept\nC 1 2 3 1 dropped");
        assert_eq!(run.chests, [chest(1, 2, 3, 4, Some("kept"))]);
    }

    #[test]
    fn malformed_lines_are_skipped() {
        for line in [
            "",
            "P",
            "P 1 2",
            "P 1 2 3 4",
            "P 1 two 3",
            "P NaN 2 3",
            "P 1 inf 3",
            "1 2",
            "1 2 3 4",
            "1,,2,3",
            "X 1 2 3",
            "C",
            "C 1 2 3",
            "C 1.5 2 3 4",
            "C 1 2 3 256",
            "C 1 2 3 -1",
            "C 1 2 3 note",
            "C 99999999999 2 3 4",
            "é 1 2 3",
        ] {
            let run = LootrunPath::from_text("test", &format!("P 1 1 1\n{line}\nC 2 2 2 2"));
            assert_eq!(run.points, [point(1.0, 1.0, 1.0)], "{line:?}");
            assert_eq!(run.chests, [chest(2, 2, 2, 2, None)], "{line:?}");
        }
    }
}
