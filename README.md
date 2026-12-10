# SINFHY

Приватная платформа для VPN: лёгкий клиент для Windows на ядре [sing-box](https://github.com/SagerNet/sing-box) с тёмным интерфейсом, системным треем и автоскачиванием ядра при первом запуске.

## Возможности

- Импорт подписок (base64 и plain) и одиночных ссылок `vless://`, `vmess://`, `trojan://`, `ss://`
- VLESS + Reality + uTLS, gRPC/WS-транспорты, flow `xtls-rprx-vision`
- Список серверов с TCP-пингом, цветовые индикаторы задержки
- Подключение в один клик, системный прокси (HTTP + SOCKS) на локальном порту
- Статистика скорости и трафика сессии в реальном времени
- Системный трей: старт/стоп, свернуть в трей при закрытии окна
- Автоподключение при запуске, настраиваемый порт

## Установка

Скачайте `SINFHY_x64-setup.exe` (установщик) или `sinfhy.exe` (портативный) со страницы [Releases](../../releases).

При первом подключении приложение само скачает ядро sing-box с официального GitHub и положит его в `%APPDATA%\sinfhy\core`.

> Клиенту нужны ваши собственные серверы или подписка с протоколами VLESS / VMess / Trojan / Shadowsocks.

## Сборка из исходников

Требуется Rust (stable) и Tauri CLI:

```bash
cargo install tauri-cli --locked
cargo tauri build
```

Готовые файлы: `src-tauri/target/release/sinfhy.exe` и установщик в `src-tauri/target/release/bundle/nsis/`.

CI собирает всё автоматически: тег `v*` → релиз с exe.
