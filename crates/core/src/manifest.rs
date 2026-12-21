//! The kept apps, Nix App Center's source of truth. Each change rewrites the
//! generated files. An app may carry its own Nix blocks, user and system.

use crate::config_gen;
use crate::package::Package;
use crate::paths::data_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A package held at a nixpkgs revision. The revision is the truth; `since`
/// only dates the hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub rev: String,
    /// Hash of the revision's unpacked tarball, as `fetchTarball` wants it.
    pub sha256: String,
    /// When the hold started, Unix seconds.
    pub since: u64,
    /// The app version at that revision, for display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// A kept app. Flat JSON, so old manifests of bare packages still read.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KeptEntry {
    #[serde(flatten)]
    pub package: Package,
    /// User Nix block; `None` for a plain package entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_nix: Option<String>,
    /// System Nix block, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_nix: Option<String>,
    /// In the system packages instead of the user's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub system_wide: bool,
    /// Build options switched from their defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<(String, bool)>,
    /// Extensions the app is built with, from its package set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
    /// An option setting, not a package: `package.attr` is the option.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub option: bool,
    /// The user allowed this proprietary app.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_unfree: bool,
    /// The user allowed this app although nixpkgs marks it insecure.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_insecure: bool,
}

impl KeptEntry {
    pub fn simple(package: Package) -> Self {
        Self {
            package,
            ..Default::default()
        }
    }

    /// True when the app has its own Nix blocks.
    pub fn is_promoted(&self) -> bool {
        self.home_nix.is_some() || self.system_nix.is_some()
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    pub kept: Vec<KeptEntry>,
}

impl Manifest {
    /// The kept packages.
    pub fn packages(&self) -> Vec<Package> {
        self.kept
            .iter()
            .filter(|e| !e.option)
            .map(|e| e.package.clone())
            .collect()
    }

    /// The value Nix App Center sets `option` to in the home or the
    /// system file, if it does.
    pub fn option_value(&self, option: &str, home: bool) -> Option<String> {
        self.kept
            .iter()
            .find(|e| e.is_option(option, home))
            .and_then(|e| {
                let line = e
                    .system_nix
                    .as_deref()
                    .filter(|b| !b.is_empty())
                    .or(e.home_nix.as_deref())?;
                line.trim()
                    .strip_prefix(&format!("{option} = "))?
                    .strip_suffix(';')
                    .map(str::to_string)
            })
    }

