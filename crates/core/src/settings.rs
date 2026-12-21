//! User settings, in `$XDG_CONFIG_HOME/nix-app-center/settings.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// NixOS configuration folder, instead of `/etc/nixos`.
    pub config_dir: Option<PathBuf>,
    /// `nixosConfigurations` entry, instead of the hostname.
    pub host: Option<String>,
    /// Check for updates once a day and notify.
    pub auto_check_updates: bool,
    /// Last background update check (Unix seconds).
    pub last_update_check: u64,
    /// The user's random ODRS id.
    pub odrs_user_hash: Option<String>,
    /// Keep apps in the system packages instead of the user's.
    pub install_for_everyone: bool,
    /// The welcome tour was seen.
    pub onboarded: bool,
    /// The user's own apply command, for unusual setups.
    pub apply_command: Option<String>,
    /// Flakes searched besides the configuration's inputs
    /// (`github:owner/repo`).
    #[serde(default)]
    pub extra_flakes: Vec<String>,
    /// Show what an apply changes before activating it.
    #[serde(default = "yes")]
    pub review_changes: bool,
    /// Keep proprietary apps without asking for each one.
    #[serde(default)]
    pub allow_all_unfree: bool,
    /// Search also lists the packages providing a command.
    #[serde(default = "yes")]
    pub search_by_command: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_dir: None,
            host: None,
            auto_check_updates: true,
            last_update_check: 0,
            odrs_user_hash: None,
            install_for_everyone: false,
            onboarded: false,
            apply_command: None,
            extra_flakes: Vec::new(),
            review_changes: true,
            allow_all_unfree: false,
            search_by_command: true,
        }
    }
}

fn settings_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::util::home().join(".config"));
    base.join("nix-app-center/settings.json")
}

/// The saved settings, defaults when missing or unreadable.
pub fn load_settings() -> Settings {
    std::fs::read(settings_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Saves `s`. An unparsable settings file is kept as `settings.json.bad`.
pub fn save_settings(s: &Settings) -> std::io::Result<()> {
    let path = settings_path();
    if let Ok(old) = std::fs::read(&path) {
        if serde_json::from_slice::<Settings>(&old).is_err() {
            std::fs::write(path.with_extension("json.bad"), old)?;
        }
    }
    let json = serde_json::to_vec_pretty(s).map_err(std::io::Error::other)?;
    crate::paths::write_atomic(&path, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_keeps_an_unparsable_file_aside() {
        let _g = crate::env_lock();
        let dir =
            std::env::temp_dir().join(format!("nix-app-center-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let path = settings_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ broken").unwrap();
        save_settings(&Settings::default()).unwrap();
        assert_eq!(
            std::fs::read_to_string(path.with_extension("json.bad")).unwrap(),
            "{ broken"
        );
        assert!(serde_json::from_slice::<Settings>(&std::fs::read(&path).unwrap()).is_ok());
        std::env::remove_var("XDG_CONFIG_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
