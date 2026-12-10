// language: Rust, package: sinfhy — tauri-команды и логика подключения/отключения
use crate::coreman;
use crate::links;
use crate::proxy;
use crate::store::{self, Inner, Server};
use serde_json::{json, Value};
use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

type S<'a> = State<'a, Mutex<Inner>>;

#[tauri::command]
pub fn get_state(state: S) -> Value {
    let inner = state.lock().unwrap();
    let servers: Vec<Value> = inner
        .servers
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.name,
                "protocol": s.protocol,
                "host": s.host,
                "port": s.port,
                "ping": inner.pings.get(&s.id).cloned().flatten(),
                "active": inner.active_id.as_deref() == Some(s.id.as_str()),
            })
        })
        .collect();
    json!({
        "settings": inner.settings,
        "servers": servers,
        "active_id": inner.active_id,
        "running": inner.running,
        "core_ready": coreman::core_ready(),
        "uptime_secs": inner.started.map(|t| t.elapsed().as_secs()).unwrap_or(0),
    })
}

#[tauri::command]
pub fn add_subscription(url: String, state: S) -> Result<usize, String> {
    let url = url.trim().to_string();
    if url.is_empty() {
        return Err("пустая ссылка".into());
    }
    let client = reqwest::blocking::Client::builder()
        .user_agent("SINFHY/1.0")
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())?;
    let text = client
        .get(&url)
        .send()
        .map_err(|e| format!("не удалось скачать подписку: {e}"))?
        .error_for_status()
        .map_err(|e| format!("сервер подписки ответил ошибкой: {e}"))?
        .text()
        .map_err(|e| e.to_string())?;
    let parsed = links::parse_subscription(&text);
    if parsed.is_empty() {
        return Err("подписка не содержит поддерживаемых ссылок (vless / vmess / trojan / ss)".into());
    }
    let mut inner = state.lock().unwrap();
    inner.servers.retain(|s| s.source.as_deref() != Some(url.as_str()));
    for (link, name) in parsed {
        push_server(&mut inner, link, name, Some(url.clone()));
    }
    if inner.active_id.is_none() {
        if let Some(s) = inner.servers.first() {
            inner.active_id = Some(s.id.clone());
        }
    }
    store::save(&inner);
    Ok(inner.servers.len())
}

#[tauri::command]
pub fn add_link(link: String, state: S) -> Result<bool, String> {
    let link = link.trim().to_string();
    if link.is_empty() {
        return Err("пустая ссылка".into());
    }
    let (share, name) = links::parse_link(&link)?;
    let mut inner = state.lock().unwrap();
    let added = push_server(&mut inner, share, name, None);
    if added && inner.active_id.is_none() {
        inner.active_id = inner.servers.last().map(|s| s.id.clone());
    }
    store::save(&inner);
    Ok(added)
}

#[tauri::command]
pub fn add_free_server(link: String, state: S) -> Result<bool, String> {
    let link = link.trim().to_string();
    if link.is_empty() {
        return Err("пустая ссылка".into());
    }
    let (share, name) = links::parse_link(&link)?;
    let mut inner = state.lock().unwrap();
    let added = push_server(&mut inner, share, name, Some("free".into()));
    if added && inner.active_id.is_none() {
        inner.active_id = inner.servers.last().map(|s| s.id.clone());
    }
    store::save(&inner);
    Ok(added)
}

fn fingerprint(outbound: &Value) -> String {
    format!(
        "{}|{}|{}|{}",
        outbound["type"].as_str().unwrap_or(""),
        outbound["server"].as_str().unwrap_or(""),
        outbound["server_port"],
        outbound["uuid"]
            .as_str()
            .or_else(|| outbound["password"].as_str())
            .unwrap_or("")
    )
}