    pub fn entry(&self, attr: &str) -> Option<&KeptEntry> {
        self.kept.iter().find(|e| e.package.attr == attr)
    }
}

fn manifest_path() -> PathBuf {
    data_dir().join("kept.json")
}

/// The manifest; empty when missing or unreadable.
pub fn load_manifest() -> Manifest {
    std::fs::read(manifest_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Held from load to commit, so two threads never lose each other's edit.
fn edit_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn save_manifest(m: &Manifest) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(m).map_err(std::io::Error::other)?;
    crate::paths::write_atomic(&manifest_path(), &json)
}

/// Writes the Nix files, then the manifest: a failed write keeps it unchanged.
/// Refuses while kept.json is unreadable, since `m` then lost its apps.
pub(crate) fn commit(m: &Manifest) -> std::io::Result<()> {
    // Unreadable is as unknown as damaged: never replace it.
    let damaged = match std::fs::read(manifest_path()) {
        Ok(b) => serde_json::from_slice::<Manifest>(&b).is_err(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    };
    if damaged {
        return Err(std::io::Error::other(crate::util::n_(
            "The list of your apps (kept.json) is damaged. Fix or remove it, then try again.",
        )));
    }
    let unknown = config_gen::unknown_in_files(&crate::detect_layout(), &load_manifest().kept);
    if !unknown.is_empty() {
        return Err(std::io::Error::other(
            crate::util::n_(
                "The Nix App Center files of your configuration hold apps your app list (kept.json) does not have: {}. Nothing was written, so they are kept. Restore the kept.json they come from, or delete these files to start over.",
            )
            .replace("{}", &unknown.join(", ")),
        ));
    }
    config_gen::sync_config(&m.kept)?;
    save_manifest(m)?;
    mark_pending()
}

/// Marks the configuration as changed since the last apply.
pub(crate) fn mark_pending() -> std::io::Result<()> {
    crate::paths::write_atomic(&pending_path(), b"")
}

fn pending_path() -> PathBuf {
    data_dir().join("apply-pending")
}

/// True when the configuration changed since the last apply.
pub fn apply_pending() -> bool {
    pending_path().exists()
}

/// Forgets the changes once an apply succeeded.
pub fn applied() {
    let _ = std::fs::remove_file(pending_path());
}

/// [`applied`] for an apply started at `start`: changes made since then
/// were not in it.
pub fn applied_since(start: std::time::SystemTime) {
    let newer = std::fs::metadata(pending_path())
        .and_then(|m| m.modified())
        .is_ok_and(|t| t > start);
    if !newer {
        applied();
    }
}

/// Keeps `pkg`; nothing when already kept.
pub fn keep(pkg: &Package) -> std::io::Result<()> {
    keep_allowing(pkg, Allowance::default())
}

/// What the user allowed for an app nixpkgs would otherwise refuse.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Allowance {
    pub unfree: bool,
    pub insecure: bool,
}

/// Records what the user allowed for a kept app; nothing when not kept.
pub fn allow(attr: &str, allow: Allowance) -> std::io::Result<()> {
    if allow == Allowance::default() {
        return Ok(());
    }
    let _edit = edit_lock();
    let mut m = load_manifest();
    let Some(e) = m.kept.iter_mut().find(|e| e.package.attr == attr) else {
        return Ok(());
    };
    if (e.allow_unfree || !allow.unfree) && (e.allow_insecure || !allow.insecure) {
        return Ok(());
    }
    e.allow_unfree |= allow.unfree;
    e.allow_insecure |= allow.insecure;
    commit(&m)
}

/// Keeps `pkg`, allowing it although it is proprietary or insecure.
pub fn keep_allowing(pkg: &Package, allow: Allowance) -> std::io::Result<()> {
    let _edit = edit_lock();
    let mut m = load_manifest();
    match m.kept.iter_mut().find(|e| e.package.attr == pkg.attr) {
        Some(e) => {
            e.allow_unfree |= allow.unfree;
            e.allow_insecure |= allow.insecure;
        }
        None => {
            let everyone = crate::settings::load_settings().install_for_everyone
                && crate::detect_layout().system.is_some();
            m.kept.push(KeptEntry {
                system_wide: everyone,
                allow_unfree: allow.unfree,
                allow_insecure: allow.insecure,
                ..KeptEntry::simple(pkg.clone())
            });
        }
    }
    commit(&m)
}

/// Stops keeping `attr`.
pub fn unkeep(attr: &str) -> std::io::Result<()> {
    let _edit = edit_lock();
    let mut m = load_manifest();
    let before = m.kept.len();
    m.kept.retain(|e| e.package.attr != attr);
    if m.kept.len() != before {
        commit(&m)?;
    }
    Ok(())
}

/// Sets the Nix blocks of `pkg`, kept as written, and keeps it.
pub fn set_blocks(
    pkg: &Package,
    home_nix: Option<String>,
    system_nix: Option<String>,
) -> std::io::Result<()> {
    let plain = config_gen::default_home_block(&crate::detect_layout(), &pkg.attr);
    // No home block next to a system one: not in home.packages.
    let home_nix = match home_nix {
        None if system_nix.is_some() => Some(String::new()),
        h => h.filter(|b| b.trim() != plain),
    };
    let _edit = edit_lock();
    let mut m = load_manifest();
    match m.kept.iter_mut().find(|e| e.package.attr == pkg.attr) {
        Some(e) => {
            e.home_nix = home_nix;
            e.system_nix = system_nix;
        }
        None => m.kept.push(KeptEntry {
            home_nix,
            system_nix,
            ..KeptEntry::simple(pkg.clone())
        }),
    }
    commit(&m)
}

/// Sets `option` to the Nix expression `value`, in the home file for a
/// Home Manager option, else in the system file.
pub fn set_option(option: &str, value: &str, home: bool) -> std::io::Result<()> {
    set_options(&[(option, value)], home)
}

/// `set_option` for each `(option, value)`, in one commit.
pub fn set_options(options: &[(&str, &str)], home: bool) -> std::io::Result<()> {
    let _edit = edit_lock();
    let mut m = load_manifest();
    for (option, value) in options {
        let plain = !option.is_empty()
            && option.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '"' | '<' | '>')
            });
        let value = value.trim().trim_end_matches(';').trim();
        if !plain || value.is_empty() || value.contains("nix-app-center:") {
            return Err(std::io::Error::other(crate::util::n_(
                "This option cannot be set here.",
            )));
        }
        let line = format!("{option} = {value};");
        m.kept.retain(|e| !e.is_option(option, home));
        m.kept.push(KeptEntry {
            option: true,
            home_nix: Some(if home { line.clone() } else { String::new() }),
            system_nix: (!home).then_some(line),
            ..KeptEntry::simple(Package::from_attr(*option))
        });
    }
    commit(&m)
}

