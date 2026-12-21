//! Extensions an app is built with: the package set they come from, and the
//! expression installing the app with some of them.

use serde::Deserialize;

/// An app that takes extensions from a package set of nixpkgs.
struct Host {
    attrs: &'static [&'static str],
    /// The package set with the extensions.
    set: &'static str,
    /// The app with `{list}`, from the nixpkgs `{pkgs}` and the app `{base}`.
    build: &'static str,
    /// Extensions added from inside the app stop showing.
    exclusive: bool,
    /// The ones to show first.
    popular: &'static [&'static str],
}

const HOSTS: &[Host] = &[
    Host {
        attrs: &[
            "vscode",
            "vscodium",
            "code-cursor",
            "windsurf",
            "antigravity",
        ],
        set: "vscode-extensions",
        build: "{pkgs}.vscode-with-extensions.override { vscode = {base}; vscodeExtensions = {list}; }",
        exclusive: true,
        popular: &[
            "ms-python.python",
            "esbenp.prettier-vscode",
            "dbaeumer.vscode-eslint",
            "eamodio.gitlens",
            "ms-azuretools.vscode-docker",
            "rust-lang.rust-analyzer",
            "golang.go",
            "redhat.java",
            "ms-vscode.cpptools",
            "ms-toolsai.jupyter",
            "ms-vscode-remote.remote-ssh",
            "github.vscode-pull-request-github",
            "bradlc.vscode-tailwindcss",
            "ritwickdey.liveserver",
            "yzhang.markdown-all-in-one",
            "redhat.vscode-yaml",
            "usernamehw.errorlens",
            "pkief.material-icon-theme",
            "vscodevim.vim",
            "jnoortheen.nix-ide",
        ],
    },
    Host {
        attrs: &["gimp"],
        set: "gimpPlugins",
        build: "{pkgs}.gimp-with-plugins.override { gimpPlugins = {pkgs}.gimpPlugins // { gimp = {base}; }; plugins = {list}; }",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["obs-studio"],
        set: "obs-studio-plugins",
        build: "{pkgs}.wrapOBS.override { obs-studio = {base}; } { plugins = {list}; }",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["inkscape"],
        set: "inkscape-extensions",
        build: "{pkgs}.inkscape-with-extensions.override { inkscape = {base}; inkscapeExtensions = {list}; }",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["kodi", "kodi-wayland", "kodi-gbm"],
        set: "kodiPackages",
        build: "{base}.withPackages (_: {list})",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["mpv"],
        set: "mpvScripts",
        build: "{base}.override { scripts = {list}; }",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["retroarch"],
        set: "libretro",
        build: "{base}.withCores (_: {list})",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["ghidra"],
        set: "ghidra-extensions",
        build: "{base}.withExtensions (_: {list})",
        exclusive: false,
        popular: &[],
    },
    Host {
        attrs: &["deadbeef"],
        set: "deadbeefPlugins",
        build: "{pkgs}.deadbeef-with-plugins.override { deadbeef = {base}; plugins = {list}; }",
        exclusive: false,
        popular: &[],
    },
];

fn host(attr: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|h| h.attrs.contains(&attr))
}

/// True when the app `attr` takes extensions.
pub fn takes_extensions(attr: &str) -> bool {
    host(attr).is_some()
}

/// True when choosing extensions hides those added from inside the app.
pub fn extensions_exclusive(attr: &str) -> bool {
    host(attr).is_some_and(|h| h.exclusive)
}

/// An extension of an app.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Extension {
    /// Its attribute in the package set, `publisher.name` for VS Code.
    pub attr: String,
    pub version: String,
    pub description: String,
    pub unfree: bool,
}

impl Extension {
    /// The name, without the publisher.
    pub fn name(&self) -> &str {
        extension_name(&self.attr)
    }

    pub fn publisher(&self) -> Option<&str> {
        self.attr.split_once('.').map(|(publisher, _)| publisher)
    }
}

/// The name in an extension's attribute, without the publisher.
pub fn extension_name(attr: &str) -> &str {
    attr.split_once('.').map_or(attr, |(_, name)| name)
}

/// Every extension of a package set, each once: aliases are off. One that
/// only depends on a proprietary library needs it allowed too, which takes
/// evaluating it; none of the many of VS Code does. Kodi's Python modules are
/// only there for its add-ons.
const LIST: &str = r#"
let
  f = builtins.getFlake "@FLAKE@";
  system = "@SYSTEM@";
  inherit (f) lib;
  pkgs = import f.outPath {
    inherit system;
    config = { allowAliases = false; allowUnfree = false; };
  };
  nested = "@SET@" == "vscode-extensions";
  about = attr: v:
    let
      l = v.meta.license or { };
      free = if builtins.isList l then builtins.all (y: y.free or true) l else l.free or true;
      builds = nested || (builtins.tryEval (builtins.seq v.outPath true)).success;
      e = {
        inherit attr;
        version = v.version or "";
        description = v.meta.description or "";
        unfree = !(free && builds);
      };
      works = lib.meta.availableOn { inherit system; } v
        && !(v.meta.broken or false)
        && !(lib.hasPrefix "script.module." (toString (v.namespace or "")));
      r = builtins.tryEval (if works then builtins.deepSeq e e else null);
    in lib.optional (r.success && r.value != null) r.value;
  walk = deeper: prefix: set: lib.concatLists (lib.mapAttrsToList (n: v:
    let
      kind = builtins.tryEval (
        if lib.isDerivation v then "one" else if deeper && lib.isAttrs v then "set" else "");
    in
      if !kind.success then [ ]
      else if kind.value == "one" then about (prefix + n) v
      else if kind.value == "set" then walk false (prefix + n + ".") v
      else [ ]) set);
