#!/usr/bin/env bash
# SINFHY server installer — VLESS + Reality на чистом Ubuntu/Debian (x86_64)
# Запуск на своём VPS:  sudo bash install.sh
set -euo pipefail

PORT=${PORT:-443}
SNI=${SNI:-"www.microsoft.com"}

command -v curl >/dev/null || { echo "apt install curl"; exit 1; }
[[ $EUID -eq 0 ]] || { echo "запускайте через sudo"; exit 1; }

echo ">> скачиваю sing-box"
VER=$(curl -fsSL https://api.github.com/repos/SagerNet/sing-box/releases/latest | grep -oP '"tag_name":\s*"v\K[^"]+')
curl -fsSL "https://github.com/SagerNet/sing-box/releases/download/v${VER}/sing-box-${VER}-linux-amd64.tar.gz" -o /tmp/sb.tgz
tar -xzf /tmp/sb.tgz -C /tmp
install -m 755 "/tmp/sing-box-${VER}-linux-amd64/sing-box" /usr/local/bin/sing-box

echo ">> генерирую ключи Reality"
KEYS=$(sing-box generate reality-keypair)
PBK=$(echo "$KEYS" | awk '/PublicKey/{print $2}')
PRV=$(echo "$KEYS" | awk '/PrivateKey/{print $2}')
SID=$(openssl rand -hex 4)
UUID=$(sing-box generate uuid)

mkdir -p /etc/sing-box
cat > /etc/sing-box/config.json <<EOF
{
  "log": {"level": "warn"},
  "inbounds": [{
    "type": "vless",
    "tag": "vless-in",
    "listen": "::",
    "listen_port": ${PORT},
    "users": [{"uuid": "${UUID}", "flow": "xtls-rprx-vision"}],
    "tls": {
      "enabled": true,
      "server_name": "${SNI}",
      "reality": {
        "enabled": true,
        "handshake": {"server": "${SNI}", "server_port": 443},
        "private_key": "${PRV}",
        "short_id": ["${SID}"]
      }
    }
  }],
  "outbounds": [{"type": "direct", "tag": "direct"}]
}
EOF

cat > /etc/systemd/system/sing-box.service <<'EOF'
[Unit]
Description=sing-box (SINFHY server)
After=network.target
[Service]
ExecStart=/usr/local/bin/sing-box run -c /etc/sing-box/config.json
Restart=on-failure
[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now sing-box

IP=$(curl -fsSL https://api.ipify.org || echo "ВАШ_IP")
cat <<EOF

============================================================
  Сервер запущен. Добавьте в SINFHY ссылку:

vless://${UUID}@${IP}:${PORT}?encryption=none&security=reality&sni=${SNI}&fp=chrome&pbk=${PBK}&sid=${SID}&type=tcp&flow=xtls-rprx-vision#SINFHY-server

  Данные также сохранены в /etc/sing-box/config.json
============================================================
EOF