/// Imports module `module` of flake `source` (an input name, or the locked
/// reference of a flake added in Preferences): a NixOS module in the system
/// file, a Home Manager one in the home file.
pub fn import_flake_module(source: &str, module: &str, home: bool) -> std::io::Result<()> {
    let plain = |s: &str, extra: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c) || extra.contains(c))
    };
    let flake = if source.contains(':') {
        plain(source, ".:/~").then(|| format!("(builtins.getFlake \"{source}\")"))
    } else {
        plain(source, "").then(|| format!("inputs.{source}"))
    };
    let Some(flake) = flake.filter(|_| plain(module, "")) else {
        return Err(std::io::Error::other(crate::util::n_(
            "This option cannot be set here.",
        )));
    };
    let key = format!("{source}#{module}");
    let set = if home {
        "homeManagerModules"
    } else {
        "nixosModules"
    };
    let line = format!("imports = [ {flake}.{set}.{module} ];");
    let _edit = edit_lock();
    let mut m = load_manifest();
    m.kept.retain(|e| !e.is_option(&key, home));
    m.kept.push(KeptEntry {
        option: true,
        home_nix: Some(if home { line.clone() } else { String::new() }),
        system_nix: (!home).then_some(line),
        ..KeptEntry::simple(Package {
            source: Some(source.to_string()),
            ..Package::from_attr(key)
        })
    });
    commit(&m)
}

/// Makes the system use `cache`, which the caller checked is plain.
pub fn trust_cache(cache: &crate::Cache) -> std::io::Result<()> {
    let quoted = |l: &[String]| {
        l.iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let line = format!(
        "nix.settings.substituters = [ \"{}\" ];\nnix.settings.trusted-public-keys = [ {} ];",
        cache.url,
        quoted(&cache.keys)
    );
    let key = format!("cache:{}", cache.url);
    let _edit = edit_lock();
    let mut m = load_manifest();
    m.kept.retain(|e| !e.is_option(&key, false));
    m.kept.push(KeptEntry {
        option: true,
        home_nix: Some(String::new()),
        system_nix: Some(line),
        ..KeptEntry::simple(Package::from_attr(key))
    });
    commit(&m)
}

/// Stops setting `option` in the home or the system file.
pub fn unset_option(option: &str, home: bool) -> std::io::Result<()> {
    unset_options(&[option], home)
}

/// Stops setting each of `options`, in one commit.
pub fn unset_options(options: &[&str], home: bool) -> std::io::Result<()> {
    let _edit = edit_lock();
    let mut m = load_manifest();
    m.kept
        .retain(|e| !options.iter().any(|o| e.is_option(o, home)));
    commit(&m)
}

/// How a kept app is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallMode {
    Home,
    System,
    /// Through the NixOS module whose `enable` option this is.
    Module(String),
    /// Through a Home Manager module.
    HomeModule(String),
}

impl KeptEntry {
    /// True for the option `name` set in the home (else system) file. A
    /// NixOS and a Home Manager option can share a name.
    fn is_option(&self, name: &str, home: bool) -> bool {
        self.option && self.package.attr == name && self.system_nix.is_none() == home
    }

    /// The mode; `None` when custom blocks say more than a mode.
    pub fn mode(&self) -> Option<InstallMode> {
        match (self.home_nix.as_deref(), self.system_nix.as_deref()) {
            (None, None) if self.system_wide => Some(InstallMode::System),
            (None, None) => Some(InstallMode::Home),
            (Some(""), Some(line)) => enable_option(line).map(InstallMode::Module),
            (Some(line), None) => enable_option(line).map(InstallMode::HomeModule),
            _ => None,
        }
    }
}

/// `X.enable` of a block made of `X.enable = true;` only.
fn enable_option(block: &str) -> Option<String> {
    block
        .trim()
        .strip_suffix(" = true;")
        .filter(|o| o.ends_with(".enable") && !o.contains(char::is_whitespace))
        .map(str::to_string)
}

