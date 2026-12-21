//! Writes the Nix App Center files from the manifest and applies the
//! configuration. Plain apps go in one package list; apps with their own
//! Nix block go in marked regions, one per app.

use crate::config_layout::{current_user, detect, Layout, LayoutKind};
use crate::manifest::KeptEntry;
use std::process::Command;

/// How the user file is written, from the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HomeShape {
    /// A home-manager module (standalone home-manager).
    HomeManager,
    /// A NixOS module wrapping home-manager options in `home-manager.users.<user>`.
    NixosHm(String),
    /// A NixOS module without Home Manager: `users.users.<user>.packages`.
    NixosUser(String),
}

impl HomeShape {
    pub(crate) fn of(layout: &Layout) -> Self {
        let nixos = matches!(
            layout.kind,
            LayoutKind::NixosFlake { .. } | LayoutKind::NixosLegacy { .. }
        );
        match (nixos, &layout.hm_user) {
            (true, Some(user)) => Self::NixosHm(user.clone()),
            (true, None) => Self::NixosUser(current_user()),
            (false, _) => Self::HomeManager,
        }
    }

    fn packages_option(&self) -> String {
        match self {
            Self::NixosUser(user) => format!("users.users.\"{user}\".packages"),
            _ => "home.packages".to_string(),
        }
    }
}

/// What Nix App Center writes for `pkg`, as (file name, list): its entry
/// when kept, else the one keeping it would add. `None` for an app with its
/// own Nix blocks, or without a configuration to write to.
pub fn written_line(pkg: &crate::Package) -> Option<(String, String)> {
    let layout = detect();
    let entry = crate::load_manifest()
        .entry(&pkg.attr)
        .cloned()
        .unwrap_or_else(|| KeptEntry {
            system_wide: crate::settings::load_settings().install_for_everyone
                && layout.system.is_some(),
            ..KeptEntry::simple(pkg.clone())
        });
    if entry.is_promoted() {
        return None;
    }
    let (target, option) = if entry.system_wide {
        (
            layout.system.as_ref()?,
            "environment.systemPackages".to_string(),
        )
    } else {
        (
            layout.home.as_ref()?,
            HomeShape::of(&layout).packages_option(),
        )
    };
    let file = target
        .nix_app_center_file
        .file_name()?
        .to_string_lossy()
        .into_owned();
    Some((
        file,
        format!("{option} = with pkgs; [ {} ];", package_expr(&entry)?),
    ))
}

/// The block equivalent to a plain entry, to start editing from.
pub fn default_home_block(layout: &Layout, attr: &str) -> String {
    default_block(&HomeShape::of(layout), attr)
}

/// Tarball of nixpkgs at `rev`.
pub(crate) fn nixpkgs_tarball(rev: &str) -> String {
    format!("https://github.com/NixOS/nixpkgs/archive/{rev}.tar.gz")
}

/// The nixpkgs an entry is built from when it is not `pkgs`: a held
/// revision, or one that allows what the user allowed for this app.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Source<'a> {
    rev: Option<&'a str>,
    sha256: &'a str,
    unfree: bool,
    insecure: bool,
}

impl Source<'_> {
    /// Name of the binding, shared by every app built from it.
    fn binding(&self) -> String {
        let mut name = String::from("nixpkgs");
        if let Some(rev) = self.rev {
            name.push('-');
            name.push_str(rev.get(..12).unwrap_or(rev));
        }
        if self.unfree {
            name.push_str("-unfree");
        }
        if self.insecure {
            name.push_str("-insecure");
        }
        name
    }

    fn render(&self) -> String {
        let src = match self.rev {
            Some(rev) => format!(
                "(builtins.fetchTarball {{\n    url = \"{}\";\n    sha256 = \"{}\";\n  }})",
                nixpkgs_tarball(rev),
                self.sha256
            ),
            None => "pkgs.path".to_string(),
        };
        let mut allow = Vec::new();
        if self.unfree {
            allow.push("allowUnfree = true;");
        }
        if self.insecure {
            allow.push("allowInsecurePredicate = _: true;");
        }
        let extra = if allow.is_empty() {
            String::new()
        } else {
            format!(" // {{ {} }}", allow.join(" "))
        };
        format!(
            "  {} = import {src} {{\n    config = lib.filterAttrs (_: v: v != null) pkgs.config{extra};\n    system = pkgs.stdenv.hostPlatform.system;\n  }};\n",
            self.binding()
        )
    }
}

/// Where `e` is built from, `None` for `pkgs` itself.
fn source(e: &KeptEntry) -> Option<Source<'_>> {
    let pin = valid_pin(e);
    let s = Source {
        rev: pin.map(|p| p.rev.as_str()),
        sha256: pin.map_or("", |p| p.sha256.as_str()),
        unfree: e.allow_unfree,
        insecure: e.allow_insecure,
    };
    (s.rev.is_some() || s.unfree || s.insecure).then_some(s)
}

/// The Nix expression of an entry: its attr, from the held revision when
/// pinned, with its build options and extensions. `None` when its names are
/// not plain identifiers, since they come from other flakes and end up run
/// as root.
fn package_expr(e: &KeptEntry) -> Option<String> {
    let attr = &e.package.attr;
    let ident = |s: &str, dots: bool| {
        !s.is_empty()
            && !s.starts_with(['.', '-'])
            && s.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\'') || (dots && c == '.')
            })
    };
    if !ident(attr, true) {
        return None;
    }
    if let Some(input) = &e.package.source {
        if attr.contains('.') {
            return None;
        }
        // A flake added in Preferences, no input: its locked reference.
        if input.contains(':') {
            let locked = ["github:", "gitlab:", "sourcehut:"]
                .iter()
                .any(|p| input.starts_with(p))
                && input
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.:/~".contains(c));
            return locked.then(|| {
                format!(
                    "(builtins.getFlake \"{input}\").packages.${{pkgs.stdenv.hostPlatform.system}}.{attr}"
                )
            });
        }
        if !ident(input, false) {
            return None;
        }
        return Some(format!(
            "inputs.{input}.packages.${{pkgs.stdenv.hostPlatform.system}}.{attr}"
        ));
    }
    let src = source(e);
    if src.is_none() && e.flags.is_empty() && e.extensions.is_empty() {
        return Some(attr.clone());
    }
    let pkgs = src.map_or_else(|| "pkgs".to_string(), |s| s.binding());
    let app = crate::build_flags::with_flags(&format!("{pkgs}.{attr}"), &e.flags);
    Some(crate::extensions::with_extensions(
        &pkgs,
        attr,
        app,
        &e.extensions,
    ))
}

