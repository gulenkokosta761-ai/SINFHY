// language: Rust, package: sinfhy — разбор share-ссылок (vless/vmess/trojan/ss) и подписок в outbounds sing-box
use base64::Engine;
use serde_json::{json, Value};
use url::Url;

#[derive(Debug, Clone)]
pub enum ShareLink {
    Vless {
        uuid: String,
        server: String,
        port: u16,
        flow: String,
        reality: bool,
        sni: String,
        fp: String,
        pbk: String,
        sid: String,
        network: String,
        path: String,
        ws_host: String,
        service_name: String,
        alpn: String,
    },
    Vmess {
        uuid: String,
        server: String,
        port: u16,
        alter_id: u32,
        security: String,
        tls: bool,
        sni: String,
        fp: String,
        network: String,
        path: String,
        ws_host: String,
        service_name: String,
    },
    Trojan {
        password: String,
        server: String,
        port: u16,
        sni: String,
        insecure: bool,
        alpn: String,
        network: String,
        path: String,
        ws_host: String,
        service_name: String,
    },
    Shadowsocks {
        method: String,
        password: String,
        server: String,
        port: u16,
    },
}

impl ShareLink {
    pub fn protocol(&self) -> &'static str {
        match self {
            ShareLink::Vless { .. } => "VLESS",
            ShareLink::Vmess { .. } => "VMess",
            ShareLink::Trojan { .. } => "Trojan",
            ShareLink::Shadowsocks { .. } => "SS",
        }
    }

    pub fn host_port(&self) -> (String, u16) {
        match self {
            ShareLink::Vless { server, port, .. }
            | ShareLink::Vmess { server, port, .. }
            | ShareLink::Trojan { server, port, .. }
            | ShareLink::Shadowsocks { server, port, .. } => (server.clone(), *port),
        }
    }

    pub fn to_outbound(&self, tag: &str) -> Value {
        match self {
            ShareLink::Vless {
                uuid,
                server,
                port,
                flow,
                reality,
                sni,
                fp,
                pbk,
                sid,
                network,
                path,
                ws_host,
                service_name,
                alpn,
            } => {
                let mut o = json!({
                    "type": "vless", "tag": tag, "server": server, "server_port": port,
                    "uuid": uuid, "packet_encoding": "xudp"
                });
                if !flow.is_empty() {
                    o["flow"] = json!(flow);
                }
                let tls = tls_value(*reality, sni, fp, alpn, false);
                if !tls.is_null() {
                    o["tls"] = tls;
                }
                if let Some(t) = transport_value(network, path, ws_host, service_name) {
                    o["transport"] = t;
                }
                if *reality && pbk.is_empty() {
                    o["tls"] = tls_value(true, sni, fp, alpn, false);
                }
                o
            }
            ShareLink::Vmess {
                uuid,
                server,
                port,
                alter_id,
                security,
                tls,
                sni,
                fp,
                network,
                path,
                ws_host,
                service_name,
            } => {
                let mut o = json!({
                    "type": "vmess", "tag": tag, "server": server, "server_port": port,
                    "uuid": uuid, "alter_id": alter_id, "security": security
                });
                let t = tls_value(*tls, sni, fp, "", false);
                if !t.is_null() {
                    o["tls"] = t;
                }
                if let Some(tr) = transport_value(network, path, ws_host, service_name) {
                    o["transport"] = tr;
                }
                o
            }
            ShareLink::Trojan {
                password,
                server,
                port,
                sni,
                insecure,
                alpn,
                network,
                path,
                ws_host,
                service_name,
            } => {
                let mut o = json!({
                    "type": "trojan", "tag": tag, "server": server, "server_port": port,
                    "password": password
                });
                let t = tls_value(true, sni, "", alpn, false);
                if !t.is_null() {
                    let mut t = t;
                    if *insecure {
                        t["insecure"] = json!(true);
                    }
                    o["tls"] = t;
                }
                if let Some(tr) = transport_value(network, path, ws_host, service_name) {
                    o["transport"] = tr;
                }
                o
            }
            ShareLink::Shadowsocks {
                method,
                password,
                server,
                port,
            } => json!({
                "type": "shadowsocks", "tag": tag, "server": server, "server_port": port,
                "method": method, "password": password
            }),
        }
    }
}

fn tls_value(enabled: bool, sni: &str, fp: &str, alpn: &str, insecure: bool) -> Value {
    if !enabled {
        return Value::Null;
    }
    let mut t = json!({"enabled": true});
    if !sni.is_empty() {
        t["server_name"] = json!(sni);
    }
    if insecure {
        t["insecure"] = json!(true);
    }
    if !alpn.is_empty() {
        t["alpn"] = json!(alpn.split(',').map(|s| s.trim().to_string()).collect::<Vec<_>>());
    }
    if !fp.is_empty() {
        t["utls"] = json!({"enabled": true, "fingerprint": fp});
    }
    t
}