/// Installs the kept `pkg` another way.
pub fn set_mode(pkg: &Package, mode: &InstallMode) -> std::io::Result<()> {
    edit_entry(pkg, |e| {
        e.system_wide = mode == &InstallMode::System;
        (e.home_nix, e.system_nix) = match mode {
            InstallMode::Module(option) => (Some(String::new()), Some(format!("{option} = true;"))),
            InstallMode::HomeModule(option) => (Some(format!("{option} = true;")), None),
            _ => (None, None),
        };
    })
}

/// Applies `edit` to the entry of `pkg`, keeping it first.
fn edit_entry(pkg: &Package, edit: impl FnOnce(&mut KeptEntry)) -> std::io::Result<()> {
    let _edit = edit_lock();
    let mut m = load_manifest();
    if !m.kept.iter().any(|e| e.package.attr == pkg.attr) {
        m.kept.push(KeptEntry::simple(pkg.clone()));
    }
    if let Some(e) = m.kept.iter_mut().find(|e| e.package.attr == pkg.attr) {
        edit(e);
    }
    commit(&m)
}

/// Keeps `pkg` with build options `flags` switched from their defaults.
pub fn set_flags(pkg: &Package, flags: Vec<(String, bool)>) -> std::io::Result<()> {
    edit_entry(pkg, |e| e.flags = flags)
}

/// Keeps `pkg` with exactly these `extensions`.
pub fn set_extensions(pkg: &Package, extensions: Vec<String>) -> std::io::Result<()> {
    edit_entry(pkg, |e| e.extensions = extensions)
}

/// Keeps `pkg` held at `pin`, or releases it with `None`.
pub fn set_pin(pkg: &Package, pin: Option<Pin>) -> std::io::Result<()> {
    edit_entry(pkg, |e| e.pin = pin)
}

/// A hold at the nixpkgs revision the configuration uses now. Blocking.
///
/// # Errors
/// When the revision is unknown or cannot be fetched.
pub fn pin_current(version: Option<String>) -> std::io::Result<Pin> {
    let rev = crate::updates::pinned_rev().ok_or_else(|| {
        std::io::Error::other(crate::util::n_("The nixpkgs revision in use is unknown."))
    })?;
    pin_at(rev, version)
}

