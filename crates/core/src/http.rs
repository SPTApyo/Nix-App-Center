//! HTTP calls with a timeout. JSON helpers return `None` on failure.

use std::io::Read;
use std::time::Duration;

/// Timeout of every JSON request.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(6);

/// Names the app to the services it calls, as nixsoftware.org asks.
const USER_AGENT: &str = concat!(
    "nix-app-center/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/SPTApyo/nix-app-center)"
);

/// GET `url` as a reader; callers cap its size with `take`.
pub(crate) fn get(url: &str, timeout: Duration) -> Result<ureq::BodyReader<'static>, ureq::Error> {
    let resp = ureq::get(url)
        .config()
        .timeout_global(Some(timeout))
        .build()
        .header("User-Agent", USER_AGENT)
        .call()?;
    Ok(resp.into_body().into_with_config().limit(u64::MAX).reader())
}

/// True when `url` answers HEAD with a success status.
pub fn exists(url: &str) -> bool {
    ureq::head(url)
        .config()
        .timeout_global(Some(TIMEOUT))
        .build()
        .header("User-Agent", USER_AGENT)
        .call()
        .is_ok()
}

pub(crate) fn get_json(url: &str) -> Option<serde_json::Value> {
    let mut text = String::new();
    get(url, TIMEOUT)
        .ok()?
        .take(50 * 1024 * 1024)
        .read_to_string(&mut text)
        .ok()?;
    serde_json::from_str(&text).ok()
}

pub(crate) fn post_json(url: &str, body: &serde_json::Value) -> Option<serde_json::Value> {
    post_json_as(url, body, None, TIMEOUT)
}

/// POST `body` to `url`, sending `auth` as the Authorization header.
pub(crate) fn post_json_as(
    url: &str,
    body: &serde_json::Value,
    auth: Option<&str>,
    timeout: Duration,
) -> Option<serde_json::Value> {
    let mut req = ureq::post(url)
        .config()
        .timeout_global(Some(timeout))
        .build()
        .header("User-Agent", USER_AGENT)
        .header("Content-Type", "application/json");
    if let Some(auth) = auth {
        req = req.header("Authorization", auth);
    }
    let resp = req.send(body.to_string()).ok()?;
    serde_json::from_str(&resp.into_body().read_to_string().ok()?).ok()
}