fn transport_value(network: &str, path: &str, ws_host: &str, service_name: &str) -> Option<Value> {
    match network {
        "ws" => {
            let mut t = json!({"type": "ws"});
            if !path.is_empty() {
                t["path"] = json!(path);
            }
            if !ws_host.is_empty() {
                t["headers"] = json!({"Host": ws_host});
            }
            Some(t)
        }
        "grpc" => {
            let mut t = json!({"type": "grpc"});
            if !service_name.is_empty() {
                t["service_name"] = json!(service_name);
            }
            Some(t)
        }
        _ => None,
    }
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let cleaned: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let engines = [
        base64::engine::general_purpose::STANDARD,
        base64::engine::general_purpose::URL_SAFE,
        base64::engine::general_purpose::STANDARD_NO_PAD,
        base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ];
    for e in engines {
        if let Ok(d) = e.decode(cleaned.as_bytes()) {
            return Some(d);
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse_link(input: &str) -> Result<(ShareLink, String), String> {
    let link = input.trim();
    if let Some(rest) = link.strip_prefix("vless://") {
        parse_vless(rest)
    } else if let Some(rest) = link.strip_prefix("vmess://") {
        parse_vmess(rest)
    } else if let Some(rest) = link.strip_prefix("trojan://") {
        parse_trojan(rest)
    } else if let Some(rest) = link.strip_prefix("ss://") {
        parse_ss(rest)
    } else {
        Err(format!(
            "неподдерживаемый протокол: {}",
            link.split("://").next().unwrap_or("?")
        ))
    }
}

fn parse_vless(rest: &str) -> Result<(ShareLink, String), String> {
    let full = format!("vless://{}", rest);
    let u = Url::parse(&full).map_err(|e| format!("vless: {e}"))?;
    let uuid = u.username().to_string();
    if uuid.is_empty() {
        return Err("vless: пустой uuid".into());
    }
    let server = u.host_str().ok_or("vless: нет адреса сервера")?.to_string();
    let port = u.port().ok_or("vless: нет порта")?;
    let mut flow = String::new();
    let mut security = String::new();
    let mut sni = String::new();
    let mut fp = String::new();
    let mut pbk = String::new();
    let mut sid = String::new();
    let mut network = String::from("tcp");
    let mut path = String::new();
    let mut ws_host = String::new();
    let mut service_name = String::new();
    let mut alpn = String::new();
    for (k, v) in u.query_pairs() {
        match k.as_ref() {
            "flow" => flow = v.into_owned(),
            "security" => security = v.into_owned(),
            "sni" => sni = v.into_owned(),
            "fp" => fp = v.into_owned(),
            "pbk" => pbk = v.into_owned(),
            "sid" => sid = v.into_owned(),
            "type" => network = v.into_owned(),
            "path" => path = v.into_owned(),
            "host" => ws_host = v.into_owned(),
            "serviceName" => service_name = v.into_owned(),
            "alpn" => alpn = v.into_owned(),
            _ => {}
        }
    }
    let reality = security == "reality" && !pbk.is_empty();
    let use_tls = security == "tls" || reality;
    let sni = if use_tls && sni.is_empty() { server.clone() } else { sni };
    let name = u.fragment().map(percent_decode).unwrap_or_default();
    Ok((
        ShareLink::Vless {
            uuid,
            server,
            port,
            flow,
            reality,
            sni,
            fp,
            pbk,
            sid,
            network,
            path,
            ws_host,
            service_name,
            alpn,
        },
        name,
    ))
}

fn parse_vmess(rest: &str) -> Result<(ShareLink, String), String> {
    let b64part = rest.split('#').next().unwrap_or(rest);
    let data = b64_decode(b64part).ok_or("vmess: не удалось декодировать base64")?;
    let j: Value = serde_json::from_slice(&data).map_err(|e| format!("vmess: {e}"))?;
    let uuid = j["id"].as_str().unwrap_or("").to_string();
    if uuid.is_empty() {
        return Err("vmess: пустой uuid".into());
    }
    let server = j["add"].as_str().unwrap_or("").to_string();
    if server.is_empty() {
        return Err("vmess: нет адреса сервера".into());
    }
    let port = j["port"]
        .as_u64()
        .or_else(|| j["port"].as_str().and_then(|s| s.parse().ok()))
        .ok_or("vmess: нет порта")?;
    if port == 0 || port > 65535 {
        return Err("vmess: некорректный порт".into());
    }
    let alter_id = j["aid"]
        .as_u64()
        .or_else(|| j["aid"].as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0) as u32;
    Ok((
        ShareLink::Vmess {
            uuid,
            server: server.clone(),
            port: port as u16,
            alter_id,
            security: j["scy"].as_str().unwrap_or("auto").to_string(),
            tls: j["tls"].as_str() == Some("tls"),
            sni: j["sni"].as_str().unwrap_or(if j["tls"].as_str() == Some("tls") { &server } else { "" })
                .to_string(),
            fp: j["fp"].as_str().unwrap_or("").to_string(),
            network: j["net"].as_str().unwrap_or("tcp").to_string(),
            path: j["path"].as_str().unwrap_or("").to_string(),
            ws_host: j["host"].as_str().unwrap_or("").to_string(),
            service_name: j["path"].as_str().unwrap_or("").to_string(),
        },
        j["ps"].as_str().unwrap_or("").to_string(),
    ))
}

fn parse_trojan(rest: &str) -> Result<(ShareLink, String), String> {
    let full = format!("trojan://{}", rest);
    let u = Url::parse(&full).map_err(|e| format!("trojan: {e}"))?;
    let password = percent_decode(u.username());
    if password.is_empty() {
        return Err("trojan: пустой пароль".into());
    }
    let server = u.host_str().ok_or("trojan: нет адреса сервера")?.to_string();
    let port = u.port().ok_or("trojan: нет порта")?;
    let mut sni = String::new();
    let mut insecure = false;
    let mut alpn = String::new();
    let mut network = String::from("tcp");
    let mut path = String::new();
    let mut ws_host = String::new();
    let mut service_name = String::new();
    for (k, v) in u.query_pairs() {
        match k.as_ref() {
            "sni" | "peer" => sni = v.into_owned(),
            "allowInsecure" | "insecure" => insecure = v == "1" || v == "true",
            "alpn" => alpn = v.into_owned(),
            "type" => network = v.into_owned(),
            "path" => path = v.into_owned(),
            "host" => ws_host = v.into_owned(),
            "serviceName" => service_name = v.into_owned(),
            _ => {}
        }
    }
    let sni = if sni.is_empty() { server.clone() } else { sni };
    let name = u.fragment().map(percent_decode).unwrap_or_default();
    Ok((
        ShareLink::Trojan {
            password,
            server,
            port,
            sni,
            insecure,
            alpn,
            network,
            path,
            ws_host,
            service_name,
        },
        name,
    ))
}

fn parse_ss(rest: &str) -> Result<(ShareLink, String), String> {
    let (body, name) = match rest.split_once('#') {
        Some((b, n)) => (b.trim_end_matches('/').to_string(), percent_decode(n)),
        None => (rest.trim_end_matches('/').to_string(), String::new()),
    };
    let (method, password, host, port) = if let Some(at) = body.find('@') {
        let userinfo = &body[..at];
        let hostport = body[at + 1..].split('?').next().unwrap_or("");
        let decoded = b64_decode(userinfo)
            .and_then(|d| String::from_utf8(d).ok())
            .filter(|s| s.contains(':'));
        let plain = decoded.unwrap_or_else(|| percent_decode(userinfo));
        let (method, password) = plain
            .split_once(':')
            .ok_or("ss: не удалось разобрать метод и пароль")?;
        let (host, port) = hostport.rsplit_once(':').ok_or("ss: нет порта")?;
        (
            method.to_string(),
            password.to_string(),
            host.trim_matches(|c| c == '[' || c == ']').to_string(),
            port.parse::<u16>().map_err(|_| "ss: некорректный порт")?,
        )
    } else {
        let b64part = body.split('?').next().unwrap_or(&body);
        let data = b64_decode(b64part).ok_or("ss: не удалось декодировать base64")?;
        let s = String::from_utf8_lossy(&data);
        let (userinfo, hostport) = s.rsplit_once('@').ok_or("ss: нет разделителя @")?;
        let (method, password) = userinfo
            .split_once(':')
            .ok_or("ss: не удалось разобрать метод и пароль")?;
        let (host, port) = hostport.rsplit_once(':').ok_or("ss: нет порта")?;
        (
            method.to_string(),
            password.to_string(),
            host.trim_matches(|c| c == '[' || c == ']').to_string(),
            port.parse::<u16>().map_err(|_| "ss: некорректный порт")?,
        )
    };
    let name = if name.is_empty() { format!("{host}:{port}") } else { name };
    Ok((ShareLink::Shadowsocks { method, password, server: host, port }, name))
}

pub fn parse_subscription(text: &str) -> Vec<(ShareLink, String)> {
    let mut out = Vec::new();
    let mut body = text.trim().to_string();
    if !body.contains("://") {
        if let Some(decoded) = b64_decode(&body).and_then(|d| String::from_utf8(d).ok()) {
            body = decoded;
        }
    }
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(pair) = parse_link(line) {
            out.push(pair);
        }
    }
    out
}
