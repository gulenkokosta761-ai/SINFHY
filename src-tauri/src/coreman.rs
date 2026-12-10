// language: Rust, package: sinfhy — ядро sing-box: скачивание, генерация конфига, запуск
use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};
use std::io::{Cursor, Read};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::store;

pub const CORE_VERSION: &str = "1.10.7";
pub const CLASH_PORT: u16 = 9097;

pub fn core_path() -> PathBuf {
    store::config_dir()
        .join("core")
        .join(if cfg!(windows) { "sing-box.exe" } else { "sing-box" })
}

pub fn core_ready() -> bool {
    core_path().exists()
}

fn platform_slug() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "windows-amd64"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "windows-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "darwin-arm64"
    } else if cfg!(target_os = "macos") {
        "darwin-amd64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-arm64"
    } else {
        "linux-amd64"
    }
}

pub fn download_core() -> Result<()> {
    if cfg!(target_os = "linux") {
        return Err(anyhow!("автозагрузка ядра под linux не поддерживается"));
    }
    let slug = platform_slug();
    let path = format!("SagerNet/sing-box/releases/download/v{}/sing-box-{}-{}.zip", CORE_VERSION, CORE_VERSION, slug);
    let mirrors = [
        format!("https://github.com/{path}"),
        format!("https://gh-proxy.com/https://github.com/{path}"),
        format!("https://ghfast.top/https://github.com/{path}"),
        format!("https://ghproxy.net/https://github.com/{path}"),
    ];
    let mut last_err = String::from("нет доступных зеркал");
    for url in &mirrors {
        match try_download_core(url) {
            Ok(()) => return Ok(()),
            Err(e) => last_err = format!("{url}: {e}"),
        }
    }
    Err(anyhow!("не удалось скачать ядро sing-box. Попробуйте VPN/другую сеть или скачайте вручную с https://github.com/SagerNet/sing-box/releases (файл sing-box-{}-{}.zip) и положите в папку приложения. Последняя ошибка: {}", CORE_VERSION, slug, last_err))
}

fn try_download_core(url: &str) -> Result<()> {
    let bytes = reqwest::blocking::get(url)
        .context("нет соединения")?
        .error_for_status()?
        .bytes()?;
    if bytes.len() < 4 || &bytes[..4] != b"PK\x03\x04" {
        anyhow::bail!("зеркало вернуло не ZIP-архив");
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes[..]))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name().to_string();
        if name.ends_with("sing-box.exe") || name.ends_with("/sing-box") {
            let out = core_path();
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("не удалось создать папку {}", parent.display()))?;
            }
            let mut buf = Vec::new();
            file.read_to_end(&mut buf)?;
            std::fs::write(&out, &buf).with_context(|| format!("не удалось записать {}", out.display()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755));
            }
            return Ok(());
        }
    }
    Err(anyhow!("архив ядра не содержит sing-box"))
}

pub fn build_config(outbound: &Value, mixed_port: u16) -> Value {
    let tag = outbound["tag"].as_str().unwrap_or("proxy").to_string();
    json!({
        "log": {"level": "warn", "timestamp": true},
        "dns": {"servers": [{"tag": "remote", "address": "1.1.1.1"}, {"tag": "local", "address": "local"}]},
        "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": mixed_port}],
        "outbounds": [outbound.clone(), {"type": "direct", "tag": "direct"}],
        "route": {"final": tag, "auto_detect_interface": true},
        "experimental": {"clash_api": {"external_controller": format!("127.0.0.1:{}", CLASH_PORT)}}
    })
}

pub fn core_log_path() -> PathBuf {
    store::config_dir().join("core.log")
}

pub fn spawn_core(config_path: &PathBuf) -> Result<Child> {
    let mut cmd = Command::new(core_path());
    cmd.arg("run")
        .arg("-c")
        .arg(config_path)
        .stdout(Stdio::null());
    let log = std::fs::File::create(core_log_path())
        .map(|f| Stdio::from(f))
        .unwrap_or(Stdio::null());
    cmd.stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().context("не удалось запустить ядро sing-box")
}

pub fn core_log_tail(max_lines: usize) -> String {
    match std::fs::read_to_string(core_log_path()) {
        Ok(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(max_lines);
            lines[start..].join("\n")
        }
        Err(_) => String::new(),
    }
}

pub fn wait_port(port: u16, child: &mut Child, attempts: usize) -> Result<bool> {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse()?;
    for _ in 0..attempts {
        if let Some(status) = child.try_wait()? {
            return Err(anyhow!("ядро завершилось с кодом {:?}", status.code()));
        }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(false)
}
