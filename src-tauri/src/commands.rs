// language: Rust, package: sinfhy — tauri-команды и логика подключения/отключения
use crate::coreman;
use crate::links;
use crate::proxy;
use crate::store::{self, Inner, Server};
use crate::tray;
use serde_json::{json, Value};
use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

type S<'a> = State<'a, Mutex<Inner>>;

#[tauri::command]
pub fn window_ctrl(app: AppHandle, action: String) -> Result<(), String> {
    let win = app.get_webview_window("main").ok_or("окно не найдено")?;
    match action.as_str() {
        "min" => win.minimize().map_err(|e| e.to_string()),
        "max" => {
            if win.is_maximized().unwrap_or(false) {
                win.unmaximize()
            } else {
                win.maximize()
            }
            .map_err(|e| e.to_string())
        }
        "hide" => win.hide().map_err(|e| e.to_string()),
        _ => Err("неизвестное действие".into()),
    }
}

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
        "pinned": inner.pinned.iter().cloned().collect::<Vec<_>>(),
        "running": inner.running,
        "core_ready": coreman::core_ready(),
        "uptime_secs": inner.started.map(|t| t.elapsed().as_secs()).unwrap_or(0),
        "lifetime_up": inner.lifetime_up,
        "lifetime_down": inner.lifetime_down,
    })
}

#[tauri::command]
pub fn toggle_pin(id: String, state: S) {
    let mut inner = state.lock().unwrap();
    if !inner.pinned.remove(&id) {
        inner.pinned.insert(id);
    }
    store::save(&inner);
}

#[tauri::command]
pub fn accept_tos(state: S) {
    let mut inner = state.lock().unwrap();
    inner.settings.tos_accepted = true;
    store::save(&inner);
}

#[tauri::command]
pub fn check_updates() -> Value {
    let current = env!("CARGO_PKG_VERSION");
    let client = match reqwest::blocking::Client::builder()
        .user_agent("SINFHY/1.0")
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(c) => c,
        Err(_) => return json!({"has_update": false, "current": current}),
    };
    let resp = client
        .get("https://api.github.com/repos/gulenkokosta761-ai/SINFHY/releases/latest")
        .send();
    if let Ok(resp) = resp {
        if let Ok(v) = resp.json::<Value>() {
            let latest = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
            let has = !latest.is_empty() && latest != current;
            return json!({"has_update": has, "current": current, "latest": latest, "url": v["html_url"].as_str().unwrap_or("")});
        }
    }
    json!({"has_update": false, "current": current})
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
    "https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Protocols/vless.txt",
    "https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Protocols/vmess.txt",
    "https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Protocols/trojan.txt",
    "https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Protocols/ss.txt",
    "https://raw.githubusercontent.com/mahdibland/V2RayAggregator/master/Eternity.txt",
    "https://raw.githubusercontent.com/MatinGhanbari/v2ray-configs/main/subscriptions/v2ray/all_sub.txt",
    "https://raw.githubusercontent.com/0xRadikal/Free-v2ray-Configs/main/all/configs.txt",
    "https://raw.githubusercontent.com/0xRadikal/Free-v2ray-Configs/main/fast/configs.txt",
    "https://raw.githubusercontent.com/0xRadikal/Free-v2ray-Configs/main/protocols/happ.txt",
    "https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Subscriptions/Sub1.txt",
    "https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Subscriptions/Sub2.txt",
];

const FREE_MAX_PARSED: usize = 2000;
const FREE_MAX_PINGED: usize = 300;
const FREE_PING_POOL: usize = 30;
const FREE_PING_TIMEOUT_MS: u64 = 1500;

type FreeEntry = (String, links::ShareLink, String);

#[tauri::command]
pub fn free_search() -> Value {
    let handles: Vec<_> = FREE_SOURCES
        .iter()
        .map(|url| {
            let url = url.to_string();
            std::thread::spawn(move || (url.clone(), fetch_source_links(&url)))
        })
        .collect();
    let mut raw: Vec<FreeEntry> = Vec::new();
    let mut source_errors: Vec<Value> = Vec::new();
    for h in handles {
        match h.join() {
            Ok((url, Ok(list))) => {
                if list.is_empty() {
                    source_errors.push(json!({"source": short_source(&url), "error": "пустой список"}));
                } else {
                    raw.extend(list);
                }
            }
            Ok((url, Err(e))) => source_errors.push(json!({"source": short_source(&url), "error": e})),
            Err(_) => {}
        }
    }
    let sources_ok = FREE_SOURCES.len().saturating_sub(source_errors.len());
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
    json!({ "sources_ok": sources_ok, "sources_total": FREE_SOURCES.len(), "source_errors": source_errors, "found": found, "servers": servers })
}