/// The entry's hold, when its revision and hash are safe to write as Nix.
fn valid_pin(e: &KeptEntry) -> Option<&crate::manifest::Pin> {
    e.pin.as_ref().filter(|p| {
        crate::versions::is_rev(&p.rev)
            && !p.sha256.is_empty()
            && p.sha256.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// `let` bindings importing each nixpkgs the entries need once.
fn source_bindings<'a>(entries: impl Iterator<Item = &'a KeptEntry>) -> String {
    let mut sources: Vec<Source> = entries.filter_map(source).collect();
    sources.sort();
    sources.dedup();
    if sources.is_empty() {
        return String::new();
    }
    let mut out = String::from("let\n");
    for s in sources {
        out.push_str(&s.render());
    }
    out.push_str("in\n");
    out
}

/// Entries kept through a module whose package must come from a nixpkgs
/// that allows it, by their own block of `scope`.
fn overlaid(
    kept: &[KeptEntry],
    scope: fn(&KeptEntry) -> Option<&String>,
) -> impl Iterator<Item = &KeptEntry> {
    kept.iter().filter(move |e| {
        (e.allow_unfree || e.allow_insecure)
            && !e.package.attr.contains('.')
            && e.package.source.is_none()
            && scope(e).is_some_and(|b| !b.trim().is_empty())
    })
}

/// An overlay giving modules the allowed package: they read `pkgs.X`.
fn overlay(entries: Vec<&KeptEntry>) -> String {
    let mut items: Vec<String> = entries
        .iter()
        .filter_map(|e| {
            let s = source(e)?;
            package_expr(&KeptEntry::simple(e.package.clone()))?;
            Some(format!(
                "{} = {}.{};",
                e.package.attr,
                s.binding(),
                e.package.attr
            ))
        })
        .collect();
    if items.is_empty() {
        return String::new();
    }
    items.sort();
    items.dedup();
    format!(
        "nixpkgs.overlays = [\n  (final: prev: {{\n{}\n  }})\n];\n",
        indent(&items.join("\n"), 4)
    )
}

/// True for a plain entry of the user scope.
fn in_home_list(e: &KeptEntry) -> bool {
    e.home_nix.is_none() && !e.system_wide
}

/// `<option> = with pkgs; [ … ];` over `entries`, sorted.
fn package_list<'a>(option: &str, entries: impl Iterator<Item = &'a KeptEntry>) -> String {
    let mut items: Vec<String> = entries.filter_map(package_expr).collect();
    items.sort_unstable();
    items.dedup();
    if items.is_empty() {
        return format!("{option} = with pkgs; [ ];\n");
    }
    let mut out = format!("{option} = with pkgs; [\n");
    for item in items {
        out.push_str(&format!("  {item}\n"));
    }
    out.push_str("];\n");
    out
}

fn default_block(shape: &HomeShape, attr: &str) -> String {
    format!("{} = [ pkgs.{attr} ];", shape.packages_option())
}

fn header(warn: &str) -> String {
    format!("# {warn}\n# Generated by Nix App Center, do not edit by hand.\n")
}

/// `file` with a line after its header listing the entries it holds, so a
/// later write can tell it came from another manifest.
fn stamped(file: String, kept: &[KeptEntry]) -> String {
    let mut attrs: Vec<&str> = kept
        .iter()
        .map(|e| e.package.attr.as_str())
        .filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_graphic()))
        .filter(|a| file.contains(a))
        .collect();
    attrs.sort_unstable();
    attrs.dedup();
    let split = file.match_indices('\n').nth(1).map_or(0, |(i, _)| i + 1);
    format!(
        "{}{KEPT_STAMP}{}\n{}",
        &file[..split],
        attrs.join(" "),
        &file[split..]
    )
}

const KEPT_STAMP: &str = "# nix-app-center:kept ";