/// A hold at nixpkgs `rev`, downloaded once to hash it. Blocking.
///
/// # Errors
/// When the revision cannot be fetched.
pub fn pin_at(rev: &str, version: Option<String>) -> std::io::Result<Pin> {
    if !crate::versions::is_rev(rev) {
        return Err(std::io::Error::other(crate::util::n_(
            "This is not a nixpkgs revision.",
        )));
    }
    let out = std::process::Command::new("nix-prefetch-url")
        .args(["--unpack", &crate::config_gen::nixpkgs_tarball(rev)])
        .output()?;
    let sha256 = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || sha256.is_empty() {
        return Err(std::io::Error::other(crate::util::last_error_line(
            &out.stderr,
        )));
    }
    Ok(Pin {
        rev: rev.to_string(),
        sha256,
        since: crate::util::now_unix(),
        version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Isolates `XDG_DATA_HOME` (manifest) and `NIX_APP_CENTER_CONFIG_DIR` (generated files)
    /// in a throwaway directory. No test touches the real `~` or `/etc/nixos`.
    fn sandbox(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "nix-app-center-manifest-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // A minimal NixOS layout to write to.
        std::fs::write(base.join("configuration.nix"), "{ imports = [ ]; }").unwrap();
        std::env::set_var("XDG_DATA_HOME", &base);
        std::env::set_var("XDG_CONFIG_HOME", &base);
        std::env::set_var("NIX_APP_CENTER_CONFIG_DIR", &base);
        base
    }

    #[test]
    fn keep_for_everyone_lands_in_the_system_packages() {
        let _g = crate::env_lock();
        let base = sandbox("everyone");
        let settings = crate::settings::Settings {
            install_for_everyone: true,
            ..Default::default()
        };
        crate::settings::save_settings(&settings).unwrap();

        keep(&Package::from_attr("ripgrep")).unwrap();
        let home = std::fs::read_to_string(base.join("nix-app-center-home.nix")).unwrap();
        let system = std::fs::read_to_string(base.join("nix-app-center-system.nix")).unwrap();
        assert!(!home.contains("ripgrep"), "{home}");
        assert!(
            system.contains("environment.systemPackages = with pkgs; [\n    ripgrep\n  ];"),
            "{system}"
        );
    }

    fn cleanup() {
        std::env::remove_var("XDG_DATA_HOME");
        std::env::remove_var("NIX_APP_CENTER_CONFIG_DIR");
    }

    #[test]
    fn an_unreadable_manifest_is_never_overwritten() {
        let _g = crate::env_lock();
        sandbox("unreadable");
        std::fs::create_dir_all(manifest_path()).unwrap();
        assert!(keep(&Package::from_attr("hello")).is_err());
        assert!(manifest_path().is_dir(), "kept.json must stay as it is");
        cleanup();
    }

    #[test]
    fn a_damaged_manifest_is_never_overwritten() {
        let _g = crate::env_lock();
        let base = sandbox("damaged");
        let path = base.join("nix-app-center/kept.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ broken").unwrap();
        assert!(keep(&Package::from_attr("vlc")).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ broken");
        assert!(!base.join("nix-app-center-system.nix").exists());
        cleanup();
    }

    #[test]
    fn options_are_set_and_unset() {
        let _g = crate::env_lock();
        let base = sandbox("option");
        set_option("services.printing.enable", "true", false).unwrap();
        let m = load_manifest();
        assert_eq!(
            m.option_value("services.printing.enable", false).as_deref(),
            Some("true")
        );
        assert!(m.option_value("services.printing.enable", true).is_none());
        assert!(m.packages().is_empty());
        let system = std::fs::read_to_string(base.join("nix-app-center-system.nix")).unwrap();
        assert!(system.contains("services.printing.enable = true;"));
        assert!(set_option("x; y = 1", "true", false).is_err());
        set_option("services.printing.enable", "false", true).unwrap();
        unset_option("services.printing.enable", false).unwrap();
        let m = load_manifest();
        assert_eq!(m.kept.len(), 1, "the home option stays");
        assert!(m.option_value("services.printing.enable", true).is_some());
        cleanup();
    }

    #[test]
    fn trusted_caches_merge_in_the_system_file() {
        let _g = crate::env_lock();
        let base = sandbox("caches");
        for url in ["https://a.cachix.org", "https://b.cachix.org"] {
            let keys = vec![format!("{url}-1:k=")];
            trust_cache(&crate::Cache {
                url: url.into(),
                keys,
            })
            .unwrap();
        }
        let system = std::fs::read_to_string(base.join("nix-app-center-system.nix")).unwrap();
        assert_eq!(system.matches("nix.settings.substituters = [").count(), 2);
        assert!(system.contains("trusted-public-keys = [ \"https://b.cachix.org-1:k=\" ];"));
        assert!(load_manifest().packages().is_empty());
        cleanup();
    }

    #[test]
    fn flake_modules_are_imported_in_the_right_file() {
        let _g = crate::env_lock();
        let base = sandbox("flake-module");
        import_flake_module("nix-gaming", "platformOptimizations", false).unwrap();
        import_flake_module("github:a/b/c", "theme", true).unwrap();
        let system = std::fs::read_to_string(base.join("nix-app-center-system.nix")).unwrap();
        assert!(
            system.contains("imports = [ inputs.nix-gaming.nixosModules.platformOptimizations ];")
        );
        assert!(system.contains("inputs ? { }"));
        let home = std::fs::read_to_string(base.join("nix-app-center-home.nix")).unwrap();
        assert!(home.contains("(builtins.getFlake \"github:a/b/c\").homeManagerModules.theme"));
        assert!(import_flake_module("x\"; y", "m", false).is_err());
        cleanup();
    }

    #[test]
    fn the_install_mode_can_change() {
        let _g = crate::env_lock();
        sandbox("mode");
        let pkg = Package::from_attr("steam");
        let mode = || load_manifest().kept[0].mode();
        keep(&pkg).unwrap();
        assert_eq!(mode(), Some(InstallMode::Home));
        let module = InstallMode::Module("programs.steam.enable".into());
        set_mode(&pkg, &module).unwrap();
        assert_eq!(mode(), Some(module));
        let home = InstallMode::HomeModule("programs.steam.enable".into());
        set_mode(&pkg, &home).unwrap();
        assert_eq!(mode(), Some(home));
        set_mode(&pkg, &InstallMode::System).unwrap();
        assert_eq!(mode(), Some(InstallMode::System));
        set_blocks(
            &pkg,
            None,
            Some("services.x.enable = true;\nfoo = 1;".into()),
        )
        .unwrap();
        assert_eq!(mode(), None);
        cleanup();
    }

    #[test]
    fn keep_then_unkeep_updates_generated_file() {
        let _g = crate::env_lock();
        let base = sandbox("keep");

        assert!(!apply_pending());
        keep(&Package::from_attr("ripgrep")).unwrap();
        assert!(apply_pending());
        let start = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        applied_since(start);
        assert!(
            apply_pending(),
            "a change made during the apply stays pending"
        );
        applied();
        assert!(!apply_pending());
        let after_keep = std::fs::read_to_string(base.join("nix-app-center-home.nix")).unwrap();
        assert!(after_keep.contains("ripgrep"));

        unkeep("ripgrep").unwrap();
        let after_unkeep = std::fs::read_to_string(base.join("nix-app-center-home.nix")).unwrap();
        assert!(!after_unkeep.contains("ripgrep"));

        cleanup();
    }

    #[test]
    fn the_default_block_stays_a_plain_entry() {
        let _g = crate::env_lock();
        sandbox("default-block");
        let pkg = Package::from_attr("hello");
        let plain = config_gen::default_home_block(&crate::detect_layout(), "hello");
        set_blocks(
            &pkg,
            Some(plain),
            Some("networking.hostName = \"x\";".into()),
        )
        .unwrap();
        let e = load_manifest().entry("hello").cloned().unwrap();
        assert!(e.home_nix.is_none(), "{:?}", e.home_nix);
        assert!(e.system_nix.is_some());
        cleanup();
    }

    #[test]
    fn files_from_another_manifest_are_never_overwritten() {
        let _g = crate::env_lock();
        let base = sandbox("lost-manifest");
        keep(&Package::from_attr("firefox")).unwrap();
        // The manifest goes missing, the files stay.
        std::fs::remove_file(manifest_path()).unwrap();
        let home = base.join("nix-app-center-home.nix");
        let before = std::fs::read_to_string(&home).unwrap();
        let err = keep(&Package::from_attr("hello")).unwrap_err();
        assert!(err.to_string().contains("firefox"), "{err}");
        assert_eq!(std::fs::read_to_string(&home).unwrap(), before);
        // The same manifest writes again.
        unkeep("hello").unwrap();
        cleanup();
    }

    #[test]
    fn an_empty_home_block_leaves_home_packages() {
        let _g = crate::env_lock();
        sandbox("empty-home");
        let pkg = Package::from_attr("hello");
        set_blocks(&pkg, None, Some("networking.hostName = \"x\";".into())).unwrap();
        let e = load_manifest().entry("hello").cloned().unwrap();
        assert_eq!(e.home_nix.as_deref(), Some(""));
        cleanup();
    }

    #[test]
    fn set_blocks_promotes_the_app_into_a_region() {
        let _g = crate::env_lock();
        let base = sandbox("blocks");
        let pkg = Package::from_attr("quickshare");

        keep(&pkg).unwrap();
        set_blocks(
            &pkg,
            Some("services.quickshare.enable = true;".into()),
            Some("networking.firewall.allowedTCPPorts = [ 8080 ];".into()),
        )
        .unwrap();

        let home = std::fs::read_to_string(base.join("nix-app-center-home.nix")).unwrap();
        let system = std::fs::read_to_string(base.join("nix-app-center-system.nix")).unwrap();
        assert!(home.contains("# nix-app-center:begin quickshare"));
        assert!(home.contains("services.quickshare.enable = true;"));
        assert!(system.contains("networking.firewall.allowedTCPPorts = [ 8080 ];"));

        assert!(load_manifest().entry("quickshare").unwrap().is_promoted());
        cleanup();
    }

    #[test]
    fn the_written_line_matches_what_keeping_writes() {
        let _g = crate::env_lock();
        let base = sandbox("written");
        let pkg = Package::from_attr("hello");
        let (file, line) = crate::written_line(&pkg).unwrap();
        assert_eq!(file, "nix-app-center-home.nix");
        assert!(line.ends_with("= with pkgs; [ hello ];"), "{line}");
        keep(&pkg).unwrap();
        let home = std::fs::read_to_string(base.join(file)).unwrap();
        assert!(home.contains("  hello\n"), "{home}");
        cleanup();
    }

    #[test]
    fn old_flat_manifest_is_read_without_loss() {
        // Old format: bare packages.
        let _g = crate::env_lock();
        let base = sandbox("migration");
        let data = base.join("nix-app-center");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(
            data.join("kept.json"),
            r#"{"kept":[{"attr":"firefox","name":"Firefox","version":"1","description":"d"}]}"#,
        )
        .unwrap();

        let m = load_manifest();
        assert_eq!(m.kept.len(), 1);
        assert_eq!(m.kept[0].package.attr, "firefox");
        assert!(!m.kept[0].is_promoted());
        cleanup();
    }
}
