//! Settings shared by every instance, outside the plugin state: `config.json` in the system's
//! folder for settings, in a folder of the plugin's own ([`CONFIG_DIR`]):
//!
//! - Linux: `$XDG_CONFIG_HOME/semla`, normally `~/.config/semla`
//! - Windows: `%APPDATA%\semla`
//! - macOS: `~/Library/Application Support/semla`
//!
//! In the example: the language and help tips on or off. Things that belong to the user rather
//! than to a project go here (window preferences, favourite folders); things that belong to the
//! project go in the plugin state (see [`crate::state`]).
//!
//! GUI thread only. Reading is tolerant (a missing or broken file means defaults), and writing
//! keeps keys it doesn't know about. Tests use a settings map in memory instead of the file.

use serde_json::{Map, Value};
use std::path::PathBuf;

/// The plugin's folder in the system's settings folder.
pub const CONFIG_DIR: &str = "semla";

const LANGUAGE: &str = "language";
const HELP_TIPS: &str = "help_tips";

/// The user's home folder (`/` if there is none).
pub fn home_dir() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// An absolute path from environment variable `var`.
fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// The system's folder for settings (see the module docs).
fn config_dir() -> PathBuf {
    if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home_dir().join("AppData").join("Roaming"))
    } else if cfg!(target_os = "macos") {
        home_dir().join("Library").join("Application Support")
    } else {
        env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home_dir().join(".config"))
    }
}

#[cfg_attr(test, allow(dead_code))]
fn config_file() -> PathBuf {
    config_dir().join(CONFIG_DIR).join("config.json")
}

#[cfg(not(test))]
fn read() -> Map<String, Value> {
    std::fs::read(config_file())
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| match value {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

#[cfg(not(test))]
fn save(map: Map<String, Value>) {
    let file = config_file();
    let Some(parent) = file.parent() else { return };
    let Ok(json) = serde_json::to_vec_pretty(&Value::Object(map)) else {
        return;
    };
    // Write a temporary file and rename it, so another instance never reads half a file.
    let temp = parent.join(format!("config.json.{}.tmp", std::process::id()));
    let _ = std::fs::create_dir_all(parent)
        .and_then(|_| std::fs::write(&temp, json))
        .and_then(|_| std::fs::rename(&temp, &file));
}

#[cfg(test)]
thread_local! {
    static TEST_CONFIG: std::cell::RefCell<Map<String, Value>> = Default::default();
}

#[cfg(test)]
fn read() -> Map<String, Value> {
    TEST_CONFIG.with(|config| config.borrow().clone())
}

#[cfg(test)]
fn save(map: Map<String, Value>) {
    TEST_CONFIG.with(|config| *config.borrow_mut() = map);
}

/// Set `key` to `value`. Errors are ignored: these are conveniences.
fn write(key: &str, value: Value) {
    let mut map = read();
    if map.get(key) == Some(&value) {
        return;
    }
    map.insert(key.into(), value);
    save(map);
}

/// The language code ("EN", "SV"), if saved.
#[cfg_attr(test, allow(dead_code))]
pub fn language() -> Option<String> {
    read()
        .get(LANGUAGE)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg_attr(test, allow(dead_code))]
pub fn set_language(code: &str) {
    write(LANGUAGE, code.into());
}

/// Whether help tips are on, if saved.
#[cfg_attr(test, allow(dead_code))]
pub fn help_tips() -> Option<bool> {
    read().get(HELP_TIPS).and_then(Value::as_bool)
}

#[cfg_attr(test, allow(dead_code))]
pub fn set_help_tips(on: bool) {
    write(HELP_TIPS, on.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_keep_each_other_and_unknown_keys() {
        assert_eq!(language(), None);
        write("from_a_newer_version", 7.into());
        set_language("SV");
        set_help_tips(false);
        assert_eq!(language().as_deref(), Some("SV"));
        assert_eq!(help_tips(), Some(false));
        assert_eq!(read()["from_a_newer_version"], 7);
        // Edited by hand: what can't be read is left out.
        write(LANGUAGE, 3.into());
        assert_eq!(language(), None);
        assert_eq!(help_tips(), Some(false));
    }

    #[test]
    fn the_settings_folder_is_the_systems() {
        let dir = config_dir();
        assert!(dir.is_absolute());
        if cfg!(target_os = "linux") && std::env::var_os("XDG_CONFIG_HOME").is_none() {
            assert_eq!(dir, home_dir().join(".config"));
        }
        assert!(config_file().ends_with(format!("{CONFIG_DIR}/config.json")));
    }
}