/// Entries the existing files of `layout` hold but `kept` lacks: the files
/// were written from another manifest, which rewriting them would lose.
pub(crate) fn unknown_in_files(layout: &Layout, kept: &[KeptEntry]) -> Vec<String> {
    let known = |a: &str| kept.iter().any(|e| e.package.attr == a);
    let mut out: Vec<String> = Vec::new();
    for scope in [&layout.home, &layout.system].into_iter().flatten() {
        let Ok(text) = std::fs::read_to_string(&scope.nix_app_center_file) else {
            continue;
        };
        match text.lines().find_map(|l| l.strip_prefix(KEPT_STAMP)) {
            Some(stamp) => out.extend(
                stamp
                    .split_whitespace()
                    .filter(|a| !known(a))
                    .map(str::to_string),
            ),
            // Written before the stamp: only an empty manifest is suspect.
            None if kept.is_empty()
                && (text.contains("nix-app-center:begin ") || text.contains("with pkgs; [\n")) =>
            {
                out.push(scope.nix_app_center_file.display().to_string());
            }
            None => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Start marker of an app region.
fn begin(attr: &str) -> String {
    format!("# nix-app-center:begin {attr}")
}

fn end(attr: &str) -> String {
    format!("# nix-app-center:end {attr}")
}

/// Indents every non-empty line by `n` spaces.
fn indent(body: &str, n: usize) -> String {
    let pad = " ".repeat(n);
    body.lines()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// An app block as a standalone module, so blocks defining the same
/// option merge instead of clashing.
fn module_region(attr: &str, block: &str) -> String {
    format!(
        "{}\n({{ pkgs, lib, config, ... }}: {{\n{}\n}})\n{}",
        begin(attr),
        indent(block.trim_end(), 2),
        end(attr)
    )
}

/// The `imports` list of app regions; empty without any.
fn imports_list(regions: &[String]) -> String {
    if regions.is_empty() {
        return String::new();
    }
    let mut out = String::from("imports = [\n");
    for r in regions {
        out.push_str(&indent(r, 2));
        out.push('\n');
    }
    out.push_str("];\n");
    out
}

/// The app regions of a scope, sorted.
fn regions(kept: &[KeptEntry], scope: fn(&KeptEntry) -> Option<&String>) -> Vec<String> {
    // An empty block means nothing in this scope. A line break in a
    // name would end its marker comment and run as Nix.
    let mut promues: Vec<&KeptEntry> = kept
        .iter()
        .filter(|e| scope(e).is_some_and(|b| !b.trim().is_empty()))
        .filter(|e| !e.package.attr.chars().any(char::is_control))
        .collect();
    promues.sort_by(|a, b| a.package.attr.cmp(&b.package.attr));
    promues
        .iter()
        .map(|e| module_region(&e.package.attr, scope(e).map(String::as_str).unwrap_or("")))
        .collect()
}

/// User scope body: app regions, then the plain package list.
fn home_body(kept: &[KeptEntry], packages: &str) -> String {
    let mut out = imports_list(&regions(kept, |e| e.home_nix.as_ref()));
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&package_list(
        packages,
        kept.iter().filter(|e| in_home_list(e)),
    ));
    out
}

/// System scope body: the settings file when `settings`, app regions, then
/// the apps for every user.
fn system_body(kept: &[KeptEntry], settings: bool) -> String {
    let mut imports = regions(kept, |e| e.system_nix.as_ref());
    if settings {
        imports.insert(0, format!("./{}", crate::system_settings::SETTINGS_FILE));
    }
    let mut out = imports_list(&imports);
    if kept.iter().any(|e| e.system_wide) {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&package_list(
            "environment.systemPackages",
            kept.iter().filter(|e| e.system_wide),
        ));
    }
    out
}

/// The module's arguments; `inputs` only when an app comes from another
/// flake, with a default so configurations without it still evaluate.
fn module_args(kept: &[KeptEntry]) -> String {
    if kept.iter().any(|e| {
        e.package
            .source
            .as_deref()
            .is_some_and(|s| !s.contains(':'))
    }) {
        "{ pkgs, lib, config, inputs ? { }, ... }:\n".into()
    } else {
        "{ pkgs, lib, config, ... }:\n".into()
    }
}

/// `nix-app-center-home.nix`, shaped by the layout: a Home Manager module,
/// or a NixOS module using `home-manager.users` or `users.users`.
pub(crate) fn render_home(kept: &[KeptEntry], shape: &HomeShape) -> String {
    let mut body = home_body(kept, &shape.packages_option());
    let modules: Vec<&KeptEntry> = overlaid(kept, |e| e.home_nix.as_ref()).collect();
    let overlay = overlay(modules.clone());
    let mut out = header("User scope.");
    out.push_str(&module_args(kept));
    out.push_str(&source_bindings(
        kept.iter().filter(|e| in_home_list(e)).chain(modules),
    ));
    out.push_str("{\n");
    match shape {
        HomeShape::NixosHm(user) => {
            out.push_str(&format!("  home-manager.users.{user} = {{\n"));
            out.push_str(&indent(&body, 4));
            out.push_str("\n  };\n");
            // Home Manager modules read the system's pkgs, or their own
            // when useGlobalPkgs is off.
            if !overlay.is_empty() {
                out.push_str(&indent(&overlay, 2));
                out.push_str(&indent(
                    &overlay.replacen(
                        "nixpkgs.overlays = [",
                        &format!(
                            "home-manager.users.{user}.nixpkgs.overlays = lib.mkIf (!config.home-manager.useGlobalPkgs) ["
                        ),
                        1,
                    ),
                    2,
                ));
                out.push('\n');
            }
        }
        HomeShape::HomeManager | HomeShape::NixosUser(_) => {
            if !overlay.is_empty() {
                body.push('\n');
                body.push_str(&overlay);
            }
            out.push_str(&indent(&body, 2));
            out.push('\n');
        }
    }
    out.push_str("}\n");
    stamped(out, kept)
}

/// `nix-app-center-system.nix`, written even when empty since it is imported.
/// It imports the system settings file when `settings`, so that file needs
/// no line of its own in the user's files.
pub(crate) fn render_system(kept: &[KeptEntry], settings: bool) -> String {
    let mut body = system_body(kept, settings);
    let modules: Vec<&KeptEntry> = overlaid(kept, |e| e.system_nix.as_ref()).collect();
    let overlay = overlay(modules.clone());
    if !overlay.is_empty() {
        body.push('\n');
        body.push_str(&overlay);
    }
    let mut out = header("System scope (NixOS).");
    out.push_str(&module_args(kept));
    out.push_str(&source_bindings(
        kept.iter().filter(|e| e.system_wide).chain(modules),
    ));
    out.push_str("{\n");
    if !body.trim().is_empty() {
        out.push_str(&indent(body.trim_end(), 2));
        out.push('\n');
    }
    out.push_str("}\n");
    stamped(out, kept)
}

/// Writes the Nix App Center files for the detected layout; nothing when
/// the layout is unknown.
pub(crate) fn sync_config(kept: &[KeptEntry]) -> std::io::Result<()> {
    sync_to(&detect(), kept)
}

pub(crate) fn sync_to(layout: &Layout, kept: &[KeptEntry]) -> std::io::Result<()> {
    let mut files = Vec::new();
    if let Some(home) = &layout.home {
        files.push((
            home.nix_app_center_file.clone(),
            render_home(kept, &HomeShape::of(layout)).into_bytes(),
        ));
    }
    if let Some(system) = &layout.system {
        let settings = crate::system_settings::settings_file(layout).is_some_and(|f| f.exists());
        files.push((
            system.nix_app_center_file.clone(),
            render_system(kept, settings).into_bytes(),
        ));
    }
    // Skip unchanged files: no needless password prompt.
    files.retain(|(path, body)| std::fs::read(path).ok().as_ref() != Some(body));
    crate::paths::write_files(&files)?;
    for (path, _) in &files {
        crate::paths::track_in_git(path);
    }
    Ok(())
}

/// Result of applying the configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// Finished, with its last output line.
    Done(String),
    /// Started in a terminal.
    Launched,
    /// Needs a terminal and none exists; carries the command to copy.
    NoTerminal(Vec<String>),
    /// Unknown layout: nothing applied.
    UnknownLayout,
    /// The user saw the changes and kept the running system.
    Cancelled,
}

/// Applies the configuration with the layout's command.
pub fn apply_config() -> std::io::Result<ApplyOutcome> {
    let layout = detect();
    if !layout.is_usable() {
        return Ok(ApplyOutcome::UnknownLayout);
    }
    run_apply(&layout.apply)
}

/// The apply command of the detected layout, `None` when it is unknown.
pub fn apply_argv() -> Option<Vec<String>> {
    let layout = detect();
    layout.is_usable().then_some(layout.apply)
}

/// `argv` asking nixos-rebuild for progress events, also inside a script.
fn with_progress_log(argv: Vec<String>) -> Vec<String> {
    let flags = ["--log-format", "internal-json"];
    let mut out = Vec::with_capacity(argv.len() + 2);
    for arg in argv {
        if arg == "nixos-rebuild" || arg.ends_with("/nixos-rebuild") {
            out.push(arg);
            out.extend(flags.map(String::from));
        } else {
            out.push(arg.replace(
                "nixos-rebuild ",
                "nixos-rebuild --log-format internal-json ",
            ));
        }
    }
    out
}

/// Runs `steps` in order and passes progress and log lines to `on_event`;
/// stops at the first failure. A `sudo` step asks for rights through pkexec.
/// Switching a flake builds as the user (their git access, files they own)
/// and only activates as root. Blocking.
pub fn run_streaming(
    steps: &[Vec<String>],
    on_event: impl Fn(crate::progress::StreamEvent) + Send + Sync + 'static,
) -> std::io::Result<ApplyOutcome> {
    run_reviewed(steps, on_event, |_| true)
}

/// [`run_streaming`], showing `review` what changes once it is built: it
/// activates only when `review` returns true. Blocking.
pub fn run_reviewed(
    steps: &[Vec<String>],
    on_event: impl Fn(crate::progress::StreamEvent) + Send + Sync + 'static,
    review: impl Fn(crate::changes::ChangeSet) -> bool + Send + Sync + 'static,
) -> std::io::Result<ApplyOutcome> {
    if steps.iter().all(Vec::is_empty) {
        return Ok(ApplyOutcome::UnknownLayout);
    }
    STOP.store(false, std::sync::atomic::Ordering::SeqCst);
    let shared = Shared {
        last: std::sync::Arc::new(std::sync::Mutex::new(String::new())),
        tracker: std::sync::Arc::new(std::sync::Mutex::new(crate::progress::Tracker::default())),
        on_event: std::sync::Arc::new(on_event),
        review: std::sync::Arc::new(review),
    };
    let mut outcome = Ok(ApplyOutcome::UnknownLayout);
    for step in steps.iter().filter(|s| !s.is_empty()) {
        outcome = if let Some((build, action, upgrade)) = split_rebuild(step) {
            rebuild_reviewed(step, &build, &action, upgrade, &shared)
        } else if let Some(build) = split_home_switch(step) {
            build_then_activate_home(&build, &shared)
        } else {
            run_step(step, &shared)
        };
        if !matches!(outcome, Ok(ApplyOutcome::Done(_))) {
            break;
        }
    }
    outcome
}

/// What every step of a run shares.
struct Shared<F> {
    last: std::sync::Arc<std::sync::Mutex<String>>,
    tracker: std::sync::Arc<std::sync::Mutex<crate::progress::Tracker>>,
    on_event: std::sync::Arc<F>,
    review: std::sync::Arc<dyn Fn(crate::changes::ChangeSet) -> bool + Send + Sync>,
}

/// For `home-manager switch …`: the same command building only.
fn split_home_switch(step: &[String]) -> Option<Vec<String>> {
    let first = step.first()?;
    if first != "home-manager" && !first.ends_with("/home-manager") {
        return None;
    }
    let i = step.iter().position(|a| a == "switch")?;
    let mut build = step.to_vec();
    build[i] = "build".into();
    Some(build)
}

/// A build folder whose `./result` keeps the build from the garbage
/// collector until it is dropped.
struct BuildRoot(std::path::PathBuf);

impl Drop for BuildRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds `build` as the user in a fresh folder: the store path of
/// `./result`, checked to be a plain one, and its folder.
fn build_result<F: Fn(crate::progress::StreamEvent) + Send + Sync + 'static>(
    build: &[String],
    shared: &Shared<F>,
) -> std::io::Result<Result<(String, BuildRoot), ApplyOutcome>> {
    use std::os::unix::fs::DirBuilderExt;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let dir = std::env::temp_dir().join(format!(
        "nix-app-center-build-{}-{nanos}",
        std::process::id()
    ));
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let root = BuildRoot(dir);
    let built = run_in(build, &root.0, shared);
    let out = std::fs::canonicalize(root.0.join("result"));
    match built {
        Ok(ApplyOutcome::Done(_)) => {}
        Ok(other) => return Ok(Err(other)),
        Err(e) => return Err(e),
    }
    let out = out?.to_string_lossy().to_string();
    if !crate::paths::is_plain_store_path(&out) {
        return Err(std::io::Error::other(crate::util::n_(
            "The build gave an unexpected result.",
        )));
    }
    Ok(Ok((out, root)))
}

