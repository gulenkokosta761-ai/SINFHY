// language: Rust, package: sinfhy — состояние приложения и сохранение на диск
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub mixed_port: u16,
    pub auto_connect: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub auto_free: bool,
}

fn default_theme() -> String {
    "dark".into()
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mixed_port: 2080,
            auto_connect: false,
            theme: default_theme(),
            auto_free: true,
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
    pub active_id: Option<String>,
    pub running: bool,
    pub started: Option<Instant>,
    pub total_up: u64,
    pub total_down: u64,
    pub last_sample: Option<Instant>,
    pub child: Option<std::process::Child>,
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

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    servers: Vec<Server>,
    #[serde(default)]
    active_id: Option<String>,
}

pub fn load_inner() -> Inner {
    let stored = fs::read_to_string(state_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Stored>(&s).ok())
        .unwrap_or_default();
    Inner {
        settings: stored.settings,
        servers: stored.servers,
        pings: HashMap::new(),
        active_id: stored.active_id,
        running: false,
        started: None,
        total_up: 0,
        total_down: 0,
        last_sample: None,
        child: None,
    }
}

pub fn save(inner: &Inner) {
    let stored = Stored {
        settings: inner.settings.clone(),
        servers: inner.servers.clone(),
        active_id: inner.active_id.clone(),
    };
    if let Ok(s) = serde_json::to_string_pretty(&stored) {
        let _ = fs::write(state_file(), s);
    }
}