fn push_server(inner: &mut Inner, link: links::ShareLink, name: String, source: Option<String>) -> bool {
    let (host, port) = link.host_port();
    let outbound = link.to_outbound("pending");
    let fp = fingerprint(&outbound);
    if inner.servers.iter().any(|s| fingerprint(&s.outbound) == fp) {
        return false;
    }
    let tag = format!("proxy-{}", inner.servers.len());
    let mut outbound = outbound;
    outbound["tag"] = json!(tag);
    inner.servers.push(Server {
        id: format!("srv-{}", uuid::Uuid::new_v4().simple()),
        name: if name.is_empty() { format!("{host}:{port}") } else { name },
        protocol: link.protocol().to_string(),
        host,
        port,
        source,
        outbound,
    });
    true
}

const FREE_SOURCES: &[&str] = &[
    "https://raw.githubusercontent.com/Epodonios/v2ray-configs/main/Splitted-By-Protocol/vless.txt",
    "https://raw.githubusercontent.com/Epodonios/v2ray-configs/main/Splitted-By-Protocol/vmess.txt",
    "https://raw.githubusercontent.com/barry-far/V2ray-Configs/main/Splitted-By-Protocol/vless.txt",
    "https://raw.githubusercontent.com/barry-far/V2ray-Configs/main/Splitted-By-Protocol/trojan.txt",
];

const FREE_MAX_PARSED: usize = 400;
const FREE_MAX_PINGED: usize = 120;
const FREE_PING_POOL: usize = 25;
const FREE_PING_TIMEOUT_MS: u64 = 1500;

type FreeEntry = (String, links::ShareLink, String);

#[tauri::command]
pub fn free_search() -> Value {
    let handles: Vec<_> = FREE_SOURCES
        .iter()
        .map(|url| {
            let url = url.to_string();
            std::thread::spawn(move || fetch_source_links(&url))
        })
        .collect();
    let mut raw: Vec<FreeEntry> = Vec::new();
    let mut sources_ok = 0;
    for h in handles {
        if let Ok(Ok(list)) = h.join() {
            if !list.is_empty() {
                sources_ok += 1;
                raw.extend(list);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    raw.retain(|(link, _, _)| seen.insert(link.clone()));
    raw.truncate(FREE_MAX_PARSED);

    let mut parsed: Vec<FreeEntry> = Vec::new();
    let mut seen_fp = std::collections::HashSet::new();
    for (link, share, name) in raw {
        let outbound = share.to_outbound("x");
        let fp = format!(
            "{}|{}|{}|{}",
            outbound["type"].as_str().unwrap_or(""),
            outbound["server"].as_str().unwrap_or(""),
            outbound["server_port"],
            outbound["uuid"]
                .as_str()
                .or_else(|| outbound["password"].as_str())
                .unwrap_or("")
        );
        if seen_fp.insert(fp) {
            parsed.push((link, share, name));
        }
    }
    let found = parsed.len();
    parsed.truncate(FREE_MAX_PINGED);

    let mut pings: Vec<Option<u32>> = vec![None; parsed.len()];
    for chunk_start in (0..parsed.len()).step_by(FREE_PING_POOL) {
        let chunk: Vec<(usize, String, u16)> = parsed
            [chunk_start..(chunk_start + FREE_PING_POOL).min(parsed.len())]
            .iter()
            .enumerate()
            .map(|(j, (_, share, _))| {
                let (h, p) = share.host_port();
                (chunk_start + j, h, p)
            })
            .collect();
        let handles: Vec<_> = chunk
            .into_iter()
            .map(|(i, h, p)| {
                std::thread::spawn(move || (i, free_tcp_ping(&h, p, FREE_PING_TIMEOUT_MS)))
            })
            .collect();
        for h in handles {
            if let Ok((i, ms)) = h.join() {
                pings[i] = ms;
            }
        }
    }

    let servers: Vec<Value> = parsed
        .iter()
        .enumerate()
        .map(|(i, (link, share, name))| {
            let (host, port) = share.host_port();
            json!({
                "name": if name.is_empty() { format!("{host}:{port}") } else { name.clone() },
                "protocol": share.protocol(),
                "host": host,
                "port": port,
                "ping": pings[i],
                "link": link,
            })
        })
        .collect();
    json!({ "sources_ok": sources_ok, "found": found, "servers": servers })
}

fn fetch_source_links(url: &str) -> Result<Vec<FreeEntry>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("SINFHY/1.0")
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let text = client
        .get(url)
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok((share, name)) = links::parse_link(line) {
            out.push((line.to_string(), share, name));
        }
    }
    Ok(out)
}

fn free_tcp_ping(host: &str, port: u16, timeout_ms: u64) -> Option<u32> {
    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;
    let start = Instant::now();
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms))
        .is_ok()
        .then(|| start.elapsed().as_millis() as u32)
}

