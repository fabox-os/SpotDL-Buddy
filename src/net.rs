//! Shared HTTP helpers (proxy aware).
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::sync::RwLock;
use std::time::Duration;

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/104.0.0.0 Safari/537.36";

static PROXY: RwLock<Option<String>> = RwLock::new(None);

pub fn set_proxy(proxy: Option<&str>) -> Result<()> {
    if let Some(p) = proxy {
        let re = regex::Regex::new(r"^(http|https)://(?:(\w+)(?::(\w+))?@)?((?:\d{1,3})(?:\.\d{1,3}){3})(?::(\d{1,5}))?$")?;
        if !re.is_match(p) {
            return Err(anyhow!("Invalid proxy server: {p}"));
        }
        log::info!("Setting proxy server: {p}");
    }
    *PROXY.write().unwrap() = proxy.map(str::to_string);
    Ok(())
}

pub fn proxy() -> Option<String> {
    PROXY.read().unwrap().clone()
}

pub fn agent() -> ureq::Agent {
    let mut b = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(40));
    if let Some(p) = proxy() {
        // ureq only speaks plain HTTP to the proxy itself
        let p = p.split("://").nth(1).unwrap_or(&p).to_string();
        if let Ok(p) = ureq::Proxy::new(p) {
            b = b.proxy(p);
        }
    }
    b.build()
}

pub fn get(url: &str) -> ureq::Request {
    agent().get(url).set("User-Agent", UA)
}

pub fn text(url: &str) -> Result<String> {
    Ok(get(url).call()?.into_string()?)
}

pub fn json(url: &str) -> Result<Value> {
    Ok(get(url).call()?.into_json()?)
}

pub fn bytes(url: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut get(url).call()?.into_reader(), &mut out)?;
    Ok(out)
}
