// language: Rust, package: sinfhy — состояние приложения: шифрование (DPAPI) и сохранение
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use crate::dpapi;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub mixed_port: u16,
    pub auto_connect: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub auto_free: bool,
    #[serde(default = "default_proxy_mode")]
    pub proxy_mode: String,
    #[serde(default)]
    pub auto_fastest: bool,
    #[serde(default)]
    pub tos_accepted: bool,
    #[serde(default)]
    pub ads_optin: Vec<String>,
}

fn default_theme() -> String {
    "dark".into()
}
fn default_true() -> bool {
    true
}
fn default_proxy_mode() -> String {
    "system".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mixed_port: 2080,
            auto_connect: false,
            theme: default_theme(),
            auto_free: true,
            proxy_mode: default_proxy_mode(),
            auto_fastest: false,
            tos_accepted: false,
            ads_optin: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub source: Option<String>,
    pub outbound: Value,
}

pub struct Inner {
    pub settings: Settings,
    pub servers: Vec<Server>,
    pub pings: HashMap<String, Option<u32>>,
    pub pinned: HashSet<String>,
    pub active_id: Option<String>,
    pub running: bool,
    pub started: Option<Instant>,
    pub total_up: u64,
    pub total_down: u64,
    pub last_sample: Option<Instant>,
    pub lifetime_up: u64,
    pub lifetime_down: u64,
    pub child: Option<std::process::Child>,
    pub child_died: bool,
}

pub fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("sinfhy");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn state_file() -> PathBuf {
    config_dir().join("state.json")
}

pub fn state_file_encrypted() -> PathBuf {
    config_dir().join("state.bin")
}

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    servers: Vec<Server>,
    #[serde(default)]
    active_id: Option<String>,
    #[serde(default)]
    pinned: HashSet<String>,
    #[serde(default)]
    lifetime_up: u64,
    #[serde(default)]
    lifetime_down: u64,
}

pub fn load_inner() -> Inner {
    let mut stored = None;

    if let Ok(encoded) = fs::read_to_string(state_file_encrypted()) {
        if let Some(plain) = dpapi::decrypt(encoded.trim()) {
            stored = serde_json::from_str::<Stored>(&plain).ok();
        }
    }

    if stored.is_none() {
        if let Ok(s) = fs::read_to_string(state_file()) {
            stored = serde_json::from_str::<Stored>(&s).ok();
            if stored.is_some() {
                let _ = fs::remove_file(state_file());
            }
        }
    }

    let stored = stored.unwrap_or_default();
    Inner {
        settings: stored.settings,
        servers: stored.servers,
        pings: HashMap::new(),
        pinned: stored.pinned,
        active_id: stored.active_id,
        running: false,
        started: None,
        total_up: 0,
        total_down: 0,
        last_sample: None,
        lifetime_up: stored.lifetime_up,
        lifetime_down: stored.lifetime_down,
        child: None,
        child_died: false,
    }
}

pub fn save(inner: &Inner) {
    let stored = Stored {
        settings: inner.settings.clone(),
        servers: inner.servers.clone(),
        active_id: inner.active_id.clone(),
        pinned: inner.pinned.clone(),
        lifetime_up: inner.lifetime_up,
        lifetime_down: inner.lifetime_down,
    };
    if let Ok(plain) = serde_json::to_string(&stored) {
        if let Some(encoded) = dpapi::encrypt(&plain) {
            let _ = fs::write(state_file_encrypted(), encoded);
            return;
        }
        let _ = fs::write(state_file(), serde_json::to_string_pretty(&stored).unwrap_or_default());
    }
}
