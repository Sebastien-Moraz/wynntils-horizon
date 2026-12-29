//! Records a lootrun as the player walks it, keeps runs on disk and reads their subcommands.

// Nothing calls this module until `lib.rs` and `commands.rs` are wired to it.
#![allow(dead_code)]

use std::io;
use std::path::{Path, PathBuf};

use crate::core::lootrun::{ChestNode, DEFAULT_PATH_COLOR, LootrunPath};
use crate::features::config_store;

const DIR_NAME: &str = "lootruns";
const EXTENSION: &str = "txt";
const DEFAULT_SAMPLE_DIST: f64 = 2.5;
/// A chest this close to a known one, in blocks, is the same chest.
const CHEST_DEDUP_DIST: f64 = 2.0;
const MAX_NAME_LEN: usize = 64;

const USAGE: &str = "usage: status | start <name> | stop | save [name] | load <name> | list | \
                     clear | chest <tier 1-4> [note] | delete <name>";

/// Where the runs are saved.
pub fn lootrun_dir() -> PathBuf {
    config_store::data_dir().join(DIR_NAME)
}

/// Turns a run's name into a file stem of ASCII letters, digits, `-` and `_`.
///
/// Other characters become `_`. A name that looks like a path is refused.
pub fn sanitize_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.contains(['/', '\\']) || name.contains("..") {
        return Err(format!("lootrun name may not be a path: {name}"));
    }
    if !name.contains(|c: char| c.is_ascii_alphanumeric()) {
        return Err("lootrun name needs a letter or a digit".to_owned());
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(format!(
            "lootrun name is longer than {MAX_NAME_LEN} characters"
        ));
    }
    Ok(name
        .chars()
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
            _ => '_',
        })
        .collect())
}

/// The file of a run in `dir`, and the sanitized name it has.
fn file_in(dir: &Path, name: &str) -> Result<(PathBuf, String), String> {
    let stem = sanitize_name(name)?;
    Ok((dir.join(format!("{stem}.{EXTENSION}")), stem))
}

/// What `/... lootrun <subcommand>` asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LootrunSubcommand {
    Status,
    Start(String),
    Stop,
    Save(Option<String>),
    Load(String),
    List,
    Clear,
    Chest { tier: u8, note: Option<String> },
    Delete(String),
}

/// Reads the arguments that follow `lootrun`. None at all asks for the status.
///
/// Names come out sanitized; a name or note may span several arguments.
pub fn parse_subcommand(args: &[&str]) -> Result<LootrunSubcommand, String> {
    use LootrunSubcommand as Sub;

    let Some((&verb, rest)) = args.split_first() else {
        return Ok(Sub::Status);
    };
    let name = || {
        if rest.is_empty() {
            Err(USAGE.to_owned())
        } else {
            sanitize_name(&rest.join(" "))
        }
    };
    let bare = |command| {
        if rest.is_empty() {
            Ok(command)
        } else {
            Err(USAGE.to_owned())
        }
    };
    match verb.to_ascii_lowercase().as_str() {
        "status" => bare(Sub::Status),
        "stop" => bare(Sub::Stop),
        "list" => bare(Sub::List),
        "clear" => bare(Sub::Clear),
        "start" => name().map(Sub::Start),
        "load" => name().map(Sub::Load),
        "delete" => name().map(Sub::Delete),
        "save" if rest.is_empty() => Ok(Sub::Save(None)),
        "save" => name().map(|name| Sub::Save(Some(name))),
        "chest" => {
            let (tier, note) = rest.split_first().ok_or_else(|| USAGE.to_owned())?;
            let tier = tier
                .parse()
                .ok()
                .filter(|tier| (1..=4).contains(tier))
                .ok_or_else(|| format!("chest tier must be 1 to 4, not {tier}"))?;
            let note = note.join(" ");
            let note = note.trim();
            Ok(Sub::Chest {
                tier,
                note: (!note.is_empty()).then(|| note.to_owned()),
            })
        }
        _ => Err(USAGE.to_owned()),
    }
}