/// True unless the user saw what `new` changes over `old` and declined.
fn reviewed<F>(shared: &Shared<F>, old: &std::path::Path, new: &str, system: bool) -> bool {
    match crate::changes::review(old, std::path::Path::new(new), system) {
        Some(r) => (shared.review)(r),
        None => true,
    }
}

/// The current Home Manager generation, where it keeps it.
fn home_profile() -> Option<std::path::PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::util::home().join(".local/state"));
    let user = std::env::var("USER").unwrap_or_default();
    [
        state.join("nix/profiles/home-manager"),
        std::path::PathBuf::from(format!(
            "/nix/var/nix/profiles/per-user/{user}/home-manager"
        )),
    ]
    .into_iter()
    .find(|p| p.exists())
}

/// Builds the home as the user, shows the changes, then activates it.
fn build_then_activate_home<F: Fn(crate::progress::StreamEvent) + Send + Sync + 'static>(
    build: &[String],
    shared: &Shared<F>,
) -> std::io::Result<ApplyOutcome> {
    let (out, _root) = match build_result(build, shared)? {
        Ok(built) => built,
        Err(outcome) => return Ok(outcome),
    };
    if let Some(old) = home_profile() {
        if !reviewed(shared, &old, &out, false) {
            return Ok(ApplyOutcome::Cancelled);
        }
    }
    run_step(&[format!("{out}/activate")], shared)
}

/// For `sudo nixos-rebuild <switch|boot|test> --flake …`: the same command
/// building as the user, and the action to activate.
fn split_rebuild(step: &[String]) -> Option<(Vec<String>, String, bool)> {
    let (sudo, rest) = step.split_first()?;
    let is_rebuild = rest
        .first()
        .is_some_and(|b| b == "nixos-rebuild" || b.ends_with("/nixos-rebuild"));
    if sudo != "sudo" || !is_rebuild {
        return None;
    }
    let i = rest
        .iter()
        .position(|a| matches!(a.as_str(), "switch" | "boot" | "test"))?;
    let mut build = rest.to_vec();
    let action = std::mem::replace(&mut build[i], "build".into());
    let upgrade = build.iter().any(|a| a == "--upgrade");
    build.retain(|a| a != "--upgrade");
    Some((build, action, upgrade))
}

