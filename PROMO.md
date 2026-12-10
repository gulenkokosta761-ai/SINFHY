# Бесплатное продвижение SINFHY — готовые материалы

Цель: первые 100 активных пользователей. Всё ниже — копируй и постить.

## Куда постить (бесплатно)

| Площадка | Раздел | Что постить |
|---|---|---|
| 4PDA | «Программы для Windows» / VPN-тема | Пост №1 + скриншоты |
| Habr | Хаб «Информационная безопасность» | Статья (Пост №3, развернуть) |
| VC.ru | «Технологии» | Пост №1 |
| Reddit | r/VPNTorrents, r/dumbclub, r/Tailscale-подобные | Пост №2 (на английском) |
| Telegram | VPN- и приватность-каналы (писать админам) | Пост №1 + demo.html |
| GitHub Trending | сам репозиторий | звёзды приходят от постов выше |
| Пикабу | «IT», «ВПН» | Пост №1 |

Совет: в каждом посте — своя ссылка-якорь на Releases и один скриншот `docs/img/banner*.png`.

## Пост №1 — универсальный (RU)

> **SINFHY — бесплатный VPN-клиент с открытым кодом (Windows/Linux)**
>
> Надоел тяжёлый клиент с рекламой? SINFHY: кнопка питания, авто-поиск бесплатных серверов
> (жмёшь ⚡ — получаешь топ-10 по пингу), VLESS/Reality, VMess, Trojan, Shadowsocks.
> Настройки шифруются (DPAPI), телеметрии нет вообще — исходники открыты.
>
> Скачать: https://github.com/gulenkokosta761-ai/SINFHY/releases/latest
> Для своего сервера: скрипт автоустановки Reality за 1 минуту — `server/install.sh`

## Пост №2 — для Reddit (EN)

> **SINFHY — open-source VLESS/Reality client with one-click free server discovery (Windows/Linux)**
>
> Built on sing-box. Import subscriptions or vless/vmess/trojan/ss links, or hit the Free button:
> it pulls public community config lists, dedupes, TCP-pings and adds the top 10 fastest.
> No telemetry, settings encrypted via DPAPI. Native installer with shortcut choice, portable exe too.
>
> https://github.com/gulenkokosta761-ai/SINFHY/releases/latest

## Пост №3 — статья на Habr (тезисы)

1. Почему большинство «впн-клиентов» — обёртки с телеметрией.
2. Архитектура SINFHY: Tauri 2 + sing-box, 10 МБ бинарник.
3. Как устроен автопоиск бесплатных серверов (агрегаторы → дедупликация по отпечатку → пинг-пул).
4. DPAPI-шифрование настроек: почему state.json — плохая идея.
5. Reality на своём VPS за одну команду: разбор install.sh.

## Оффер «Первым людям»

- **Первым 10 рекламодателям** — баннер в ленте «📣 Акции» **бесплатно на 2 недели** (потом цены из ADS_OFFER.md). Заявки: issue с меткой `ads`.
- **Первым 100 пользователям**: нашёл баг → issue → упоминание в релизе + баннер-«спасибо».
- Отзыв с баг-репортом = приоритет в фичах.

## Канал обновлений

- Releases → Watch → Custom → Releases: пользователи получают уведомления о новых версиях.