in walk nested "" pkgs."@SET@"
"#;

/// The extensions of the app `attr` in the nixpkgs of the configuration, or
/// at revision `rev`: the popular ones, then by name. Blocking.
///
/// # Errors
/// When nixpkgs cannot be read.
pub fn extensions(attr: &str, rev: Option<&str>) -> Result<Vec<Extension>, String> {
    let Some(host) = host(attr) else {
        return Ok(Vec::new());
    };
    let flake = match rev.filter(|r| crate::versions::is_rev(r)) {
        Some(rev) => format!("github:NixOS/nixpkgs/{rev}"),
        None => crate::nixpkgs_ref().to_string(),
    };
    let expr = LIST
        .replace("@FLAKE@", &flake)
        .replace("@SYSTEM@", &format!("{}-linux", std::env::consts::ARCH))
        .replace("@SET@", host.set);
    let out = crate::util::nix()
        .args(["eval", "--json", "--impure", "--expr", &expr])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let found = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(sorted(host, found))
}

fn sorted(host: &Host, mut found: Vec<Extension>) -> Vec<Extension> {
    found.retain(|e| !host.attrs.contains(&e.attr.as_str()));
    found.sort_by_cached_key(|e| {
        let rank = host.popular.iter().position(|p| *p == e.attr);
        (rank.unwrap_or(usize::MAX), e.name().to_lowercase())
    });
    found
}

/// `attr` as a path in Nix, its odd names quoted; `None` when a name could
/// be anything but a name.
fn path(attr: &str) -> Option<String> {
    let name = |s: &str| {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\'');
        if s.is_empty() || !s.chars().all(|c| plain(c) || c == '+') {
            return None;
        }
        let bare = s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && !s.contains('+');
        Some(if bare {
            s.to_string()
        } else {
            format!("\"{s}\"")
        })
    };
    let parts: Option<Vec<String>> = attr.split('.').map(name).collect();
    Some(parts?.join("."))
}

/// The app `attr`, built as `base` from the nixpkgs `pkgs`, with
/// `extensions`. It wins over the same app in the user's own files, which
/// would otherwise conflict with it.
pub(crate) fn with_extensions(
    pkgs: &str,
    attr: &str,
    base: String,
    extensions: &[String],
) -> String {
    let Some(host) = host(attr) else {
        return base;
    };
    let items: Vec<String> = extensions
        .iter()
        .filter_map(|e| Some(format!("{pkgs}.{}.{}", host.set, path(e)?)))
        .collect();
    if items.is_empty() {
        return base;
    }
    let app = host
        .build
        .replace("{pkgs}", pkgs)
        .replace("{base}", &base)
        .replace("{list}", &format!("[ {} ]", items.join(" ")));
    format!("(pkgs.lib.hiPrio ({app}))")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(attr: &str, extensions: &[&str]) -> String {
        let extensions: Vec<String> = extensions.iter().map(ToString::to_string).collect();
        with_extensions("pkgs", attr, format!("pkgs.{attr}"), &extensions)
    }

    #[test]
    fn an_app_is_written_with_its_extensions() {
        assert_eq!(
            chosen("vscode", &["ms-python.python", "4ops.terraform"]),
            "(pkgs.lib.hiPrio (pkgs.vscode-with-extensions.override { vscode = pkgs.vscode; \
             vscodeExtensions = [ pkgs.vscode-extensions.ms-python.python \
             pkgs.vscode-extensions.\"4ops\".terraform ]; }))"
        );
        assert_eq!(
            chosen("mpv", &["mpris"]),
            "(pkgs.lib.hiPrio (pkgs.mpv.override { scripts = [ pkgs.mpvScripts.mpris ]; }))"
        );
    }

    #[test]
    fn without_extensions_the_app_is_unchanged() {
        assert_eq!(chosen("vscode", &[]), "pkgs.vscode");
        assert_eq!(chosen("firefox", &["ublock"]), "pkgs.firefox");
    }

    #[test]
    fn only_names_reach_the_configuration() {
        assert_eq!(path("c++.x"), Some("\"c++\".x".into()));
        for bad in ["", "a..b", "a b", "a]; evil = 1; [", "${x}", "a\"b"] {
            assert_eq!(path(bad), None, "{bad}");
        }
        assert_eq!(chosen("gimp", &["gmic ]; evil"]), "pkgs.gimp");
    }

    #[test]
    fn popular_extensions_come_first_and_the_app_not_at_all() {
        let one = |attr: &str| Extension {
            attr: attr.into(),
            version: String::new(),
            description: String::new(),
            unfree: false,
        };
        let names = |attr: &str, found: &[&str]| {
            sorted(host(attr).unwrap(), found.iter().map(|a| one(a)).collect())
                .into_iter()
                .map(|e| e.attr)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(
                "vscode",
                &["z.alpha", "a.Beta", "golang.go", "ms-python.python"]
            ),
            ["ms-python.python", "golang.go", "z.alpha", "a.Beta"]
        );
        assert_eq!(names("gimp", &["gmic", "gimp"]), ["gmic"]);
    }

    #[test]
    fn an_extension_has_a_name_and_a_publisher() {
        assert_eq!(extension_name("ms-python.python"), "python");
        assert_eq!(extension_name("gmic"), "gmic");
        assert!(takes_extensions("obs-studio") && !takes_extensions("firefox"));
        assert!(extensions_exclusive("vscode") && !extensions_exclusive("gimp"));
    }
}