/// `step`, a nixos-rebuild as root, built first as the user to show its
/// changes. Channels update first and roll back when the user cancels.
fn rebuild_reviewed<F: Fn(crate::progress::StreamEvent) + Send + Sync + 'static>(
    step: &[String],
    build: &[String],
    action: &str,
    upgrade: bool,
    shared: &Shared<F>,
) -> std::io::Result<ApplyOutcome> {
    let channels =
        |what: &str| -> Vec<String> { ["sudo", "nix-channel", what].map(String::from).to_vec() };
    if upgrade {
        match run_step(&channels("--update"), shared)? {
            ApplyOutcome::Done(_) => {}
            other => return Ok(other),
        }
    }
    let outcome = match build_result(build, shared) {
        Ok(Ok((out, _root))) => activate(&out, action, shared),
        Ok(Err(outcome)) => Ok(outcome),
        // Some files of the configuration only root reads.
        Err(e) if e.to_string().contains("Permission denied") => {
            (shared.on_event)(crate::progress::StreamEvent::Line(
                crate::util::n_("Building as administrator: the changes cannot be shown first.")
                    .into(),
            ));
            let mut step = step.to_vec();
            step.retain(|a| a != "--upgrade");
            run_step(&step, shared)
        }
        Err(e) => Err(e),
    };
    if upgrade && matches!(outcome, Ok(ApplyOutcome::Cancelled)) {
        run_step(&channels("--rollback"), shared)?;
        return Ok(ApplyOutcome::Cancelled);
    }
    outcome
}

/// Shows what the built system `out` changes, then activates it as root.
fn activate<F: Fn(crate::progress::StreamEvent) + Send + Sync + 'static>(
    out: &str,
    action: &str,
    shared: &Shared<F>,
) -> std::io::Result<ApplyOutcome> {
    if !reviewed(
        shared,
        std::path::Path::new("/run/current-system"),
        out,
        true,
    ) {
        return Ok(ApplyOutcome::Cancelled);
    }
    let profile = if action == "test" {
        String::new()
    } else {
        format!("nix-env -p /nix/var/nix/profiles/system --set {out} && ")
    };
    let activate = vec![
        "sudo".to_string(),
        "sh".into(),
        "-c".into(),
        format!("{profile}{out}/bin/switch-to-configuration {action}"),
    ];
    run_step(&activate, shared)
}

/// Set by [`stop_running`]: the run ends at the next safe point.
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The process group of the user's own command running now.
static CHILD: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);

/// Stops the run like Ctrl+C: the user's own command is interrupted now; a
/// command running as root, such as activating, ends first, then nothing
/// else runs. True when something was interrupted now.
pub fn stop_running() -> bool {
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
    let child = *CHILD.lock().unwrap_or_else(|e| e.into_inner());
    child.is_some_and(|pid| {
        Command::new("kill")
            .args(["-INT", "--", &format!("-{pid}")])
            .status()
            .is_ok_and(|s| s.success())
    })
}

fn stopped() -> bool {
    STOP.load(std::sync::atomic::Ordering::SeqCst)
}

fn run_step<F: Fn(crate::progress::StreamEvent) + Send + Sync + 'static>(
    argv: &[String],
    shared: &Shared<F>,
) -> std::io::Result<ApplyOutcome> {
    let home = crate::util::home();
    let dir = if home.is_dir() { home } else { "/".into() };
    run_in(argv, &dir, shared)
}

/// Runs one command in `dir`, streaming its output.
fn run_in<F: Fn(crate::progress::StreamEvent) + Send + Sync + 'static>(
    argv: &[String],
    dir: &std::path::Path,
    shared: &Shared<F>,
) -> std::io::Result<ApplyOutcome> {
    use std::io::BufRead;
    use std::os::unix::process::CommandExt;
    if stopped() {
        return Ok(ApplyOutcome::Cancelled);
    }
    let elevated = argv.first().is_some_and(|b| b == "sudo");
    let argv: Vec<String> = match argv.split_first() {
        Some((_, rest)) if elevated && crate::util::is_root() => rest.to_vec(),
        Some((_, rest)) if elevated => {
            let (Some(pkexec), Some(env)) = (
                crate::launch::find_in_path("pkexec"),
                crate::paths::root_tool("env"),
            ) else {
                return run_apply(argv);
            };
            [
                pkexec.display().to_string(),
                env.display().to_string(),
                format!("PATH={}", crate::paths::ROOT_PATH),
            ]
            .into_iter()
            .chain(rest.iter().cloned())
            .collect()
        }
        Some(_) => argv.to_vec(),
        None => return Ok(ApplyOutcome::UnknownLayout),
    };
    let argv = with_progress_log(argv);
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .current_dir(dir)
        .env("SHELL", "/bin/sh")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if !elevated {
        // Its own group, so a stop reaches what it starts too.
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    if !elevated {
        *CHILD.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
    }
    let pump = |reader: Box<dyn std::io::Read + Send>| {
        let (on_event, last, tracker) = (
            shared.on_event.clone(),
            shared.last.clone(),
            shared.tracker.clone(),
        );
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(reader)
                .lines()
                .map_while(Result::ok)
            {
                let mut t = tracker.lock().unwrap_or_else(|e| e.into_inner());
                let text = t.feed(&line);
                let progress = crate::progress::StreamEvent::Progress(t.fraction(), t.phase());
                drop(t);
                if let Some(text) = text {
                    if !text.trim().is_empty() {
                        *last.lock().unwrap_or_else(|e| e.into_inner()) = text.trim().to_string();
                    }
                    on_event(crate::progress::StreamEvent::Line(text));
                }
                on_event(progress);
            }
        })
    };
    let out = pump(Box::new(child.stdout.take().expect("piped stdout")));
    let err = pump(Box::new(child.stderr.take().expect("piped stderr")));
    let status = child.wait();
    *CHILD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let status = status?;
    let _ = (out.join(), err.join());
    if stopped() && !status.success() {
        return Ok(ApplyOutcome::Cancelled);
    }
    let last = shared
        .last
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let error = shared
        .tracker
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .error()
        .map(str::to_string);
    match status.code() {
        Some(0) => Ok(ApplyOutcome::Done(last)),
        // pkexec: 126 dismissed, 127 refused or failed.
        Some(126) if elevated => Err(std::io::Error::other(crate::util::n_(
            "Authentication was cancelled.",
        ))),
        Some(127) if elevated && last.is_empty() => Err(std::io::Error::other(crate::util::n_(
            "Administrator rights were refused.",
        ))),
        _ => Err(std::io::Error::other(error.unwrap_or(last))),
    }
}

