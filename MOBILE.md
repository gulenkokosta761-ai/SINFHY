# Мобильные версии: Android (APK) и iOS — честный статус

## Почему нельзя просто «собрать apk»

Мобильный VPN — это не переупакованный десктоп. Чтобы перенаправлять трафик
телефона через туннель, нужны системные механизмы:

- **Android** — сервис `VpnService` (Java/Kotlin) + библиотека **libbox** (sing-box для Android). Tauri-обёртка трафик системы перенаправлять не умеет.
- **iOS** — Network Extension (Packet Tunnel Provider) + подписка Apple Developer Program ($99/год). Без подписки ipa не установить на устройство — сборка без подписки бессмысленна.

## План

1. **Android (APK):** нативный клиент на Libbox + UI из SINFHY (WebView поверх), кнопка подключения вызывает VpnService. Сборка в CI (debug-apk для сайдлоада, release — с подписью).
2. **iOS:** после Android — при наличии Apple Developer аккаунта у мейнтейнера.
3. Альтернатива на сегодня: **sing-box for Android (SFA)** — официальный клиент ядра, конфиг из SINFHY (`config.json`) совместим с ним 1:1.

## Статус

- Windows ✅ · Linux ✅ · Android 🚧 (Libbox-проект) · iOS 🚧 (нужен Apple Developer)
- Следите за релизами: APK появится в Releases отдельным артефактом, когда будет готов.
