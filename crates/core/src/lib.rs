//! Nix App Center core: search, try, keep and the config engine, without UI.
//! Front ends render the same data (packages, actions) their own way.

mod app_meta;
mod appstream_db;
mod build_flags;
mod cache;
mod caches;
mod categories;
mod changes;
mod config_attach;
mod config_gen;
mod config_layout;
mod detail;
mod enabled;
mod extensions;
mod flathub;
mod foreign;
mod history;
mod http;
mod installed;
mod launch;
mod locate;
mod manifest;
mod nix_check;
mod nixos_search;
mod nixsoftware;
mod oars;
mod options;
mod package;
mod paths;
mod profiles;
mod progress;
mod ratings;
mod required_file;
mod resolve;
mod reviews;
mod search;
mod session_cache;
mod settings;
mod storage;
mod system_settings;
mod task_log;
mod tried;
mod updates;
mod user_profile;
mod util;
mod versions;
mod why;

pub use app_meta::{AppMeta, app_meta, nix_releases};
pub use appstream_db::{
    LocalHit, apps_for_file_type, brand_colors, init_background as init_appstream_db,
    is_settled as appstream_settled, local_app, package_for_app, search_local, wait_appstream,
};
pub use build_flags::BuildFlag;
pub use caches::{Cache, cache_trusted, flake_cache, trusted_caches, untrust_cache};
pub use categories::{
    category_sections_union, popular_packages, recently_updated_packages, resolve_dev_apps,
};
pub use changes::{Change, ChangeSet, Kind as ChangeKind, parse as parse_changes};
pub use config_attach::{
    AttachPlan, commit as attach_commit, detach, is_attached, plan as attach_plan,
};
pub use config_gen::{
    ApplyOutcome, apply_argv, apply_config, run_reviewed, run_streaming, stop_running,
};
pub use config_gen::{default_home_block, written_line};
pub use config_layout::{
    Layout, LayoutKind, ScopeTarget, Verified, detect as detect_layout, suggested_flakes,
    verify as verify_layout,
};
pub use detail::{PackageDetail, closure_size, detail};
pub use enabled::{config_allows, declared_in, enabled_modules};
pub use extensions::{
    Extension, extension_name, extensions, extensions_exclusive, takes_extensions,
};
pub use flathub::{Addon, DevApp, Release, flathub_installs};
pub use foreign::{appimage_files, installer_name, remove_foreign};
pub use history::{
    AppsDiff, Point as HistoryPoint, Scope as HistoryScope, apps_diff, go_back_steps, history,
    kept_diff, needs_restart, pending_changes, record as record_history,
    restore as restore_history, running_specialisation,
};
pub use http::exists as url_exists;
pub use installed::{Installed, Origin, find as find_installed, installed_index};
pub use launch::{ShellOutcome, run, run_command, run_failure, shell, shell_command};
pub use locate::{download_locate_db, locate_binary, locate_ready};
pub use manifest::{
    Allowance, InstallMode, KeptEntry, Manifest, Pin, allow, applied, applied_since, apply_pending,
    import_flake_module, keep, keep_allowing, load_manifest, pin_at, pin_current, set_blocks,
    set_extensions, set_flags, set_mode, set_option, set_options, set_pin, trust_cache, unkeep,
    unset_option, unset_options,
};
pub use nix_check::{DryRun, dry_build, parse_block};
pub use nixsoftware::similar_apps;
pub use options::{
    FLAKE_MODULE, NixOption, hm_module_for, module_for, search_flake_modules, search_hm_options,
    search_options,
};
pub use package::{Action, Actions, IconKind, Kind, Package, actions_for};
pub use profiles::{
    ProfileApp, ProfilePackage, Scope, installed_app, profile_apps, profile_packages, store_sizes,
};
pub use progress::{FailedAssertion, Phase, Refusal, StreamEvent, failed_assertions, refusal};
pub use ratings::{Rating, rating_for};
pub use required_file::{RequiredFile, add_required_file, required_file};
pub use resolve::{report_mapping, resolve_app_id};
pub use reviews::{Review, ReviewAction, act_on_review, reviews_for, submit_review};
pub use search::{ResultMeta, SearchResult, results_meta, search, search_apps};
/// A setting's value, as JSON.
pub use serde_json::Value as SettingValue;
pub use session_cache::{
    cached_app_meta, cached_bytes_if_present, cached_fetch_bytes, forget_app_meta, known_icon_url,
    remember_icon_url,
};
pub use settings::{Settings, load_settings, save_settings};
pub use storage::{
    AppOrigin, AppSize, AutoCleanup, Category, GenProfile, Generation, HomeDir, HomeKind,
    StorageReport, auto_cleanup, auto_optimise_on, clear_cache, home_usage, last_storage_report,
    optimise_command, set_auto_cleanup, storage_report, store_free_space,
};
pub use system_settings::{
    Setting, SettingKind, load_settings as load_system_settings, update_inputs_steps,
    write_settings as write_system_settings,
};
pub use task_log::{TaskLog, save_task_log, task_logs};
pub use tried::{TriedEntry, TriedLog, garbage_collect, load_tried, record_tried, remove_tried};
pub use updates::{
    AppUpdate, FlakeInput, Latest, ReleaseEdit, ReleasePlan, Source, UpdateMethod, app_updates,
    current_source, drop_release_backup, flake_inputs, input_latest, inputs_update_command,
    installable, latest, newer_in_unstable, newer_release, nixpkgs_ref, pinned_rev,
    release_mismatch, release_plan, revert_release_edit, updatable_apps, update_command,
    version_newer, write_release_edit,
};
pub use user_profile::{
    ProfileElement, nix_env_names, nix_env_remove, profile_add, profile_elements, profile_remove,
};
pub use util::{ROOT_REFUSAL, is_root, now_unix};
pub use versions::{VersionChoice, versions};
pub use why::{Keeper, why};

// Serializes tests that change environment variables.
#[cfg(test)]
pub(crate) fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// `std::env::set_var` for a test holding `env_lock`.
#[cfg(test)]
pub(crate) fn set_env(key: &str, value: impl AsRef<std::ffi::OsStr>) {
    // SAFETY: tests touching the environment hold env_lock.
    unsafe { std::env::set_var(key, value) }
}

/// `std::env::remove_var` for a test holding `env_lock`.
#[cfg(test)]
pub(crate) fn remove_env(key: &str) {
    // SAFETY: tests touching the environment hold env_lock.
    unsafe { std::env::remove_var(key) }
}