#[tauri::command]
pub fn delete_server(app: AppHandle, id: String, state: S) -> Result<(), String> {
    let was_active;
    {
        let mut inner = state.lock().unwrap();
        inner.servers.retain(|s| s.id != id);
        inner.pings.remove(&id);
        was_active = inner.active_id.as_deref() == Some(id.as_str());
        if was_active {
            inner.active_id = inner.servers.first().map(|s| s.id.clone());
        }
        store::save(&inner);
    }
    if was_active {
        do_disconnect(&app)?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_active(app: AppHandle, id: String, state: S) -> Result<(), String> {
    {
        let mut inner = state.lock().unwrap();
        if !inner.servers.iter().any(|s| s.id == id) {
            return Err("сервер не найден".into());
        }
        inner.active_id = Some(id);
        store::save(&inner);
    }
    let running = state.lock().unwrap().running;
    if running {
        do_disconnect(&app)?;
        do_connect(&app)?;
    }
    Ok(())
}

#[tauri::command]
pub fn ping_server(id: String, state: S) -> Option<u32> {
    let (host, port) = {
        let inner = state.lock().unwrap();
        let s = inner.servers.iter().find(|s| s.id == id)?;
        (s.host.clone(), s.port)
    };
    let ms = tcp_ping(&host, port);
    let mut inner = state.lock().unwrap();
    inner.pings.insert(id, ms);
    ms
}

#[tauri::command]
pub fn ping_all(state: S) {
    let targets: Vec<(String, String, u16)> = {
        let inner = state.lock().unwrap();
        inner
            .servers
            .iter()
            .map(|s| (s.id.clone(), s.host.clone(), s.port))
            .collect()
    };
    let results: Vec<(String, Option<u32>)> = targets
        .into_iter()
        .map(|(id, host, port)| std::thread::spawn(move || (id.clone(), tcp_ping(&host, port))))
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap_or_else(|_| (String::new(), None)))
        .filter(|(id, _)| !id.is_empty())
        .collect();
    let mut inner = state.lock().unwrap();
    for (id, ms) in results {
        inner.pings.insert(id, ms);
    }
}

fn tcp_ping(host: &str, port: u16) -> Option<u32> {
    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;
    let start = Instant::now();
    TcpStream::connect_timeout(&addr, Duration::from_millis(2500))
        .is_ok()
        .then(|| start.elapsed().as_millis() as u32)
}

pub fn do_connect(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Mutex<Inner>>();
    {
        let inner = state.lock().unwrap();
        if inner.running {
            return Ok(());
        }
    }
    let (id, server, settings) = {
        let inner = state.lock().unwrap();
        let id = inner
            .active_id
            .clone()
            .or_else(|| inner.servers.first().map(|s| s.id.clone()))
            .ok_or("нет серверов — добавьте подписку или ссылку")?;
        let server = inner
            .servers
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or("сервер не найден")?;
        (id, server, inner.settings.clone())
    };
    if !coreman::core_ready() {
        let _ = app.emit("core-status", "downloading");
        coreman::download_core().map_err(|e| format!("не удалось скачать ядро: {e}"))?;
        let _ = app.emit("core-status", "ready");
    }
    let cfg = coreman::build_config(&server.outbound, settings.mixed_port);
    let cfg_path = store::config_dir().join("config.json");
    std::fs::write(&cfg_path, serde_json::to_string_pretty(&cfg).unwrap_or_default())
        .map_err(|e| e.to_string())?;
    let mut child = coreman::spawn_core(&cfg_path).map_err(|e| e.to_string())?;
    let up = coreman::wait_port(settings.mixed_port, &mut child, 50).map_err(|e| e.to_string())?;
    if !up {
        let _ = child.kill();
        return Err("ядро не открыло порт — проверьте сервер".into());
    }
    proxy::set_proxy(settings.mixed_port)?;
    let mut inner = state.lock().unwrap();
    inner.child = Some(child);
    inner.running = true;
    inner.active_id = Some(id);
    inner.started = Some(Instant::now());
    inner.total_up = 0;
    inner.total_down = 0;
    inner.last_sample = None;
    store::save(&inner);
    let _ = app.emit("status-changed", true);
    Ok(())
}

pub fn do_disconnect(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Mutex<Inner>>();
    let mut inner = state.lock().unwrap();
    if let Some(mut child) = inner.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    if inner.running {
        inner.running = false;
        inner.started = None;
        inner.last_sample = None;
        proxy::clear_proxy();
        store::save(&inner);
        let _ = app.emit("status-changed", false);
    }
    Ok(())
}

#[tauri::command]
pub fn connect(app: AppHandle) -> Result<(), String> {
    do_connect(&app)
}

#[tauri::command]
pub fn disconnect(app: AppHandle) -> Result<(), String> {
    do_disconnect(&app)
}

#[tauri::command]
pub fn get_traffic(state: S) -> Value {
    let running = state.lock().unwrap().running;
    if !running {
        return json!({"up": 0, "down": 0, "total_up": 0, "total_down": 0, "uptime_secs": 0});
    }
    let rate = fetch_traffic_rate().unwrap_or((0, 0));
    let mut inner = state.lock().unwrap();
    let now = Instant::now();
    if let Some(last) = inner.last_sample {
        let dt = now.duration_since(last).as_secs_f64().min(5.0);
        inner.total_up += (rate.0 as f64 * dt) as u64;
        inner.total_down += (rate.1 as f64 * dt) as u64;
    }
    inner.last_sample = Some(now);
    json!({
        "up": rate.0,
        "down": rate.1,
        "total_up": inner.total_up,
        "total_down": inner.total_down,
        "uptime_secs": inner.started.map(|t| t.elapsed().as_secs()).unwrap_or(0),
    })
}

fn fetch_traffic_rate() -> Option<(u64, u64)> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .ok()?;
    let mut resp = client
        .get(format!("http://127.0.0.1:{}/traffic", coreman::CLASH_PORT))
        .send()
        .ok()?;
    let mut buf = [0u8; 256];
    let n = resp.read(&mut buf).ok()?;
    let v: Value = serde_json::from_str(String::from_utf8_lossy(&buf[..n]).trim()).ok()?;
    Some((v["up"].as_u64().unwrap_or(0), v["down"].as_u64().unwrap_or(0)))
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    mixed_port: u16,
    auto_connect: bool,
    auto_free: bool,
    theme: String,
    state: S,
) -> Result<(), String> {
    if !(1024..=65535).contains(&mixed_port) {
        return Err("порт должен быть в диапазоне 1024–65535".into());
    }
    if !["dark", "light", "ocean"].contains(&theme.as_str()) {
        return Err("неизвестная тема".into());
    }
    let mut inner = state.lock().unwrap();
    let port_changed = inner.settings.mixed_port != mixed_port;
    inner.settings.mixed_port = mixed_port;
    inner.settings.auto_connect = auto_connect;
    inner.settings.auto_free = auto_free;
    inner.settings.theme = theme;
    store::save(&inner);
    drop(inner);
    if port_changed {
        let running = state.lock().unwrap().running;
        if running {
            do_disconnect(&app)?;
            do_connect(&app)?;
        }
    }
    Ok(())
}