/// The lootrun being shown or recorded.
#[derive(Debug)]
pub struct LootrunManager {
    pub active: Option<LootrunPath>,
    pub recording: bool,
    /// How far the player moves before another point is recorded, in blocks.
    pub min_sample_dist: f64,
    pub last_recorded: Option<[f64; 3]>,
}

impl Default for LootrunManager {
    fn default() -> Self {
        Self {
            active: None,
            recording: false,
            min_sample_dist: DEFAULT_SAMPLE_DIST,
            last_recorded: None,
        }
    }
}

impl LootrunManager {
    /// Records a new, empty run, replacing the active one.
    pub fn start_recording(&mut self, name: String) {
        self.active = Some(LootrunPath {
            name,
            points: Vec::new(),
            chests: Vec::new(),
            color: DEFAULT_PATH_COLOR,
        });
        self.recording = true;
        self.last_recorded = None;
    }

    /// Ends the recording, keeping the run active. Returns its name, if one was being recorded.
    pub fn stop_recording(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.recording) {
            return None;
        }
        self.last_recorded = None;
        self.active.as_ref().map(|path| path.name.clone())
    }

    /// Adds a point if recording and far enough from the last one. Whether it was added.
    ///
    /// Cheap enough to call every tick.
    pub fn sample_position(&mut self, pos: [f64; 3]) -> bool {
        if !self.recording || !pos.iter().all(|c| c.is_finite()) {
            return false;
        }
        if let Some(last) = self.last_recorded
            && distance(last, pos) < self.min_sample_dist
        {
            return false;
        }
        let Some(path) = self.active.as_mut() else {
            return false;
        };
        let count = path.points.len();
        path.add_point(pos[0], pos[1], pos[2]);
        let added = path.points.len() > count;
        if added {
            self.last_recorded = Some(pos);
        }
        added
    }

    /// Adds the chest of the block at `pos` to the active run, unless one is known nearby.
    pub fn mark_chest(&mut self, pos: [f64; 3], tier: u8, note: Option<String>) -> bool {
        let Some(path) = self.active.as_mut() else {
            return false;
        };
        if !pos.iter().all(|c| c.is_finite()) {
            return false;
        }
        let [x, y, z] = pos.map(|c| c.floor() as i32);
        let block = [x, y, z].map(f64::from);
        let known = path.chests.iter().any(|chest| {
            distance([chest.x, chest.y, chest.z].map(f64::from), block) <= CHEST_DEDUP_DIST
        });
        if !known {
            path.add_chest(ChestNode {
                x,
                y,
                z,
                tier,
                note,
            });
        }
        !known
    }

    /// Saves the active run under its name and returns the file.
    pub fn save_active(&self) -> Result<PathBuf, String> {
        self.save_active_in(&lootrun_dir())
    }

    pub fn save_active_in(&self, dir: &Path) -> Result<PathBuf, String> {
        let path = self.active.as_ref().ok_or("no active lootrun to save")?;
        let (file, _) = file_in(dir, &path.name)?;
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&file, path.to_text()))
            .map_err(|error| format!("could not save {}: {error}", file.display()))?;
        Ok(file)
    }

    /// Makes a saved run the active one, ending any recording. Returns its name.
    pub fn load(&mut self, name: &str) -> Result<String, String> {
        self.load_in(&lootrun_dir(), name)
    }

    pub fn load_in(&mut self, dir: &Path, name: &str) -> Result<String, String> {
        let (file, stem) = file_in(dir, name)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("could not load lootrun {stem}: {error}"))?;
        self.active = Some(LootrunPath::from_text(&stem, &text));
        self.recording = false;
        self.last_recorded = None;
        Ok(stem)
    }

    /// The names of the saved runs, sorted.
    pub fn list_saved(&self) -> Vec<String> {
        self.list_saved_in(&lootrun_dir())
    }

    pub fn list_saved_in(&self, dir: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|file| file.is_file() && file.extension().is_some_and(|e| e == EXTENSION))
            .filter_map(|file| {
                let stem = file.file_stem()?.to_str()?;
                // Only names that `load` would find again.
                (sanitize_name(stem).ok()? == stem).then(|| stem.to_owned())
            })
            .collect();
        names.sort_unstable();
        names
    }

    /// Deletes a saved run. `false` if there was none.
    pub fn delete_saved(&self, name: &str) -> Result<bool, String> {
        self.delete_saved_in(&lootrun_dir(), name)
    }

    pub fn delete_saved_in(&self, dir: &Path, name: &str) -> Result<bool, String> {
        let (file, stem) = file_in(dir, name)?;
        match std::fs::remove_file(file) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(format!("could not delete lootrun {stem}: {error}")),
        }
    }

    /// Forgets the active run and ends any recording. Saved files are kept.
    pub fn clear_active(&mut self) {
        self.active = None;
        self.recording = false;
        self.last_recorded = None;
    }

    /// Lines describing the active run.
    pub fn format_status(&self) -> Vec<String> {
        let Some(path) = &self.active else {
            return vec!["No active lootrun".to_owned()];
        };
        let state = if self.recording {
            "recording"
        } else {
            "loaded"
        };
        vec![
            format!("Lootrun {} ({state})", path.name),
            format!(
                "points: {}, chests: {}, length: {:.0} blocks",
                path.points.len(),
                path.chests.len(),
                path.total_length() + 0.0 // an empty sum is -0.0
            ),
        ]
    }

    /// Carries out a subcommand and returns the lines to show the player.
    ///
    /// `position` is where the player is, if known; `start` and `chest` record it.
    pub fn run(&mut self, command: LootrunSubcommand, position: Option<[f64; 3]>) -> Vec<String> {
        self.run_in(&lootrun_dir(), command, position)
    }

    pub fn run_in(
        &mut self,
        dir: &Path,
        command: LootrunSubcommand,
        position: Option<[f64; 3]>,
    ) -> Vec<String> {
        use LootrunSubcommand as Sub;

        let line = match command {
            Sub::Status => return self.format_status(),
            Sub::Start(name) => {
                let line = format!("Recording lootrun {name}");
                self.start_recording(name);
                if let Some(pos) = position {
                    self.sample_position(pos);
                }
                line
            }
            Sub::Stop => self.stop_recording().map_or_else(
                || "Not recording".to_owned(),
                |name| format!("Stopped recording {name}; save it to keep it"),
            ),
            Sub::Save(name) => {
                if let (Some(name), Some(path)) = (name, self.active.as_mut()) {
                    path.name = name;
                }
                self.save_active_in(dir)
                    .map_or_else(|error| error, |file| format!("Saved to {}", file.display()))
            }
            Sub::Load(name) => self
                .load_in(dir, &name)
                .map_or_else(|error| error, |name| format!("Loaded lootrun {name}")),
            Sub::List => {
                let names = self.list_saved_in(dir);
                if names.is_empty() {
                    "No saved lootruns".to_owned()
                } else {
                    format!("Saved lootruns: {}", names.join(", "))
                }
            }
            Sub::Clear => {
                self.clear_active();
                "Lootrun cleared".to_owned()
            }
            Sub::Chest { tier, note } => match position {
                None => "Player position unknown".to_owned(),
                Some(_) if self.active.is_none() => "No active lootrun".to_owned(),
                Some(pos) if self.mark_chest(pos, tier, note) => {
                    format!("Marked tier {tier} chest")
                }
                Some(_) => "A chest is already marked here".to_owned(),
            },
            Sub::Delete(name) => match self.delete_saved_in(dir, &name) {
                Ok(true) => format!("Deleted lootrun {name}"),
                Ok(false) => format!("No saved lootrun {name}"),
                Err(error) => error,
            },
        };
        vec![line]
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use LootrunSubcommand as Sub;

    /// A directory of this test's own, not created yet.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_lootrun_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn recording(name: &str) -> LootrunManager {
        let mut manager = LootrunManager::default();
        manager.start_recording(name.to_owned());
        manager
    }

    fn xs(manager: &LootrunManager) -> Vec<f64> {
        let path = manager.active.as_ref().unwrap();
        path.points.iter().map(|point| point.x).collect()
    }

    #[test]
    fn samples_points_a_minimum_distance_apart() {
        let mut manager = recording("run");
        assert!(manager.sample_position([0.0, 64.0, 0.0]));
        assert!(!manager.sample_position([0.0, 64.0, 0.0]));
        assert!(!manager.sample_position([2.4, 64.0, 0.0]));
        assert!(manager.sample_position([2.5, 64.0, 0.0]));
        assert!(!manager.sample_position([f64::NAN, 64.0, 0.0]));
        assert_eq!(xs(&manager), [0.0, 2.5]);
        assert_eq!(manager.last_recorded, Some([2.5, 64.0, 0.0]));
    }

    #[test]
    fn a_tiny_sample_distance_still_skips_duplicates() {
        let mut manager = recording("run");
        manager.min_sample_dist = 0.0;
        assert!(manager.sample_position([0.0, 0.0, 0.0]));
        assert!(!manager.sample_position([0.0, 0.0, 0.0]));
        assert_eq!(xs(&manager), [0.0]);
    }

    #[test]
    fn samples_only_while_recording() {
        let mut manager = LootrunManager::default();
        assert!(!manager.sample_position([0.0, 0.0, 0.0]));
        assert_eq!(manager.stop_recording(), None);

        manager.start_recording("run".to_owned());
        assert_eq!(manager.stop_recording(), Some("run".to_owned()));
        assert!(!manager.sample_position([0.0, 0.0, 0.0]));
        assert!(xs(&manager).is_empty());
    }

    #[test]
    fn marks_chests_once() {
        let mut manager = LootrunManager::default();
        assert!(!manager.mark_chest([0.0, 0.0, 0.0], 1, None));

        manager.start_recording("run".to_owned());
        assert!(manager.mark_chest([-0.5, 64.9, 10.2], 3, Some("cave".to_owned())));
        // Two blocks away is the same chest; farther is another one.
        assert!(!manager.mark_chest([1.0, 64.0, 10.0], 1, None));
        assert!(manager.mark_chest([2.0, 64.0, 10.0], 2, None));
        assert!(!manager.mark_chest([f64::INFINITY, 0.0, 0.0], 1, None));

        let chests = &manager.active.as_ref().unwrap().chests;
        assert_eq!(chests.len(), 2);
        assert_eq!((chests[0].x, chests[0].y, chests[0].z), (-1, 64, 10));
        assert_eq!(chests[0].note.as_deref(), Some("cave"));
    }

    #[test]
    fn saves_loads_lists_and_deletes() {
        let dir = test_dir("round_trip");
        let mut manager = recording("zeta run");
        assert!(manager.list_saved_in(&dir).is_empty());
        manager.sample_position([1.5, 64.0, -2.0]);
        manager.sample_position([9.0, 64.0, -2.0]);
        manager.mark_chest([9.0, 64.0, -2.0], 4, Some("top".to_owned()));

        let file = manager.save_active_in(&dir).unwrap();
        assert_eq!(file, dir.join("zeta_run.txt"));
        let saved = manager.active.clone().unwrap();
        manager.start_recording("alpha".to_owned());
        manager.save_active_in(&dir).unwrap();
        std::fs::write(dir.join("notes.md"), "").unwrap();
        std::fs::write(dir.join("not a name.txt"), "").unwrap();
        assert_eq!(manager.list_saved_in(&dir), ["alpha", "zeta_run"]);

        assert_eq!(manager.load_in(&dir, "zeta run").unwrap(), "zeta_run");
        assert!(!manager.recording);
        let loaded = manager.active.as_ref().unwrap();
        assert_eq!(loaded.points, saved.points);
        assert_eq!(loaded.chests, saved.chests);

        assert_eq!(manager.delete_saved_in(&dir, "zeta_run"), Ok(true));
        assert_eq!(manager.delete_saved_in(&dir, "zeta_run"), Ok(false));
        assert!(manager.load_in(&dir, "zeta_run").is_err());
        // A failed load keeps the active run.
        assert!(manager.active.is_some());
        assert_eq!(manager.list_saved_in(&dir), ["alpha"]);

        manager.clear_active();
        assert!(manager.save_active_in(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_name(" Sky_run-2 ").unwrap(), "Sky_run-2");
        assert_eq!(sanitize_name("se sky.é:1").unwrap(), "se_sky___1");
        for name in [
            "",
            "  ",
            "___",
            "..",
            "../up",
            "a/b",
            "a\\b",
            "/etc/passwd",
            "a..b",
        ] {
            assert!(sanitize_name(name).is_err(), "{name:?}");
        }
        assert!(sanitize_name(&"a".repeat(MAX_NAME_LEN)).is_ok());
        assert!(sanitize_name(&"a".repeat(MAX_NAME_LEN + 1)).is_err());
    }

    #[test]
    fn parses_subcommands() {
        let ok = |args: &[&str]| parse_subcommand(args).unwrap();
        assert_eq!(ok(&[]), Sub::Status);
        assert_eq!(ok(&["STATUS"]), Sub::Status);
        assert_eq!(
            ok(&["start", "sky", "run"]),
            Sub::Start("sky_run".to_owned())
        );
        assert_eq!(ok(&["stop"]), Sub::Stop);
        assert_eq!(ok(&["save"]), Sub::Save(None));
        assert_eq!(ok(&["save", "a"]), Sub::Save(Some("a".to_owned())));
        assert_eq!(ok(&["load", "a"]), Sub::Load("a".to_owned()));
        assert_eq!(ok(&["list"]), Sub::List);
        assert_eq!(ok(&["clear"]), Sub::Clear);
        assert_eq!(ok(&["delete", "a"]), Sub::Delete("a".to_owned()));
        assert_eq!(
            ok(&["chest", "2"]),
            Sub::Chest {
                tier: 2,
                note: None
            }
        );
        assert_eq!(
            ok(&["chest", "4", "behind", "tree"]),
            Sub::Chest {
                tier: 4,
                note: Some("behind tree".to_owned())
            }
        );
        for args in [
            &["start"][..],
            &["load"],
            &["delete"],
            &["load", "../x"],
            &["stop", "now"],
            &["chest"],
            &["chest", "0"],
            &["chest", "5"],
            &["chest", "x"],
            &["fly"],
        ] {
            assert!(parse_subcommand(args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn runs_subcommands() {
        let dir = test_dir("run");
        let mut manager = LootrunManager::default();
        let mut run = |args: &[&str], position| {
            manager
                .run_in(&dir, parse_subcommand(args).unwrap(), position)
                .join("\n")
        };
        let here = Some([0.0, 64.0, 0.0]);
        assert_eq!(run(&["status"], None), "No active lootrun");
        assert_eq!(run(&["chest", "1"], here), "No active lootrun");
        run(&["start", "a"], here);
        assert_eq!(run(&["chest", "1"], None), "Player position unknown");
        assert_eq!(run(&["chest", "1"], here), "Marked tier 1 chest");
        assert_eq!(run(&["chest", "1"], here), "A chest is already marked here");
        assert_eq!(
            run(&["status"], None),
            "Lootrun a (recording)\npoints: 1, chests: 1, length: 0 blocks"
        );
        run(&["save", "b"], None);
        assert_eq!(run(&["list"], None), "Saved lootruns: b");
        assert_eq!(run(&["delete", "b"], None), "Deleted lootrun b");
        assert_eq!(run(&["list"], None), "No saved lootruns");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