fn short_source(url: &str) -> String {
    url.split('/')
        .nth(3)
        .unwrap_or(url)
        .to_string()
}

fn fetch_source_links(url: &str) -> Result<Vec<FreeEntry>, String> {
    let body = match fetch_text(url) {
        Ok(t) if !t.trim().is_empty() => t,
        _ => {
            let mirror = jsdelivr_mirror(url).ok_or_else(|| "источник недоступен".to_string())?;
            fetch_text(&mirror).map_err(|e| format!("зеркало: {e}"))?
        }
    };
    let mut out = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok((share, name)) = links::parse_link(line) {
            out.push((line.to_string(), share, name));
        }
    }
    if out.is_empty() {
        let _ = try_parse_base64_body(&body, &mut out);
    }
    Ok(out)
}

fn jsdelivr_mirror(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://raw.githubusercontent.com/")?;
    let mut parts = rest.splitn(4, '/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    let branch = parts.next()?;
    let path = parts.next()?;
    Some(format!(
        "https://cdn.jsdelivr.net/gh/{owner}/{repo}@{branch}/{path}"
    ))
}

fn fetch_text(url: &str) -> Result<String, String> {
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
    Ok(text)
}

fn try_parse_base64_body(body: &str, out: &mut Vec<FreeEntry>) -> Result<(), String> {
    use base64::Engine;
    let cleaned: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(&cleaned)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(&cleaned))
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8(decoded).map_err(|e| e.to_string())?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok((share, name)) = links::parse_link(line) {
            out.push((line.to_string(), share, name));
        }
    }
    Ok(())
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
        let server = if inner.settings.auto_fastest {
            let best = inner
                .servers
                .iter()
                .filter_map(|s| inner.pings.get(&s.id).cloned().flatten().map(|p| (p, s)))
                .min_by_key(|(p, _)| *p)
                .map(|(_, s)| s.clone());
            best.or_else(|| inner.servers.iter().find(|s| s.id == id).cloned())
                .ok_or("сервер не найден")?
        } else {
            inner
                .servers
                .iter()
                .find(|s| s.id == id)
                .cloned()
                .ok_or("сервер не найден")?
        };
        (server.id.clone(), server, inner.settings.clone())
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
    let up = match coreman::wait_port(settings.mixed_port, &mut child, 50) {
        Ok(up) => up,
        Err(e) => {
            let tail = coreman::core_log_tail(5);
            let _ = child.kill();
            let detail = if tail.is_empty() {
                String::new()
            } else {
                format!("\nЛог ядра:\n{tail}")
            };
            return Err(format!("{e}{detail}"));
        }
    };
    if !up {
        let _ = child.kill();
        return Err("ядро не открыло порт — проверьте сервер".into());
    }
    if settings.proxy_mode == "system" {
        proxy::set_proxy(settings.mixed_port)?;
    }
    let mut inner = state.lock().unwrap();
    inner.child = Some(child);
    inner.running = true;
    inner.active_id = Some(id);
    inner.started = Some(Instant::now());
    inner.total_up = 0;
    inner.total_down = 0;
    inner.last_sample = None;
    inner.child_died = false;
    store::save(&inner);
    drop(inner);
    tray::set_status(app, true);
    let _ = app.emit("status-changed", true);

    let watch_handle = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            let state = watch_handle.state::<Mutex<Inner>>();
            let mut inner = state.lock().unwrap();
            if !inner.running {
                break;
            }
            match inner.child.as_mut().map(|c| c.try_wait()) {
                Some(Ok(Some(_))) => {
                    inner.child = None;
                    inner.running = false;
                    inner.started = None;
                    inner.last_sample = None;
                    if inner.settings.proxy_mode == "system" {
                        proxy::clear_proxy();
                    }
                    inner.child_died = true;
                    store::save(&inner);
                    drop(inner);
                    let _ = watch_handle.emit("status-changed", false);
                    let _ = watch_handle.emit("core-status", "crashed");
                    break;
                }
                Some(Ok(None)) => {}
                _ => break,
            }
        }
    });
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
        inner.lifetime_up += inner.total_up;
        inner.lifetime_down += inner.total_down;
        inner.running = false;
        inner.started = None;
        inner.last_sample = None;
        if inner.settings.proxy_mode == "system" {
            proxy::clear_proxy();
        }
        store::save(&inner);
        tray::set_status(app, false);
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

