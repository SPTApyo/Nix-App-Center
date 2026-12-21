//! The package index of search.nixos.org: a nixpkgs search in a fraction
//! of `nix search`'s time, and the icons and screenshots it extracts from
//! each package. Every call returns nothing when the index cannot answer.

use crate::package::Package;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::Duration;

const BACKEND: &str = "https://search.nixos.org/backend";
const FILES: &str = "https://search.nixos.org";
/// The read-only credentials the search.nixos.org page itself sends.
const AUTH: &str = "Basic YVdWU0FMWHBadjpYOGdQSG56TDUyd0ZFZWt1eHNmUTljU2g=";
/// The index answers in a fraction of this; slower means it is down.
const TIMEOUT: Duration = Duration::from_secs(3);
/// Hits a search reads at most, best scored first.
const MAX_HITS: usize = 1000;
/// Fields that make a `Package`.
const PACKAGE_FIELDS: [&str; 4] = [
    "package_attr_name",
    "package_pname",
    "package_pversion",
    "package_description",
];

/// What the index shows of a package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Media {
    pub(crate) icon_url: Option<String>,
    pub(crate) screenshot_urls: Vec<String>,
    pub(crate) screenshot_captions: Vec<Option<String>>,
}

/// nixpkgs packages whose attr, name or description contains every word,
/// the closest names first.
pub(crate) fn search(words: &[String]) -> Option<Vec<Package>> {
    let words: Vec<String> = words
        .iter()
        .map(|w| w.to_lowercase().replace(['*', '?', '\\'], ""))
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return Some(vec![]);
    }
    let contains = |field: &str, w: &str| json!({"wildcard": {field: {"value": format!("*{w}*"), "case_insensitive": true}}});
    let mut filter = vec![json!({"term": {"type": "package"}})];
    filter.extend(words.iter().map(|w| {
        json!({"bool": {"should": [
            contains("package_attr_name", w),
            contains("package_pname", w),
            contains("package_description", w),
        ]}})
    }));
    let glued = words.join("-");
    let body = json!({
        "size": MAX_HITS,
        "_source": PACKAGE_FIELDS,
        "query": {"bool": {
            "filter": filter,
            // Scores only rank which hits fit in MAX_HITS.
            "should": [
                {"term": {"package_attr_name": {"value": glued, "case_insensitive": true, "boost": 100}}},
                {"term": {"package_pname": {"value": glued, "case_insensitive": true, "boost": 50}}},
                {"prefix": {"package_attr_name": {"value": glued, "case_insensitive": true, "boost": 10}}},
                contains("package_attr_name", &glued),
            ],
        }},
    });
    Some(packages(&query(&body)?))
}

/// The packages at exactly `attrs`, case ignored.
pub(crate) fn named(attrs: &[String]) -> Option<Vec<Package>> {
    let mut out = Vec::new();
    // The index refuses a query of over 1024 clauses.
    for chunk in attrs.chunks(500) {
        let exact: Vec<Value> = chunk
            .iter()
            .map(|a| json!({"term": {"package_attr_name": {"value": a, "case_insensitive": true}}}))
            .collect();
        let body = json!({
            "size": chunk.len() * 2,
            "_source": PACKAGE_FIELDS,
            "query": {"bool": {
                "filter": [{"term": {"type": "package"}}],
                "should": exact,
                "minimum_should_match": 1,
            }},
        });
        out.extend(packages(&query(&body)?));
    }
    Some(out)
}

/// Icon and screenshots of each of `attrs` the index knows. Remembered
/// for the session: they change with the channel, not by the hour.
pub(crate) fn media(attrs: &[String]) -> HashMap<String, Media> {
    static SEEN: Mutex<BTreeMap<String, Media>> = Mutex::new(BTreeMap::new());
    let Ok(mut seen) = SEEN.lock() else {
        return HashMap::new();
    };
    let missing: Vec<&String> = attrs.iter().filter(|a| !seen.contains_key(*a)).collect();
    if !missing.is_empty() {
        let body = json!({
            "size": missing.len(),
            "_source": ["package_attr_name", "package_desktop_icons", "package_desktop_entries", "package_screenshots"],
            "query": {"bool": {"filter": [
                {"term": {"type": "package"}},
                {"terms": {"package_attr_name": missing}},
            ]}},
        });
        if let Some(found) = query(&body) {
            for a in missing {
                seen.insert(a.clone(), Media::default());
            }
            for s in hits(&found) {
                if let Some(attr) = s["package_attr_name"].as_str() {
                    seen.insert(attr.to_string(), media_of(s));
                }
            }
        }
    }
    attrs
        .iter()
        .filter_map(|a| Some((a.clone(), seen.get(a)?.clone())))
        .filter(|(_, m)| *m != Media::default())
        .collect()
}

/// Runs `body` on the index of the config's branch.
fn query(body: &Value) -> Option<Value> {
    post(&index()?, body)
}

fn post(index: &str, body: &Value) -> Option<Value> {
    crate::http::post_json_as(
        &format!("{BACKEND}/{index}/_search"),
        body,
        Some(AUTH),
        TIMEOUT,
    )
}

/// The alias of the newest index of the config's branch, found once.
fn index() -> Option<String> {
    static INDEX: Mutex<Option<String>> = Mutex::new(None);
    let mut slot = INDEX.lock().ok()?;
    if slot.is_none() {
        let branch = channel(crate::current_source().branch.as_deref());
        // Old schemas stay online under the same pattern.
        let body = json!({"size": 0, "aggs": {"idx": {"terms": {"field": "_index", "size": 50}}}});
        let found = post(&format!("latest-*-{branch}"), &body)?;
        *slot = Some(format!("latest-{}-{branch}", newest_schema(&found)?));
    }
    slot.clone()
}