pub(crate) fn run_apply(argv: &[String]) -> std::io::Result<ApplyOutcome> {
    let Some((bin, args)) = argv.split_first() else {
        return Ok(ApplyOutcome::UnknownLayout);
    };

    // sudo needs a tty: use a terminal.
    if bin == "sudo" {
        return match crate::launch::spawn_in_terminal(argv)? {
            crate::launch::ShellOutcome::Spawned => Ok(ApplyOutcome::Launched),
            crate::launch::ShellOutcome::NoTerminal => Ok(ApplyOutcome::NoTerminal(argv.to_vec())),
        };
    }

    let out = match Command::new(bin).args(args).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("“{bin}” not found: Nix App Center cannot apply your configuration."),
            ));
        }
        Err(e) => return Err(e),
    };

    if out.status.success() {
        Ok(ApplyOutcome::Done(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .last()
                .unwrap_or("")
                .trim()
                .to_string(),
        ))
    } else {
        Err(std::io::Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_root_lives_until_dropped() {
        let dir = std::env::temp_dir().join(format!("nix-app-center-root-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let root = BuildRoot(dir.clone());
        assert!(dir.exists());
        drop(root);
        assert!(!dir.exists());
    }

    fn argv(script: &str) -> Vec<String> {
        vec!["sh".into(), "-c".into(), script.into()]
    }

    /// Runs one at a time: a stop reaches every run in progress.
    fn run_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn a_stop_interrupts_the_command_and_skips_the_rest() {
        let _g = run_lock();
        let dir = std::env::temp_dir().join(format!("nix-app-center-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("second-ran");
        let second = argv(&format!("touch {}", marker.display()));
        let run = std::thread::spawn(move || run_streaming(&[argv("sleep 30"), second], |_| {}));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(stop_running(), "the sleep must be interrupted");
        assert_eq!(run.join().unwrap().unwrap(), ApplyOutcome::Cancelled);
        assert!(!marker.exists(), "no step may run after a stop");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn home_manager_switch_builds_first() {
        let step = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            split_home_switch(&step(&["home-manager", "switch", "--flake", "/h#me"])),
            Some(step(&["home-manager", "build", "--flake", "/h#me"]))
        );
        assert_eq!(split_home_switch(&step(&["home-manager", "news"])), None);
        assert_eq!(
            split_home_switch(&step(&["sudo", "nixos-rebuild", "switch"])),
            None
        );
    }

    #[test]
    fn run_streaming_forwards_lines_and_reports_the_last() {
        let _g = run_lock();
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = lines.clone();
        let res = run_streaming(
            &[argv("echo building >&2; sleep 0.1; echo done")],
            move |e| {
                if let crate::progress::StreamEvent::Line(l) = e {
                    sink.lock().unwrap().push(l)
                }
            },
        );
        assert_eq!(res.unwrap(), ApplyOutcome::Done("done".into()));
        let mut got = lines.lock().unwrap().clone();
        got.sort();
        assert_eq!(got, ["building", "done"]);
    }

    #[test]
    fn nixos_rebuild_is_asked_for_progress_events() {
        let direct = with_progress_log(vec!["nixos-rebuild".into(), "switch".into()]);
        assert_eq!(
            direct,
            ["nixos-rebuild", "--log-format", "internal-json", "switch"]
        );
        let custom = with_progress_log(vec![
            "sh".into(),
            "-c".into(),
            "cd /x && nixos-rebuild switch --flake .#h".into(),
        ]);
        assert_eq!(
            custom[2],
            "cd /x && nixos-rebuild --log-format internal-json switch --flake .#h"
        );
        let other = with_progress_log(vec!["home-manager".into(), "switch".into()]);
        assert_eq!(other, ["home-manager", "switch"]);
    }

    #[test]
    fn a_flake_switch_builds_as_the_user() {
        let step: Vec<String> = ["sudo", "nixos-rebuild", "switch", "--flake", "/etc/nixos#h"]
            .map(String::from)
            .to_vec();
        let (build, action, upgrade) = split_rebuild(&step).unwrap();
        assert_eq!(build, ["nixos-rebuild", "build", "--flake", "/etc/nixos#h"]);
        assert_eq!(action, "switch");
        assert!(!upgrade);
        let channels: Vec<String> = ["sudo", "nixos-rebuild", "switch", "--upgrade"]
            .map(String::from)
            .to_vec();
        let (build, _, upgrade) = split_rebuild(&channels).unwrap();
        assert_eq!(build, ["nixos-rebuild", "build"]);
        assert!(upgrade, "channels update as root first");
    }

    #[test]
    fn steps_stop_at_the_first_failure() {
        let _g = run_lock();
        let res = run_streaming(&[argv("exit 3"), argv("touch /nonexistent/never")], |_| {});
        assert!(res.is_err());
        let res = run_streaming(&[argv("true"), argv("echo second")], |_| {});
        assert_eq!(res.unwrap(), ApplyOutcome::Done("second".into()));
    }

    #[test]
    fn run_streaming_fails_with_the_last_error_line() {
        let _g = run_lock();
        let res = run_streaming(&[argv("echo 'error: boom' >&2; exit 1")], |_| {});
        assert_eq!(res.unwrap_err().to_string(), "error: boom");
    }
    use crate::Package;

    fn simple(attr: &str) -> KeptEntry {
        KeptEntry::simple(Package::from_attr(attr))
    }

    fn promue(attr: &str, home: Option<&str>, system: Option<&str>) -> KeptEntry {
        KeptEntry {
            package: Package::from_attr(attr),
            home_nix: home.map(str::to_string),
            system_nix: system.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn home_aggregates_simple_entries_sorted() {
        let kept = vec![simple("ripgrep"), simple("firefox")];
        let out = render_home(&kept, &HomeShape::HomeManager);
        assert!(out.contains("home.packages = with pkgs; ["));
        let fx = out.find("firefox").unwrap();
        let rg = out.find("ripgrep").unwrap();
        assert!(fx < rg, "rendering must be sorted for a stable diff");
        assert!(
            !out.contains("nix-app-center:begin"),
            "no promoted app here"
        );
    }

    #[test]
    fn home_wraps_in_hm_user_when_module() {
        let out = render_home(&[simple("firefox")], &HomeShape::NixosHm("alice".into()));
        assert!(out.contains("home-manager.users.alice = {"));
        assert!(out.contains("home.packages"));
    }

    #[test]
    fn home_is_plain_hm_module_when_standalone() {
        let out = render_home(&[simple("firefox")], &HomeShape::HomeManager);
        assert!(!out.contains("home-manager.users"));
        assert!(out.contains("home.packages"));
    }

    #[test]
    fn nixos_without_home_manager_uses_user_packages() {
        // NixOS has no `home.packages`.
        let out = render_home(&[simple("hello")], &HomeShape::NixosUser("alice".into()));
        assert!(out.contains("users.users.\"alice\".packages = with pkgs; ["));
        assert!(!out.contains("home.packages"));
        assert_eq!(
            default_block(&HomeShape::NixosUser("alice".into()), "hello"),
            "users.users.\"alice\".packages = [ pkgs.hello ];"
        );
    }

    #[test]
    fn shape_follows_the_layout() {
        let layout = |kind, hm_user: Option<&str>| Layout {
            kind,
            home: None,
            system: None,
            apply: vec![],
            hm_user: hm_user.map(str::to_string),
        };
        let dir = std::path::PathBuf::from("/x");
        assert_eq!(
            HomeShape::of(&layout(
                LayoutKind::NixosLegacy { dir: dir.clone() },
                Some("bob")
            )),
            HomeShape::NixosHm("bob".into())
        );
        assert!(matches!(
            HomeShape::of(&layout(LayoutKind::NixosLegacy { dir: dir.clone() }, None)),
            HomeShape::NixosUser(_)
        ));
        assert_eq!(
            HomeShape::of(&layout(LayoutKind::HmStandalone { dir }, None)),
            HomeShape::HomeManager
        );
    }

    fn pinned(attr: &str, rev: &str) -> KeptEntry {
        KeptEntry {
            pin: Some(crate::manifest::Pin {
                rev: rev.into(),
                sha256: "0abc".into(),
                since: 0,
                version: None,
            }),
            ..simple(attr)
        }
    }

    #[test]
    fn allowed_apps_come_from_a_nixpkgs_that_allows_them() {
        let steam = KeptEntry {
            allow_unfree: true,
            ..simple("steam")
        };
        let old = KeptEntry {
            allow_insecure: true,
            ..simple("olm")
        };
        let out = render_home(&[simple("firefox"), steam, old], &HomeShape::HomeManager);
        assert!(out.contains("nixpkgs-unfree = import pkgs.path {"), "{out}");
        assert!(out.contains("pkgs.config // { allowUnfree = true; };"));
        assert!(out.contains("pkgs.config // { allowInsecurePredicate = _: true; };"));
        assert!(out.contains("  nixpkgs-unfree.steam\n"));
        assert!(out.contains("  nixpkgs-insecure.olm\n"));
        assert!(out.contains("  firefox\n"));
        assert!(!out.contains("nixpkgs.overlays"));
    }

    #[test]
    fn a_module_reads_the_allowed_package_through_an_overlay() {
        let steam = KeptEntry {
            allow_unfree: true,
            ..promue("steam", Some(""), Some("programs.steam.enable = true;"))
        };
        let system = render_system(std::slice::from_ref(&steam), false);
        assert!(
            system.contains("nixpkgs-unfree = import pkgs.path {"),
            "{system}"
        );
        assert!(system.contains("steam = nixpkgs-unfree.steam;"));
        assert!(system.contains("programs.steam.enable = true;"));

        let home = KeptEntry {
            allow_unfree: true,
            ..promue("spotify", Some("programs.spotify.enable = true;"), None)
        };
        let nixos_hm = render_home(
            std::slice::from_ref(&home),
            &HomeShape::NixosHm("alice".into()),
        );
        let users = nixos_hm.find("home-manager.users.alice").unwrap();
        let overlay = nixos_hm.find("nixpkgs.overlays").unwrap();
        assert!(overlay > users, "the overlay is NixOS level: {nixos_hm}");
        assert!(nixos_hm.contains(
            "home-manager.users.alice.nixpkgs.overlays = lib.mkIf (!config.home-manager.useGlobalPkgs) ["
        ));
        let standalone = render_home(&[home], &HomeShape::HomeManager);
        assert!(
            standalone.contains("spotify = nixpkgs-unfree.spotify;"),
            "{standalone}"
        );
    }

    #[test]
    fn a_held_proprietary_app_allows_it_in_its_revision() {
        let rev = "0123456789abcdef0123456789abcdef01234567";
        let steam = KeptEntry {
            allow_unfree: true,
            ..pinned("steam", rev)
        };
        let out = render_home(&[steam, pinned("vlc", rev)], &HomeShape::HomeManager);
        assert!(out.contains("nixpkgs-0123456789ab-unfree.steam"), "{out}");
        assert!(out.contains("nixpkgs-0123456789ab.vlc"));
        assert_eq!(out.matches("builtins.fetchTarball").count(), 2);
    }

    #[test]
    fn apps_held_at_one_revision_share_its_import() {
        let rev = "0123456789abcdef0123456789abcdef01234567";
        let mut gimp = pinned("gimp", rev);
        gimp.flags = vec![("withPython".into(), false)];
        let kept = [
            simple("firefox"),
            pinned("vlc", rev),
            gimp,
            pinned("mpv", &"fedcba9876543210".repeat(3)[..40]),
        ];
        let out = render_home(&kept, &HomeShape::HomeManager);
        assert_eq!(out.matches("builtins.fetchTarball").count(), 2, "{out}");
        assert!(out.contains("nixpkgs-0123456789ab.vlc"));
        assert!(out.contains("(nixpkgs-0123456789ab.gimp.override { withPython = false; })"));
        assert!(out.contains("config = lib.filterAttrs (_: v: v != null) pkgs.config;"));
        assert!(out.contains("  firefox\n"));
        let path =
            std::env::temp_dir().join(format!("nix-app-center-pins-{}.nix", std::process::id()));
        std::fs::write(&path, &out).unwrap();
        let parsed = Command::new("nix-instantiate")
            .args(["--store", "dummy://", "--parse"])
            .arg(&path)
            .output();
        let _ = std::fs::remove_file(&path);
        if let Ok(o) = parsed {
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        }
    }

    #[test]
    fn a_malformed_hold_is_never_written() {
        let bad = pinned("vlc", "\"; builtins.exec [ ]; \"");
        let out = render_home(&[bad], &HomeShape::HomeManager);
        assert!(
            !out.contains("builtins.exec") && !out.contains("fetchTarball"),
            "{out}"
        );
        assert!(out.contains("  vlc\n"));
    }

    #[test]
    fn apps_for_everyone_go_to_the_system_packages() {
        let mut vlc = pinned("vlc", &"0123456789abcdef".repeat(3)[..40]);
        vlc.system_wide = true;
        let kept = [simple("firefox"), vlc];
        let system = render_system(&kept, false);
        assert!(
            system.contains("environment.systemPackages = with pkgs; ["),
            "{system}"
        );
        assert!(system.contains("nixpkgs-0123456789ab.vlc"));
        let home = render_home(&kept, &HomeShape::HomeManager);
        assert!(
            !home.contains("vlc") && !home.contains("fetchTarball"),
            "{home}"
        );
    }

    #[test]
    fn module_app_lives_only_in_the_system_scope() {
        let kept = [
            simple("firefox"),
            promue("steam", Some(""), Some("programs.steam.enable = true;")),
        ];
        let home = render_home(&kept, &HomeShape::HomeManager);
        assert!(!home.contains("steam"), "the module installs it: {home}");
        assert!(home.contains("firefox"));
        let system = render_system(&kept, false);
        assert!(system.contains("# nix-app-center:begin steam"));
        assert!(system.contains("programs.steam.enable = true;"));
    }

    #[test]
    fn a_name_cannot_leave_its_marker() {
        let evil = promue("x\nsystem.activationScripts.a = \"id\";", Some("{ }"), None);
        let out = render_home(&[evil], &HomeShape::HomeManager);
        assert!(!out.contains("activationScripts"), "{out}");
    }

    #[test]
    fn promoted_entry_is_a_delimited_region_and_leaves_the_list() {
        let kept = vec![
            simple("firefox"),
            promue(
                "quickshare",
                Some("services.quickshare.enable = true;"),
                None,
            ),
        ];
        let out = render_home(&kept, &HomeShape::HomeManager);
        assert!(out.contains("# nix-app-center:begin quickshare"));
        assert!(out.contains("services.quickshare.enable = true;"));
        assert!(out.contains("# nix-app-center:end quickshare"));
        // Promoted apps leave the list.
        let list = out.split("home.packages").nth(1).unwrap();
        assert!(!list.contains("quickshare"));
        assert!(list.contains("firefox"));
    }

    /// A promoted block and the list both define `home.packages`: they must
    /// sit in separate modules to merge.
    #[test]
    fn promoted_block_does_not_redefine_the_aggregate_list() {
        let kept = vec![
            simple("firefox"),
            promue(
                "quickshare",
                Some(&default_block(&HomeShape::HomeManager, "quickshare")),
                None,
            ),
        ];
        let out = render_home(&kept, &HomeShape::NixosHm("alice".into()));

        assert!(
            out.contains("imports = ["),
            "promoted apps go through imports"
        );
        assert!(
            out.contains("({ pkgs, lib, config, ... }: {"),
            "each region is a standalone module"
        );

        // Each `home.packages` lives in its own attrset.
        let region = out
            .split("# nix-app-center:begin quickshare")
            .nth(1)
            .unwrap()
            .split("# nix-app-center:end")
            .next()
            .unwrap();
        assert!(region.contains("home.packages = [ pkgs.quickshare ];"));
        assert!(region.contains("({ pkgs, lib, config, ... }: {"));
    }

    #[test]
    fn default_block_reproduces_what_the_simple_entry_did() {
        // Promoting starts from the plain entry.
        assert_eq!(
            default_block(&HomeShape::HomeManager, "quickshare"),
            "home.packages = [ pkgs.quickshare ];"
        );
    }

    #[test]
    fn system_holds_only_regions() {
        let kept = vec![
            simple("firefox"),
            promue(
                "quickshare",
                None,
                Some("networking.firewall.allowedTCPPorts = [ 8080 ];"),
            ),
        ];
        let out = render_system(&kept, false);
        assert!(out.contains("# nix-app-center:begin quickshare"));
        assert!(out.contains("networking.firewall.allowedTCPPorts = [ 8080 ];"));
        assert!(
            !out.contains("firefox"),
            "a plain app writes nothing on the system side"
        );
    }

    #[test]
    fn the_system_file_imports_the_settings_file_in_its_one_list() {
        assert!(!render_system(&[], false).contains("settings"));
        let promoted = KeptEntry {
            system_nix: Some("services.x.enable = true;".into()),
            ..KeptEntry::simple(Package::from_attr("x"))
        };
        let out = render_system(&[promoted], true);
        assert_eq!(out.matches("imports = [").count(), 1, "{out}");
        assert!(
            out.contains("imports = [\n    ./nix-app-center-settings.nix\n"),
            "{out}"
        );
    }

    #[test]
    fn empty_files_are_still_valid_nix() {
        assert!(render_system(&[], false).contains("{ pkgs, lib, config, ... }:"));
        let gaming = KeptEntry {
            system_wide: true,
            ..KeptEntry::simple(Package {
                source: Some("nix-gaming".into()),
                ..Package::from_attr("star-citizen")
            })
        };
        let out = render_system(&[gaming], false);
        assert!(out.contains("inputs ? { }"));
        assert!(out.contains(
            "inputs.nix-gaming.packages.${pkgs.stdenv.hostPlatform.system}.star-citizen"
        ));
        let evil = KeptEntry {
            system_wide: true,
            ..KeptEntry::simple(Package {
                source: Some("x".into()),
                ..Package::from_attr("a; }; system.activationScripts.x = \"rm\"; {")
            })
        };
        assert!(!render_system(&[evil], false).contains("activationScripts"));
        let extra = KeptEntry {
            system_wide: true,
            ..KeptEntry::simple(Package {
                source: Some(format!("github:fufexan/nix-gaming/{}", "a".repeat(40))),
                ..Package::from_attr("osu-lazer-bin")
            })
        };
        let out = render_system(&[extra], false);
        assert!(out.contains("(builtins.getFlake \"github:fufexan/nix-gaming/aaaa"));
        assert!(!out.contains("inputs ? { }"));
        assert!(
            render_home(&[], &HomeShape::HomeManager).contains("home.packages = with pkgs; [ ];")
        );
    }
}
