//! Progress of a Nix command run with `--log-format internal-json`: counts of
//! copied paths and built derivations, and the readable lines for the log.

use std::collections::HashMap;

/// Activity types of the internal-json protocol.
const COPY_PATHS: u64 = 103;
const BUILDS: u64 = 104;
/// Result types.
const PROGRESS: u64 = 105;
const BUILD_LOG_LINE: u64 = 101;

/// What the command is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Downloading { done: u64, expected: u64 },
    Building { done: u64, expected: u64 },
    Activating,
}

/// What a running command reports.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// A readable log line.
    Line(String),
    /// Share done (`None` while unknown) and phase.
    Progress(Option<f64>, Phase),
}

#[derive(Debug, Default)]
pub struct Tracker {
    kinds: HashMap<u64, u64>,
    /// (done, expected) per activity id.
    counts: HashMap<u64, (u64, u64)>,
    copy: (u64, u64),
    build: (u64, u64),
    activating: bool,
    error: Option<String>,
    /// (done, expected) read from plain text logs, for commands without JSON.
    text_copy: (u64, u64),
    text_build: (u64, u64),
}

/// The count of "these 12 paths will be fetched" or "this path will be…".
fn announced(line: &str) -> Option<u64> {
    if line.starts_with("this ") {
        return Some(1);
    }
    line.strip_prefix("these ")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// `text` without terminal color codes.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Tracker {
    /// Reads one output line; returns the text it adds to the log, if any.
    pub fn feed(&mut self, line: &str) -> Option<String> {
        let Some(json) = line.strip_prefix("@nix ") else {
            self.read_text(line);
            return Some(line.to_string());
        };
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let id = v["id"].as_u64().unwrap_or_default();
        match v["action"].as_str()? {
            "start" => {
                self.kinds
                    .insert(id, v["type"].as_u64().unwrap_or_default());
                let text = v["text"].as_str().filter(|t| !t.is_empty())?;
                (v["level"].as_u64().unwrap_or(9) <= 3).then(|| plain(text))
            }
            "msg" => {
                let text = plain(v["msg"].as_str()?);
                let level = v["level"].as_u64().unwrap_or(9);
                if level == 0 {
                    let lines: Vec<&str> = text.lines().map(str::trim).collect();
                    if let Some(i) = lines.iter().rposition(|l| l.starts_with("error:")) {
                        // A bare "error:" names it on the next line.
                        let next = lines[i + 1..].iter().find(|l| !l.is_empty());
                        self.error = Some(match (lines[i], next) {
                            ("error:", Some(next)) => format!("error: {next}"),
                            (line, _) => line.to_string(),
                        });
                    }
                }
                (level <= 3).then_some(text)
            }
            "result" => {
                let fields = v["fields"].as_array()?;
                match v["type"].as_u64()? {
                    PROGRESS => {
                        let n = |i: usize| {
                            fields
                                .get(i)
                                .and_then(serde_json::Value::as_u64)
                                .unwrap_or(0)
                        };
                        let kind = self.kinds.get(&id).copied();
                        if matches!(kind, Some(COPY_PATHS | BUILDS)) {
                            self.counts.insert(id, (n(0), n(1)));
                            let total = |k: u64| {
                                self.counts
                                    .iter()
                                    .filter(|(i, _)| self.kinds.get(i) == Some(&k))
                                    .fold((0, 0), |a, (_, c)| (a.0 + c.0, a.1 + c.1))
                            };
                            self.copy = total(COPY_PATHS);
                            self.build = total(BUILDS);
                        }
                        None
                    }
                    BUILD_LOG_LINE => fields.first()?.as_str().map(plain),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Counts what plain Nix logs announce and report.
    fn read_text(&mut self, line: &str) {
        let text = plain(line);
        let l = text.trim();
        if l.contains("activating the configuration") {
            self.activating = true;
        } else if l.contains("will be fetched") {
            self.text_copy.1 += announced(l).unwrap_or(0);
        } else if l.contains("will be built") {
            self.text_build.1 += announced(l).unwrap_or(0);
        } else if l.starts_with("copying path '") {
            self.text_copy.0 += 1;
        } else if l.starts_with("building '") {
            self.text_build.0 += 1;
        } else if l.starts_with("error:") {
            self.error = Some(l.to_string());
        }
    }

    /// The counts of JSON events, else those of plain text logs.
    fn counts(&self) -> ((u64, u64), (u64, u64)) {
        if self.copy.1 + self.build.1 > 0 {
            (self.copy, self.build)
        } else {
            let cap = |(d, e): (u64, u64)| (d.min(e), e);
            (cap(self.text_copy), cap(self.text_build))
        }
    }

    /// The last error Nix reported, if any.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Share done, from 0 to 1; `None` while nothing is counted yet.
    pub fn fraction(&self) -> Option<f64> {
        if self.activating {
            return Some(1.0);
        }
        let (copy, build) = self.counts();
        let expected = copy.1 + build.1;
        (expected > 0).then(|| (copy.0 + build.0) as f64 / expected as f64)
    }

    pub fn phase(&self) -> Phase {
        let (copy, build) = self.counts();
        if self.activating {
            Phase::Activating
        } else if build.1 > build.0 && copy.0 >= copy.1 {
            Phase::Building {
                done: build.0,
                expected: build.1,
            }
        } else if copy.1 > 0 {
            Phase::Downloading {
                done: copy.0,
                expected: copy.1,
            }
        } else if build.1 > 0 {
            Phase::Building {
                done: build.0,
                expected: build.1,
            }
        } else {
            Phase::Starting
        }
    }
}

/// Why nixpkgs refused to evaluate a package, read from a Nix error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Unfree(String),
    Insecure(String),
}

/// The package a Nix error refuses, and why: an app that turned
/// proprietary or insecure since it was kept.
pub fn refusal(error: &str) -> Option<Refusal> {
    let rest = error.split("Refusing to evaluate package '").nth(1)?;
    let (name, rest) = rest.split_once('\'')?;
    if rest.contains("unfree license") {
        Some(Refusal::Unfree(name.to_string()))
    } else if rest.contains("marked as insecure") {
        Some(Refusal::Insecure(name.to_string()))
    } else {
        None
    }
}

/// A NixOS check the configuration failed. A removed option names the
/// option and the file setting it; `message` is then nixpkgs' hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAssertion {
    pub option: Option<String>,
    pub file: Option<String>,
    pub message: String,
}

/// The checks listed under "Failed assertions:" in a Nix error, with
/// paths read from their source folder rather than the store.
pub fn failed_assertions(log: &str) -> Vec<FailedAssertion> {
    let Some(start) = log.rfind("Failed assertions:") else {
        return Vec::new();
    };
    let mut items: Vec<String> = Vec::new();
    for line in log[start..].lines().skip(1) {
        let text = line.trim();
        if let Some(first) = text.strip_prefix("- ") {
            items.push(first.to_string());
        } else if text.is_empty() {
            continue;
        } else if !line.starts_with(char::is_whitespace) {
            // The error block ends at its first unindented line.
            break;
        } else if let Some(item) = items.last_mut() {
            item.push(' ');
            item.push_str(text);
        }
    }
    items
        .iter()
        .map(|item| {
            let text = without_store_dir(item);
            let removed = text
                .strip_prefix("The option definition `")
                .and_then(|rest| rest.split_once("' in `"))
                .and_then(|(option, rest)| {
                    let (file, hint) =
                        rest.split_once("' no longer has any effect; please remove it.")?;
                    Some(FailedAssertion {
                        option: Some(option.to_string()),
                        file: Some(file.to_string()),
                        message: hint.trim().to_string(),
                    })
                });
            removed.unwrap_or(FailedAssertion {
                option: None,
                file: None,
                message: text,
            })
        })
        .collect()
}

/// `text` without the `/nix/store/<hash>-<name>/` before each path.
fn without_store_dir(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("/nix/store/") {
        out.push_str(&rest[..i]);
        let path = &rest[i + "/nix/store/".len()..];
        let end = path
            .find(|c: char| c == '/' || c == '\'' || c == '`' || c.is_whitespace())
            .unwrap_or(path.len());
        if path[end..].starts_with('/') {
            rest = &path[end + 1..];
        } else {
            out.push_str(&rest[i..i + "/nix/store/".len() + end]);
            rest = &path[end..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_downloads_and_builds() {
        let mut t = Tracker::default();
        assert_eq!(t.fraction(), None);
        t.feed(r#"@nix {"action":"start","id":1,"level":0,"parent":0,"text":"","type":103}"#);
        t.feed(r#"@nix {"action":"start","id":2,"level":0,"parent":0,"text":"","type":104}"#);
        t.feed(r#"@nix {"action":"result","fields":[1,4,0,0],"id":1,"type":105}"#);
        t.feed(r#"@nix {"action":"result","fields":[0,1,0,0],"id":2,"type":105}"#);
        assert_eq!(t.fraction(), Some(0.2));
        assert_eq!(
            t.phase(),
            Phase::Downloading {
                done: 1,
                expected: 4
            }
        );
        t.feed(r#"@nix {"action":"result","fields":[4,4,0,0],"id":1,"type":105}"#);
        assert_eq!(
            t.phase(),
            Phase::Building {
                done: 0,
                expected: 1
            }
        );
        assert_eq!(
            t.feed("activating the configuration..."),
            Some("activating the configuration...".into())
        );
        assert_eq!(t.phase(), Phase::Activating);
        assert_eq!(t.fraction(), Some(1.0));
    }

    #[test]
    fn reads_why_nixpkgs_refused_a_package() {
        let e = "error: Refusing to evaluate package 'olm-3.2.16' in /nix/store/x/package.nix:42 because it is marked as insecure";
        assert_eq!(refusal(e), Some(Refusal::Insecure("olm-3.2.16".into())));
        let e = "error: Refusing to evaluate package 'vscode-1.119.0' in /x:106 because it has an unfree license (‘unfree’)";
        assert_eq!(refusal(e), Some(Refusal::Unfree("vscode-1.119.0".into())));
        assert_eq!(refusal("error: attribute 'x' missing"), None);
    }

    #[test]
    fn reads_the_checks_a_configuration_failed() {
        let log = "       error:\n       Failed assertions:\n       - The option definition `services.journald.extraConfig' in `/nix/store/20a29g1wdr6cnwmixqp62sgvgkdnbw3f-source/modules/nixos/3-system/nix.nix' no longer has any effect; please remove it.\n       Use services.journald.settings.Journal instead.\n\n       - The option definition `boot.initrd.verbose' in `/nix/store/20a29g1wdr6cnwmixqp62sgvgkdnbw3f-source/modules/nixos/2-boot/initrd.nix' no longer has any effect; please remove it.\n       Scripted stage 1 has been removed.\n\n\n       - You must set fileSystems.\"/\" in\n       /nix/store/abc-source/hardware.nix or /nix/store/abc-file.nix.\nCommand 'nix build' returned non-zero exit status 1.\n";
        let removed = |option: &str, file: &str, message: &str| FailedAssertion {
            option: Some(option.into()),
            file: Some(file.into()),
            message: message.into(),
        };
        assert_eq!(
            failed_assertions(log),
            vec![
                removed(
                    "services.journald.extraConfig",
                    "modules/nixos/3-system/nix.nix",
                    "Use services.journald.settings.Journal instead."
                ),
                removed(
                    "boot.initrd.verbose",
                    "modules/nixos/2-boot/initrd.nix",
                    "Scripted stage 1 has been removed."
                ),
                FailedAssertion {
                    option: None,
                    file: None,
                    message:
                        "You must set fileSystems.\"/\" in hardware.nix or /nix/store/abc-file.nix."
                            .into(),
                },
            ]
        );
        assert!(failed_assertions("error: attribute 'x' missing").is_empty());
    }

    #[test]
    fn keeps_the_real_error_of_a_trace() {
        let mut t = Tracker::default();
        let msg = r#"@nix {"action":"msg","level":0,"msg":"\u001b[31;1merror:\u001b[0m\n … while calling\n\n       error: The option `my.ai.models' does not exist."}"#;
        t.feed(msg);
        assert_eq!(
            t.error(),
            Some("error: The option `my.ai.models' does not exist.")
        );
        let bare = r#"@nix {"action":"msg","level":0,"msg":"error:\n … while calling the 'throw' builtin\n\n       error:\n       Failed assertions:\n       - The option definition `services.scx' no longer has any effect."}"#;
        t.feed(bare);
        assert_eq!(t.error(), Some("error: Failed assertions:"));
    }

    #[test]
    fn counts_plain_text_logs_too() {
        let mut t = Tracker::default();
        t.feed("these 3 paths will be fetched (1.2 MiB download, 4 MiB unpacked):");
        t.feed("this derivation will be built:");
        t.feed("copying path '/nix/store/a' from 'https://cache.nixos.org'...");
        assert_eq!(t.fraction(), Some(0.25));
        assert_eq!(
            t.phase(),
            Phase::Downloading {
                done: 1,
                expected: 3
            }
        );
        t.feed("copying path '/nix/store/b' from 'https://cache.nixos.org'...");
        t.feed("copying path '/nix/store/c' from 'https://cache.nixos.org'...");
        t.feed("building '/nix/store/x.drv'...");
        assert_eq!(t.fraction(), Some(1.0));
        t.feed("error: builder for '/nix/store/x.drv' failed");
        assert_eq!(
            t.error(),
            Some("error: builder for '/nix/store/x.drv' failed")
        );
    }

    #[test]
    fn keeps_readable_lines_for_the_log() {
        let mut t = Tracker::default();
        let msg = r#"@nix {"action":"msg","level":3,"msg":"these 2 paths will be fetched"}"#;
        assert_eq!(
            t.feed(msg).as_deref(),
            Some("these 2 paths will be fetched")
        );
        let noisy = r#"@nix {"action":"msg","level":6,"msg":"debug"}"#;
        assert_eq!(t.feed(noisy), None);
        let log = r#"@nix {"action":"result","fields":["make: done"],"id":7,"type":101}"#;
        assert_eq!(t.feed(log).as_deref(), Some("make: done"));
        assert_eq!(
            t.feed("building the system configuration...").as_deref(),
            Some("building the system configuration...")
        );
    }
}
