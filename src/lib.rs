//! Lightweight Rust SDK for [AlertOnDown.com](https://alertondown.com) — global multi-ASN
//! uptime monitoring, dead-man's-switch cron heartbeats, deploy markers, and free edge diagnostics.

use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub const DEFAULT_BASE_URL: &str = "https://alertondown.com";
pub const SDK_VERSION: &str = "1.0.0";

/// Dead-man's-switch cron heartbeat helper (`/start`, success `durationMs`, `/fail`).
#[derive(Debug, Clone)]
pub struct Heartbeat {
    hb_url: String,
    swallow_errors: bool,
    timeout: Duration,
}

impl Heartbeat {
    /// Construct from either a raw token (`hb_...`) or full URL (`https://alertondown.com/hb/...`).
    pub fn new(token_or_url: &str) -> Self {
        Self::with_base_url(token_or_url, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(token_or_url: &str, base_url: &str) -> Self {
        let trimmed = token_or_url.trim().trim_end_matches('/');
        let hb_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("{}/hb/{}", base_url.trim_end_matches('/'), trimmed)
        };
        Self {
            hb_url,
            swallow_errors: true,
            timeout: Duration::from_secs(10),
        }
    }

    pub fn url(&self) -> &str {
        &self.hb_url
    }

    pub fn swallow_errors(mut self, swallow: bool) -> Self {
        self.swallow_errors = swallow;
        self
    }

    fn send(&self, suffix: &str, payload: Value) -> Result<(), String> {
        let url = format!("{}{}", self.hb_url, suffix);
        let res = ureq::post(&url)
            .timeout(self.timeout)
            .set("User-Agent", &format!("alertondown-rs/{}", SDK_VERSION))
            .send_json(payload);
        match res {
            Ok(_) => Ok(()),
            Err(err) if self.swallow_errors => {
                let _ = err;
                Ok(())
            }
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn start(&self) -> Result<(), String> {
        self.send("/start", json!({ "status": "start" }))
    }

    pub fn ping(&self, duration_ms: Option<u128>) -> Result<(), String> {
        let mut payload = json!({ "status": "ok", "exitCode": 0 });
        if let Some(ms) = duration_ms {
            payload["durationMs"] = json!(ms.max(1));
        }
        self.send("", payload)
    }

    pub fn fail(&self, exit_code: i32, duration_ms: Option<u128>, message: Option<&str>) -> Result<(), String> {
        let code = if exit_code == 0 { 1 } else { exit_code };
        let mut payload = json!({ "status": "fail", "exitCode": code });
        if let Some(ms) = duration_ms {
            payload["durationMs"] = json!(ms.max(1));
        }
        if let Some(msg) = message {
            let truncated: String = msg.chars().take(500).collect();
            payload["message"] = json!(truncated);
        }
        self.send("/fail", payload)
    }

    /// Execute `f` while automatically reporting `/start`, `durationMs` on `Ok`, or `/fail` on `Err`.
    pub fn wrap<T, E: std::fmt::Display, F: FnOnce() -> Result<T, E>>(&self, f: F) -> Result<T, E> {
        let _ = self.start();
        let started = Instant::now();
        match f() {
            Ok(val) => {
                let _ = self.ping(Some(started.elapsed().as_millis().max(1)));
                Ok(val)
            }
            Err(err) => {
                let msg = err.to_string();
                let _ = self.fail(1, Some(started.elapsed().as_millis().max(1)), Some(&msg));
                Err(err)
            }
        }
    }
}

/// REST v1 & zero-signup free diagnostics client for AlertOnDown.com.
#[derive(Debug, Clone)]
pub struct Client {
    api_key: String,
    base_url: String,
    timeout: Duration,
}

impl Client {
    pub fn new(api_key: impl Into<String>) -> Self {
        let raw = api_key.into();
        let key = if raw.trim().is_empty() {
            std::env::var("ALERTONDOWN_API_KEY").unwrap_or_default()
        } else {
            raw
        };
        Self {
            api_key: key.trim().to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(15),
        }
    }

    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into().trim_end_matches('/').to_string();
        self
    }

    pub fn record_deploy(&self, title: &str, version: Option<&str>, environment: &str) -> Result<Value, String> {
        if self.api_key.is_empty() {
            return Err("Missing AlertOnDown API key".to_string());
        }
        let mut body = json!({ "title": title, "environment": environment });
        if let Some(v) = version {
            body["version"] = json!(v);
        }
        ureq::post(&format!("{}/api/v1/deploys", self.base_url))
            .timeout(self.timeout)
            .set("Authorization", &format!("Bearer {}", self.api_key))
            .set("User-Agent", &format!("alertondown-rs/{}", SDK_VERSION))
            .send_json(body)
            .map_err(|e| e.to_string())?
            .into_json::<Value>()
            .map_err(|e| e.to_string())
    }

    /// Run a zero-signup diagnostic ("http", "ssl", "dns", "blacklist", "headers", "redirects", "api").
    pub fn check_tool(&self, mode: &str, target: &str) -> Result<Value, String> {
        ureq::post(&format!("{}/api/v1/tools/check", self.base_url))
            .timeout(self.timeout)
            .set("User-Agent", &format!("alertondown-rs/{}", SDK_VERSION))
            .send_json(json!({ "mode": mode, "target": target }))
            .map_err(|e| e.to_string())?
            .into_json::<Value>()
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_token_and_full_url() {
        let h1 = Heartbeat::new("hb_rust_job");
        assert_eq!(h1.url(), "https://alertondown.com/hb/hb_rust_job");
        let h2 = Heartbeat::new("https://alertondown.com/hb/hb_custom/");
        assert_eq!(h2.url(), "https://alertondown.com/hb/hb_custom");
    }

    #[test]
    fn client_requires_api_key_for_deploy() {
        let c = Client::new("");
        let res = c.record_deploy("v1", None, "production");
        assert!(res.is_err());
    }
}
