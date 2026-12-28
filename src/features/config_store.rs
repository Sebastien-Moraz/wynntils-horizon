//! Keeps the settings in a TOML file of the user's configuration directory.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::core::config::Config;

const DIR_NAME: &str = "wynntils_horizon";
const FILE_NAME: &str = "wynntils_horizon.toml";

/// Where the mod keeps its files: `$XDG_CONFIG_HOME/wynntils_horizon`, or
/// `$HOME/.config/wynntils_horizon`, or a temporary directory without either.
pub fn data_dir() -> PathBuf {
    data_dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// The XDG specification has empty and relative paths ignored.
fn data_dir_from(xdg_config_home: Option<OsString>, home: Option<OsString>) -> PathBuf {
    let absolute = |dir: OsString| Some(PathBuf::from(dir)).filter(|dir| dir.is_absolute());
    xdg_config_home
        .and_then(absolute)
        .or_else(|| home.and_then(absolute).map(|home| home.join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join(DIR_NAME)
}

/// The settings file.
pub fn config_path() -> PathBuf {
    data_dir().join(FILE_NAME)
}

/// The saved settings, or the defaults if there are none or they can't be read.
pub fn load() -> Config {
    load_from(&config_path())
}

/// Saves the settings and returns the file they are in.
pub fn save(config: &Config) -> io::Result<PathBuf> {
    let path = config_path();
    save_to(&path, config)?;
    Ok(path)
}

fn load_from(path: &Path) -> Config {
    std::fs::read_to_string(path)
        .map_or_else(|_| Config::default(), |toml| Config::from_toml(&toml))
}

fn save_to(path: &Path, config: &Config) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, config.to_toml())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of this test's own, not created yet.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wynntils_horizon_config_{name}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn saved_settings_are_loaded_back() {
        let dir = test_dir("round_trip");
        let path = dir.join("nested").join(FILE_NAME);
        let mut config = Config {
            hud_enabled: false,
            hud_x: 12.5,
            spell_tick_interval: 4,
            ..Config::default()
        };
        config.toggle_locked_slot(7);

        save_to(&path, &config).unwrap();
        assert_eq!(load_from(&path), config);

        // A second save replaces the first.
        save_to(&path, &Config::default()).unwrap();
        assert_eq!(load_from(&path), Config::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_or_unreadable_settings_are_the_defaults() {
        let dir = test_dir("missing");
        let path = dir.join(FILE_NAME);
        assert_eq!(load_from(&path), Config::default());

        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"[hud]\nenabled = false\n\xFF").unwrap();
        assert_eq!(load_from(&path), Config::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn data_dir_prefers_xdg_then_home_then_temp() {
        let dir = |xdg: Option<&str>, home: Option<&str>| {
            data_dir_from(xdg.map(OsString::from), home.map(OsString::from))
        };
        let in_home = Path::new("/home/me/.config/wynntils_horizon");
        assert_eq!(
            dir(Some("/xdg"), Some("/home/me")),
            Path::new("/xdg/wynntils_horizon")
        );
        assert_eq!(dir(None, Some("/home/me")), in_home);
        assert_eq!(dir(Some(""), Some("/home/me")), in_home);
        assert_eq!(dir(Some("relative"), Some("/home/me")), in_home);
        assert_eq!(dir(None, None), std::env::temp_dir().join(DIR_NAME));
    }
}