const ADS_URL: &str = "https://raw.githubusercontent.com/gulenkokosta761-ai/SINFHY/main/docs/ads.json";
pub const ADS_CATEGORIES: &[&str] = &["vpn", "sinfhy", "partners"];

#[tauri::command]
pub fn fetch_ads(state: S) -> Result<Value, String> {
    let optin: Vec<String> = state.lock().unwrap().settings.ads_optin.clone();
    if optin.is_empty() {
        return Ok(json!({"enabled": false, "items": []}));
    }
    let client = reqwest::blocking::Client::builder()
        .user_agent("SINFHY/1.0")
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let text = client
        .get(ADS_URL)
        .send()
        .map_err(|e| format!("не удалось загрузить объявления: {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .map_err(|e| e.to_string())?;
    let all: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let items: Vec<Value> = all
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|it| optin.contains(&it["category"].as_str().unwrap_or("").to_string()))
                .filter(|it| match it["paid_until"].as_str() {
                    Some(ts) => chrono_like_parse(ts).map(|until| until >= now).unwrap_or(false),
                    None => false,
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"enabled": true, "items": items}))
}

fn chrono_like_parse(iso: &str) -> Option<u64> {
    let date = iso.split('T').next()?;
    let mut parts = date.split('-');
    let y: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let d: f64 = parts.next()?.parse().ok()?;
    let days = (y - 1970.0) * 365.2425 + (m - 1.0) * 30.44 + d - 1.5;
    if days < 0.0 {
        return None;
    }
    Some((days * 86400.0) as u64)
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    mixed_port: u16,
    auto_connect: bool,
    auto_free: bool,
    auto_fastest: bool,
    proxy_mode: String,
    theme: String,
    ads_optin: Vec<String>,
    state: S,
) -> Result<(), String> {
    if !(1024..=65535).contains(&mixed_port) {
        return Err("порт должен быть в диапазоне 1024–65535".into());
    }
    if !["dark", "light", "ocean"].contains(&theme.as_str()) {
        return Err("неизвестная тема".into());
    }
    if !["system", "manual"].contains(&proxy_mode.as_str()) {
        return Err("неизвестный режим прокси".into());
    }
    for c in &ads_optin {
        if !ADS_CATEGORIES.contains(&c.as_str()) {
            return Err(format!("неизвестная категория объявлений: {c}"));
        }
    }
    let mut inner = state.lock().unwrap();
    let port_changed = inner.settings.mixed_port != mixed_port;
    inner.settings.mixed_port = mixed_port;
    inner.settings.auto_connect = auto_connect;
    inner.settings.auto_free = auto_free;
    inner.settings.auto_fastest = auto_fastest;
    inner.settings.proxy_mode = proxy_mode;
    inner.settings.theme = theme;
    inner.settings.ads_optin = ads_optin;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsdelivr_mirror_shape() {
        assert_eq!(
            jsdelivr_mirror("https://raw.githubusercontent.com/SoliSpirit/v2ray-configs/main/Protocols/vless.txt").unwrap(),
            "https://cdn.jsdelivr.net/gh/SoliSpirit/v2ray-configs@main/Protocols/vless.txt"
        );
        assert!(jsdelivr_mirror("https://example.com/x.txt").is_none());
    }

    #[test]
    #[ignore]
    fn live_sources_parse_many() {
        for url in FREE_SOURCES {
            if let Ok(list) = fetch_source_links(url) {
                println!("{}: {} ссылок", url, list.len());
                if list.len() > 50 { return; }
            }
        }
        panic!("ни один источник не отдал больше 50 ссылок");
    }
}
