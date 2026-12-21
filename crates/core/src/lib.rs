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

pub use app_meta::{app_meta, nix_releases, AppMeta};
pub use appstream_db::{
    apps_for_file_type, brand_colors, init_background as init_appstream_db,
    is_settled as appstream_settled, local_app, package_for_app, search_local, wait_appstream,
    LocalHit,
};
pub use build_flags::BuildFlag;
pub use caches::{cache_trusted, flake_cache, trusted_caches, untrust_cache, Cache};
pub use categories::{
    category_sections_union, popular_packages, recently_updated_packages, resolve_dev_apps,
};
pub use changes::{parse as parse_changes, Change, ChangeSet, Kind as ChangeKind};
pub use config_attach::{
    commit as attach_commit, detach, is_attached, plan as attach_plan, AttachPlan,
};
pub use config_gen::{
    apply_argv, apply_config, run_reviewed, run_streaming, stop_running, ApplyOutcome,
};
pub use config_gen::{default_home_block, written_line};
pub use config_layout::{
    detect as detect_layout, suggested_flakes, verify as verify_layout, Layout, LayoutKind,
    ScopeTarget, Verified,
};
pub use detail::{closure_size, detail, PackageDetail};
pub use enabled::{config_allows, declared_in, enabled_modules};
pub use extensions::{
    extension_name, extensions, extensions_exclusive, takes_extensions, Extension,
};
pub use flathub::{flathub_installs, Addon, DevApp, Release};
pub use foreign::{appimage_files, installer_name, remove_foreign};
pub use history::{
    apps_diff, go_back_steps, history, kept_diff, needs_restart, pending_changes,
    record as record_history, restore as restore_history, running_specialisation, AppsDiff,
    Point as HistoryPoint, Scope as HistoryScope,
};
pub use http::exists as url_exists;
pub use installed::{find as find_installed, installed_index, Installed, Origin};
pub use launch::{run, run_command, run_failure, shell, shell_command, ShellOutcome};
pub use locate::{download_locate_db, locate_binary, locate_ready};
pub use manifest::{
    allow, applied, applied_since, apply_pending, import_flake_module, keep, keep_allowing,
    load_manifest, pin_at, pin_current, set_blocks, set_extensions, set_flags, set_mode,
    set_option, set_options, set_pin, trust_cache, unkeep, unset_option, unset_options, Allowance,
    InstallMode, KeptEntry, Manifest, Pin,
};
pub use nix_check::{dry_build, parse_block, DryRun};
pub use nixsoftware::similar_apps;
pub use options::{
    hm_module_for, module_for, search_flake_modules, search_hm_options, search_options, NixOption,
    FLAKE_MODULE,
};
pub use package::{actions_for, Action, Actions, IconKind, Kind, Package};
pub use profiles::{
    installed_app, profile_apps, profile_packages, store_sizes, ProfileApp, ProfilePackage, Scope,
};
pub use progress::{failed_assertions, refusal, FailedAssertion, Phase, Refusal, StreamEvent};
pub use ratings::{rating_for, Rating};
pub use required_file::{add_required_file, required_file, RequiredFile};
pub use resolve::{report_mapping, resolve_app_id};
pub use reviews::{act_on_review, reviews_for, submit_review, Review, ReviewAction};
pub use search::{results_meta, search, search_apps, ResultMeta, SearchResult};
/// A setting's value, as JSON.
pub use serde_json::Value as SettingValue;
pub use session_cache::{
    cached_app_meta, cached_bytes_if_present, cached_fetch_bytes, forget_app_meta, known_icon_url,
    remember_icon_url,
};
pub use settings::{load_settings, save_settings, Settings};
pub use storage::{
    auto_cleanup, auto_optimise_on, clear_cache, home_usage, last_storage_report, optimise_command,
    set_auto_cleanup, storage_report, store_free_space, AppOrigin, AppSize, AutoCleanup, Category,
    GenProfile, Generation, HomeDir, HomeKind, StorageReport,
};
pub use system_settings::{
    load_settings as load_system_settings, update_inputs_steps,
    write_settings as write_system_settings, Setting, SettingKind,
};
pub use task_log::{save_task_log, task_logs, TaskLog};
pub use tried::{garbage_collect, load_tried, record_tried, remove_tried, TriedEntry, TriedLog};
pub use updates::{
    app_updates, current_source, drop_release_backup, flake_inputs, input_latest,
    inputs_update_command, installable, latest, newer_in_unstable, newer_release, nixpkgs_ref,
    pinned_rev, release_mismatch, release_plan, revert_release_edit, updatable_apps,
    update_command, version_newer, write_release_edit, AppUpdate, FlakeInput, Latest, ReleaseEdit,
    ReleasePlan, Source, UpdateMethod,
};
pub use user_profile::{
    nix_env_names, nix_env_remove, profile_add, profile_elements, profile_remove, ProfileElement,
};
pub use util::{is_root, now_unix, ROOT_REFUSAL};
pub use versions::{versions, VersionChoice};
pub use why::{why, Keeper};

// Serializes tests that change environment variables.
#[cfg(test)]
pub(crate) fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