/// The index channel of `branch`: a NixOS release has its own, anything
/// else follows unstable.
fn channel(branch: Option<&str>) -> String {
    let branch = branch.unwrap_or_default().trim_end_matches("-small");
    if branch.starts_with("nixos-") {
        branch.to_string()
    } else {
        "nixos-unstable".into()
    }
}

/// The highest schema among index names such as `nixos-53-26.05-<rev>`.
fn newest_schema(aggs: &Value) -> Option<u32> {
    aggs["aggregations"]["idx"]["buckets"]
        .as_array()?
        .iter()
        .filter_map(|b| {
            let name = b["key"].as_str()?.strip_prefix("nixos-")?;
            name.split('-').next()?.parse().ok()
        })
        .max()
}

fn hits(found: &Value) -> impl Iterator<Item = &Value> {
    found["hits"]["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| &h["_source"])
}

fn packages(found: &Value) -> Vec<Package> {
    let text = |s: &Value, k: &str| s[k].as_str().unwrap_or_default().to_string();
    hits(found)
        .filter_map(|s| {
            let attr = s["package_attr_name"].as_str()?.to_string();
            if !crate::package::is_plain_attr(&attr) {
                return None;
            }
            Some(Package {
                name: s["package_pname"].as_str().unwrap_or(&attr).to_string(),
                version: text(s, "package_pversion"),
                description: text(s, "package_description"),
                source: None,
                attr,
            })
        })
        .collect()
}

/// The icon of the first shown launcher, else any icon, and the screenshots
/// as their upstream originals: the index's own copies are WebP, which
/// GTK cannot decode.
fn media_of(s: &Value) -> Media {
    let icons = s["package_desktop_icons"].as_object();
    let file = s["package_desktop_entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["noDisplay"] != true)
        .filter_map(|e| e["icon"].as_str())
        .find_map(|name| icons?.get(name)?.as_str())
        .or_else(|| icons?.values().find_map(Value::as_str));
    let shots: Vec<&Value> = s["package_screenshots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["url"].as_str().is_some_and(|u| u.starts_with("https://")))
        .collect();
    Media {
        icon_url: file.map(|f| format!("{FILES}/icons/{f}")),
        screenshot_urls: shots
            .iter()
            .map(|x| x["url"].as_str().unwrap_or_default().to_string())
            .collect(),
        screenshot_captions: shots
            .iter()
            .map(|x| x["caption"].as_str().map(str::to_string))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_keep_their_channel_and_others_follow_unstable() {
        assert_eq!(channel(Some("nixos-26.05")), "nixos-26.05");
        assert_eq!(channel(Some("nixos-26.05-small")), "nixos-26.05");
        assert_eq!(channel(Some("nixos-unstable-small")), "nixos-unstable");
        assert_eq!(channel(Some("nixpkgs-unstable")), "nixos-unstable");
        assert_eq!(channel(None), "nixos-unstable");
    }

    #[test]
    fn the_newest_schema_wins() {
        let aggs = json!({"aggregations": {"idx": {"buckets": [
            {"key": "nixos-48-26.05-fd14"},
            {"key": "nixos-53-26.05-d803"},
            {"key": "nixos-52-26.05-aa01"},
        ]}}});
        assert_eq!(newest_schema(&aggs), Some(53));
        assert_eq!(newest_schema(&json!({})), None);
    }

    #[test]
    fn hits_become_packages() {
        let found = json!({"hits": {"hits": [{"_source": {
            "package_attr_name": "vlc",
            "package_pname": "vlc",
            "package_pversion": "3.0.24",
            "package_description": "Media player",
        }}, {"_source": {"package_attr_name": "kdePackages.kate"}},
        {"_source": {"package_attr_name": "x\"; rm -rf ~"}}]}});
        let p = packages(&found);
        assert_eq!(p.len(), 2);
        assert_eq!(
            (p[0].attr.as_str(), p[0].version.as_str()),
            ("vlc", "3.0.24")
        );
        assert_eq!(p[1].name, "kdePackages.kate");
    }

    #[test]
    fn the_shown_launcher_gives_the_icon() {
        let s = json!({
            "package_desktop_icons": {"a-hidden": "1.svg", "b-main": "2.png"},
            "package_desktop_entries": [
                {"icon": "a-hidden", "noDisplay": true},
                {"icon": "b-main", "noDisplay": false},
            ],
            "package_screenshots": [
                {"url": "https://example.org/shot.png", "caption": "Main window", "largeFile": "x.webp"},
                {"url": "http://example.org/plain.png"},
            ],
        });
        let m = media_of(&s);
        assert_eq!(
            m.icon_url.as_deref(),
            Some("https://search.nixos.org/icons/2.png")
        );
        assert_eq!(
            m.screenshot_urls,
            vec!["https://example.org/shot.png".to_string()]
        );
        assert_eq!(m.screenshot_captions, vec![Some("Main window".to_string())]);
    }

    #[test]
    fn any_icon_when_no_launcher_names_one() {
        let s = json!({"package_desktop_icons": {"only": "3.svg"}});
        assert_eq!(
            media_of(&s).icon_url.as_deref(),
            Some("https://search.nixos.org/icons/3.svg")
        );
        assert_eq!(media_of(&json!({})), Media::default());
    }
}
