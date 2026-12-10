// SINFHY ui — логика интерфейса поверх Tauri API
const $ = (id) => document.getElementById(id);
const hasTauri = () => typeof window.__TAURI__ !== "undefined";
const inv = (...args) =>
  window.__TAURI__.core ? window.__TAURI__.core.invoke(...args) : window.__TAURI__.invoke(...args);
const listen = (name, cb) =>
  window.__TAURI__.event ? window.__TAURI__.event.listen(name, cb) : Promise.resolve();

let state = null;
let mode = null;
let toastTimer = null;
let freeResults = [];
let graphSamples = [];
let sortMode = null;

const X_SVG = '<svg width="11" height="11" viewBox="0 0 84 84"><path fill="currentColor" d="M42,0C18.803,0,0,18.807,0,42c0,23.197,18.803,42,42,42c23.193,0,42-18.803,42-42C84,18.807,65.193,0,42,0z M50.643,42l15.303,15.302l-8.643,8.642L42.002,50.643L26.699,65.944l-8.641-8.642L33.359,42l-15.3-15.298l8.641-8.646L42,33.357l15.301-15.299l8.643,8.641L50.643,42z"/></svg>';

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function applyTheme(theme) {
  if (["dark", "light", "ocean"].includes(theme)) document.body.dataset.theme = theme;
}

function toast(msg) {
  const t = $("toast");
  t.classList.remove("hidden");
  t.style.animation = "none";
  void t.offsetWidth;
  t.style.animation = "";
  t.textContent = msg;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.add("hidden"), 3500);
}

async function refresh() {
  if (!hasTauri()) return;
  try {
    state = await inv("get_state");
    render();
  } catch (e) {
    toast(String(e));
  }
}

function fmtBytes(n) {
  if (n == null) return "—";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let v = n, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)} ${u[i]}`;
}
const fmtRate = (n) => fmtBytes(n) + "/s";

function fmtUptime(s) {
  if (!s) return "—";
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60;
  return h ? `${h}ч ${m}м` : m ? `${m}м ${sec}с` : `${sec}с`;
}

function render() {
  if (!state) return;
  applyTheme(state.settings.theme || "dark");
  const power = $("btn-power");
  const ring = $("power-ring");
  power.classList.toggle("on", state.running);
  ring.classList.toggle("on", state.running);
  $("status-text").textContent = state.running ? "Подключено" : "Отключено";
  $("status-text").className = "status" + (state.running ? " ok" : "");
  const active = state.servers.find((s) => s.id === state.active_id);
  $("active-server").textContent = active ? active.name : "Сервер не выбран";
  $("srv-count").textContent = state.servers.length ? `· ${state.servers.length}` : "";
  $("t-uptime").textContent = state.running ? fmtUptime(state.uptime_secs) : "—";
  if (!state.running) {
    graphSamples = [];
    drawGraph();
  }
  if (hasTauri() && window.__TAURI__.app) {
    window.__TAURI__.app.getVersion().then((v) => {
      $("tb-version").textContent = "v" + v;
      $("app-version").textContent = "SINFHY v" + v;
    });
    inv("check_updates").then((r) => { if (r && r.has_update) $("update-banner").classList.remove("hidden"); }).catch(() => {});
  }
  renderServers();
}

function visibleServers() {
  const q = $("srv-search").value.trim().toLowerCase();
  let list = state.servers.filter(
    (s) => !q || s.name.toLowerCase().includes(q) || s.host.toLowerCase().includes(q) || s.protocol.toLowerCase().includes(q)
  );
  const pins = new Set(state.pinned || []);
  list.sort((a, b) => (pins.has(b.id) ? 1 : 0) - (pins.has(a.id) ? 1 : 0));
  if (sortMode === "ping") {
    list = [...list].sort((a, b) => (a.ping ?? 99999) - (b.ping ?? 99999));
  } else if (sortMode === "name") {
    list = [...list].sort((a, b) => a.name.localeCompare(b.name));
  }
  list.sort((a, b) => (pins.has(b.id) ? 1 : 0) - (pins.has(a.id) ? 1 : 0));
  return list;
}

function renderServers() {
  const list = $("server-list");
  list.innerHTML = "";
  if (!state.servers.length) {
    list.innerHTML =
      '<div class="empty">Нет серверов.<br>Добавьте подписку, ссылку<br>или нажмите <b>⚡ Free</b>.</div>';
    return;
  }
  const vis = visibleServers();
  if (!vis.length) {
    list.innerHTML = '<div class="empty">Ничего не найдено по запросу.</div>';
    return;
  }
  vis.forEach((s, i) => {
    const card = document.createElement("div");
    card.className = "server" + (s.id === state.active_id ? " active" : "");
    card.style.animationDelay = Math.min(i * 0.03, 0.4) + "s";
    const ping = s.ping;
    const cls = ping == null ? "none" : ping < 150 ? "good" : ping < 400 ? "mid" : "bad";
    const pinned = (state.pinned || []).includes(s.id);
    card.innerHTML = `
      <div class="srv-main">
        <div class="srv-name"><span class="pin-star ${pinned ? "on" : ""}" data-id="${s.id}" title="Закрепить">${pinned ? "★" : "☆"}</span> ${escapeHtml(s.name)}</div>
        <div class="srv-sub"><span class="proto">${escapeHtml(s.protocol)}</span>${escapeHtml(s.host)}:${s.port}</div>
      </div>
      <div class="srv-side">
        <span class="ping ${cls}">${ping == null ? "—" : ping + " мс"}</span>
        <button class="del" data-id="${s.id}" title="Удалить">${X_SVG.replace('width="11" height="11"', 'width="9" height="9"')}</button>
      </div>`;
    card.addEventListener("click", async (e) => {
      const star = e.target.closest(".pin-star");
      if (star) {
        try { await inv("toggle_pin", { id: star.dataset.id }); } catch (err) { toast(String(err)); }
        refresh();
        return;
      }
      if (e.target.closest(".del")) {
        try { await inv("delete_server", { id: e.target.closest(".del").dataset.id }); } catch (err) { toast(String(err)); }
        refresh();
        return;
      }
      try { await inv("set_active", { id: s.id }); } catch (err) { toast(String(err)); }
      refresh();
    });
    list.appendChild(card);
  });
}

/* ── traffic graph ────────────────────────── */
function drawGraph() {
  const canvas = $("graph");
  const ctx = canvas.getContext("2d");
  const w = canvas.width, h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.strokeStyle = "rgba(138,146,166,.25)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, h - 0.5);
  ctx.lineTo(w, h - 0.5);
  ctx.stroke();
  if (graphSamples.length < 2) return;
  const max = Math.max(...graphSamples, 1024) * 1.15;
  const pts = graphSamples.map((v, i) => [
    (i / (graphSamples.length - 1)) * w,
    h - (v / max) * (h - 6) - 2,
  ]);
  const grad = ctx.createLinearGradient(0, 0, w, 0);
  grad.addColorStop(0, "rgba(124,58,237,.9)");
  grad.addColorStop(1, "rgba(6,182,212,.9)");
  ctx.beginPath();
  ctx.moveTo(pts[0][0], h);
  pts.forEach((p) => ctx.lineTo(p[0], p[1]));
  ctx.lineTo(w, h);
  ctx.closePath();
  const fill = ctx.createLinearGradient(0, 0, 0, h);
  fill.addColorStop(0, "rgba(6,182,212,.25)");
  fill.addColorStop(1, "rgba(124,58,237,0)");
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.beginPath();
  pts.forEach((p, i) => (i ? ctx.lineTo(p[0], p[1]) : ctx.moveTo(p[0], p[1])));
  ctx.strokeStyle = grad;
  ctx.lineWidth = 2;
  ctx.lineJoin = "round";
  ctx.stroke();
}

/* ── planet background ────────────────────── */
(function planet() {
  const canvas = $("planet");
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  let W = 0, H = 0, dpr = 1;
  const N = 420;
  const pts = [];
  for (let i = 0; i < N; i++) {
    const y = 1 - (i / (N - 1)) * 2;
    const r = Math.sqrt(1 - y * y);
    const th = i * 2.39996323;
    pts.push([Math.cos(th) * r, y, Math.sin(th) * r]);
  }
  const stars = Array.from({ length: 90 }, () => [Math.random(), Math.random(), Math.random() * 1.4 + 0.3]);
  let rotY = 0, rotX = -0.25, velY = 0.0028, velX = 0;
  let dragging = false, lastX = 0, lastY = 0;

  function resize() {
    dpr = window.devicePixelRatio || 1;
    W = canvas.clientWidth; H = canvas.clientHeight;
    canvas.width = W * dpr; canvas.height = H * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }
  resize();
  window.addEventListener("resize", resize);

  canvas.addEventListener("mousedown", (e) => { dragging = true; lastX = e.clientX; lastY = e.clientY; });
  window.addEventListener("mousemove", (e) => {
    if (!dragging) return;
    velY = (e.clientX - lastX) * 0.00016;
    velX = (e.clientY - lastY) * 0.00016;
    lastX = e.clientX; lastY = e.clientY;
  });
  window.addEventListener("mouseup", () => (dragging = false));

  function frame() {
    requestAnimationFrame(frame);
    if (document.hidden || !W) return;
    if (!dragging) {
      velY += (0.0028 - velY) * 0.02;
      velX *= 0.96;
    }
    rotY += velY;
    rotX = Math.max(-1.1, Math.min(1.1, rotX + velX));

    ctx.clearRect(0, 0, W, H);
    ctx.fillStyle = "rgba(200,210,235,.5)";
    for (const [sx, sy, sr] of stars) {
      ctx.globalAlpha = 0.25 + sr * 0.2;
      ctx.fillRect(sx * W, sy * H, sr, sr);
    }
    ctx.globalAlpha = 1;

    const cx = W * 0.5, cy = H * 0.62;
    const R = Math.min(W, H) * 0.42;
    const cosY = Math.cos(rotY), sinY = Math.sin(rotY);
    const cosX = Math.cos(rotX), sinX = Math.sin(rotX);
    for (const [x0, y0, z0] of pts) {
      let x = x0 * cosY + z0 * sinY;
      let z = -x0 * sinY + z0 * cosY;
      let y = y0 * cosX - z * sinX;
      z = y0 * sinX + z * cosX;
      const persp = 1 / (1 + z * 0.35);
      const px = cx + x * R * persp;
      const py = cy - y * R * persp;
      const depth = (z + 1) / 2;
      const alpha = z > 0 ? 0.10 + depth * 0.30 : 0.05;
      const size = z > 0 ? 1.1 + depth * 1.6 : 0.9;
      const t = (y0 + 1) / 2;
      ctx.fillStyle = `rgba(${Math.round(124 + t * 40)},${Math.round(100 + t * 90)},${Math.round(237 + t * -25)},${alpha})`;
      ctx.beginPath();
      ctx.arc(px, py, size, 0, 6.283);
      ctx.fill();
    }
  }
  frame();
})();

/* ── ads (opt-in by category) ─────────────── */
$("tb-ads").addEventListener("click", () => {
  if (!state) return;
  const optin = state.settings.ads_optin || [];
  document.querySelectorAll(".cat-chip input").forEach((c) => {
    c.checked = optin.includes(c.dataset.cat);
  });
  $("ads").classList.remove("hidden");
  loadAds();
});
$("ads-close").addEventListener("click", () => $("ads").classList.add("hidden"));
$("ads-apply").addEventListener("click", async () => {
  const cats = [...document.querySelectorAll(".cat-chip input:checked")].map((c) => c.dataset.cat);
  try {
    await inv("save_settings", {
      mixed_port: state.settings.mixed_port,
      auto_connect: state.settings.auto_connect,
      auto_free: state.settings.auto_free,
      auto_fastest: !!state.settings.auto_fastest,
      proxy_mode: state.settings.proxy_mode || "system",
      theme: state.settings.theme || "dark",
      ads_optin: cats,
    });
    toast(cats.length ? `Реклама включена для категорий: ${cats.join(", ")}` : "Реклама полностью отключена");
    loadAds();
    refresh();
  } catch (e) {
    toast(String(e).replace(/^Error:\s*/i, ""));
  }
});

async function loadAds() {
  const list = $("ads-list");
  list.innerHTML = '<div class="ads-empty">Загрузка…</div>';
  try {
    const res = await inv("fetch_ads");
    if (!res.enabled || !res.items.length) {
      list.innerHTML =
        '<div class="ads-empty">Объявлений нет.<br>Выберите категории выше и нажмите «Применить» —<br>пока ничего не выбрано, реклама не показывается.</div>';
      return;
    }
    list.innerHTML = "";
    res.items.forEach((ad, i) => {
      const el = document.createElement("div");
      el.className = "ad-item";
      el.style.animationDelay = i * 0.06 + "s";
      el.innerHTML = `
        ${ad.image ? `<img src="${escapeHtml(ad.image)}" alt="">` : ""}
        <div class="ad-body">
          <h4>${escapeHtml(ad.title || "")}</h4>
          <p>${escapeHtml(ad.text || "")}</p>
          ${ad.url ? `<a href="${escapeHtml(ad.url)}" target="_blank">Перейти →</a>` : ""}
        </div>`;
      list.appendChild(el);
    });
  } catch (e) {
    list.innerHTML = '<div class="ads-empty">Не удалось загрузить: ' + escapeHtml(String(e)) + "</div>";
  }
}

/* ── tos ──────────────────────────────────── */
$("tos-accept").addEventListener("click", async () => {
  try { await inv("accept_tos"); } catch (e) { /* ignore */ }
  $("tos").classList.add("hidden");
});
$("tos-decline").addEventListener("click", () => {
  if (hasTauri()) inv("window_ctrl", { action: "hide" }).catch(() => {});
  $("tos").classList.add("hidden");
});

/* ── updates ──────────────────────────────── */
$("btn-updates").addEventListener("click", async () => {
  $("updates-result").textContent = "Проверяю…";
  try {
    const r = await inv("check_updates");
    $("updates-result").textContent = r.has_update
      ? `Доступна версия ${r.latest} (у вас ${r.current}).`
      : `У вас последняя версия (${r.current}).`;
    if (r.has_update) $("update-banner").classList.remove("hidden");
  } catch (e) {
    $("updates-result").textContent = "Не удалось проверить: " + String(e);
  }
});

$("btn-share").addEventListener("click", async () => {
  const url = "https://github.com/gulenkokosta761-ai/SINFHY";
  const text = `SINFHY — бесплатный VPN-клиент с открытым кодом: ${url}`;
  try {
    await navigator.clipboard.writeText(text);
    toast("Ссылка скопирована — отправьте друзьям");
  } catch (e) {
    try {
      await window.__TAURI__.clipboardManager.writeText(text);
      toast("Ссылка скопирована");
    } catch (err) { toast(url); }
  }
});

/* ── tos gate on init ─────────────────────── */
async function gateTos() {
  if (state && !state.settings.tos_accepted) {
    $("tos").classList.remove("hidden");
    return false;
  }
  return true;
}
$("btn-power").addEventListener("click", async () => {
  if (!hasTauri() || !state) { toast("Запустите приложение через SINFHY.exe"); return; }
  const ring = $("power-ring");
  if (state.running) {
    try { await inv("disconnect"); } catch (e) { toast(String(e)); }
  } else {
    ring.classList.add("spin");
    $("status-text").textContent = "Подключение…";
    $("status-text").className = "status";
    try {
      await inv("connect");
    } catch (e) {
      const msg = String(e).replace(/^Error:\s*/i, "");
      $("status-text").textContent = "Ошибка: " + msg;
      $("status-text").className = "status";
      ring.classList.remove("spin");
      toast(msg);
      return;
    }
    ring.classList.remove("spin");
  }
  refresh();
});

$("tb-menu").addEventListener("click", () => $("sidebar").classList.toggle("collapsed"));

if (hasTauri()) {
  const wctrl = (action) => inv("window_ctrl", { action }).catch(() => {});
  $("tb-min").addEventListener("click", () => wctrl("min"));
  $("tb-max").addEventListener("click", () => wctrl("max"));
  $("tb-close").addEventListener("click", () => wctrl("hide"));
}

$("srv-search").addEventListener("input", () => state && renderServers());
$("btn-sort").addEventListener("click", () => {
  sortMode = sortMode === "ping" ? "name" : "ping";
  $("btn-sort").textContent = sortMode === "ping" ? "пинг" : "A-Я";
  state && renderServers();
});
$("btn-ping-all").addEventListener("click", pingAll);

async function pingAll() {
  if (!hasTauri() || !state) return;
  $("btn-ping-all").disabled = true;
  try { await inv("ping_all"); } catch (e) { toast(String(e)); }
  $("btn-ping-all").disabled = false;
  refresh();
}

function openModal(m) {
  mode = m;
  $("modal-title").textContent = m === "sub" ? "Добавить подписку" : "Добавить ссылку";
  $("modal-input").placeholder = m === "sub" ? "https://example.com/sub" : "vless://…";
  $("modal-input").value = "";
  $("modal-error").textContent = "";
  $("modal").classList.remove("hidden");
  $("modal-input").focus();
}

async function submitModal() {
  const v = $("modal-input").value.trim();
  if (!v) return;
  $("modal-ok").disabled = true;
  try {
    if (mode === "sub") {
      await inv("add_subscription", { url: v });
    } else {
      await inv("add_link", { link: v });
    }
    $("modal").classList.add("hidden");
    refresh();
    if (mode === "sub") pingAll();
  } catch (e) {
    $("modal-error").textContent = String(e).replace(/^Error:\s*/i, "");
  } finally {
    $("modal-ok").disabled = false;
  }
}

$("btn-add-link").addEventListener("click", () => openModal("link"));
$("btn-add-sub").addEventListener("click", () => openModal("sub"));

$("modal-paste").addEventListener("click", async () => {
  try {
    const text = await navigator.clipboard.readText();
    if (text && text.trim()) {
      $("modal-input").value = text.trim();
      $("modal-input").focus();
    } else toast("Буфер обмена пуст");
  } catch (e) { toast("Нет доступа к буферу обмена"); }
});

$("btn-random").addEventListener("click", async () => {
  if (!state || !state.servers.length) { toast("Список серверов пуст — нажмите ⚡ Free"); return; }
  const pool = state.servers.filter((s) => s.ping != null && s.ping < 9000);
  const pick = (pool.length ? pool : state.servers)[Math.floor(Math.random() * (pool.length || state.servers.length))];
  if (!pick) return;
  await inv("set_active", { id: pick.id }).catch(() => {});
  refresh();
  toast("🎲 Случайный: " + (pick.name || pick.tag || pick.id));
  if (!state.running) $("btn-power").click();
});
$("btn-free").addEventListener("click", openFree);
$("free-close").addEventListener("click", () => $("free").classList.add("hidden"));
$("modal-close").addEventListener("click", () => $("modal").classList.add("hidden"));
$("modal-ok").addEventListener("click", submitModal);
$("modal-input").addEventListener("keydown", (e) => { if (e.key === "Enter") submitModal(); });

$("tb-settings").addEventListener("click", () => {
  if (!state) return;
  $("set-port").value = state.settings.mixed_port;
  $("set-auto").checked = state.settings.auto_connect;
  $("set-auto-free").checked = state.settings.auto_free;
  $("set-fastest").checked = !!state.settings.auto_fastest;
  $("set-mode").value = state.settings.proxy_mode || "system";
  $("set-theme").value = state.settings.theme || "dark";
  $("set-lifetime").textContent = fmtBytes((state.lifetime_up || 0) + (state.lifetime_down || 0));
  $("updates-result").textContent = "";
  $("settings-error").textContent = "";
  $("settings").classList.remove("hidden");
  if (hasTauri() && window.__TAURI__.app) {
    window.__TAURI__.app.getVersion().then((v) => ($("app-version").textContent = "SINFHY v" + v));
  }
});
$("settings-close").addEventListener("click", () => $("settings").classList.add("hidden"));
$("settings-save").addEventListener("click", async () => {
  try {
    await inv("save_settings", {
      mixed_port: Number($("set-port").value),
      auto_connect: $("set-auto").checked,
      auto_free: $("set-auto-free").checked,
      auto_fastest: $("set-fastest").checked,
      proxy_mode: $("set-mode").value,
      theme: $("set-theme").value,
    });
    $("settings").classList.add("hidden");
    refresh();
  } catch (e) {
    $("settings-error").textContent = String(e).replace(/^Error:\s*/i, "");
  }
});

let freeBusy = false;

async function openFree() {
  if (!hasTauri() || freeBusy) return;
  $("free").classList.remove("hidden");
  $("free-list").innerHTML = '<div class="free-empty">Загружаю публичные списки серверов…<br>Проверяю задержку.</div>';
  $("free-status").textContent = "Ищу серверы сообщества (до 30 секунд)…";
  $("free-top").disabled = true;
  freeBusy = true;
  try {
    const res = await inv("free_search");
    freeResults = (res.servers || []).sort((a, b) => (a.ping ?? 99999) - (b.ping ?? 99999));
    let status = `Найдено ${res.found} уникальных серверов, проверено ${freeResults.length} · источников: ${res.sources_ok}/${res.sources_total}. `;
    if (res.source_errors && res.source_errors.length) {
      status += "Недоступны: " + res.source_errors.map((s) => s.source).join(", ") + ".";
    } else {
      status += "Публичные серверы — без гарантий, используйте на свой риск.";
    }
    $("free-status").textContent = status;
    renderFree();
  } catch (e) {
    $("free-list").innerHTML = "";
    $("free-status").textContent = "Ошибка поиска: " + String(e).replace(/^Error:\s*/i, "");
  } finally {
    freeBusy = false;
  }
}

function renderFree() {
  const list = $("free-list");
  list.innerHTML = "";
  if (!freeResults.length) {
    list.innerHTML = '<div class="free-empty">Ничего не найдено.<br>Попробуйте позже — списки обновляются ежедневно.</div>';
    return;
  }
  freeResults.forEach((s, i) => {
    const row = document.createElement("div");
    row.className = "free-item";
    row.style.animationDelay = Math.min(i * 0.02, 0.3) + "s";
    const cls = s.ping == null ? "none" : s.ping < 150 ? "good" : s.ping < 400 ? "mid" : "bad";
    row.innerHTML = `
      <div class="fi-name" title="${escapeHtml(s.name)}">${escapeHtml(s.name)}</div>
      <div class="fi-side">
        <span class="proto">${escapeHtml(s.protocol)}</span>
        <span class="ping ${cls}">${s.ping == null ? "—" : s.ping + " мс"}</span>
        <button class="fi-add" title="Добавить"><img src="icons/plus.png" alt="" style="width:10px;height:10px"></button>
      </div>`;
    row.querySelector(".fi-add").addEventListener("click", async (e) => {
      e.stopPropagation();
      e.currentTarget.disabled = true;
      try {
        const added = await inv("add_free_server", { link: s.link });
        toast(added ? "Сервер добавлен" : "Такой сервер уже в списке");
        refresh();
      } catch (err) {
        toast(String(err).replace(/^Error:\s*/i, ""));
        e.currentTarget.disabled = false;
      }
    });
    list.appendChild(row);
  });
  $("free-top").disabled = false;
}

$("free-top").addEventListener("click", async () => {
  if (freeBusy) return;
  const best = freeResults.filter((s) => s.ping != null).slice(0, 10);
  if (!best.length) { toast("Нет серверов с живым пингом"); return; }
  freeBusy = true;
  let added = 0;
  for (const s of best) {
    try {
      const ok = await inv("add_free_server", { link: s.link });
      if (ok) added++;
    } catch (e) { /* пропускаем дубли */ }
  }
  freeBusy = false;
  toast(`Добавлено серверов: ${added}`);
  $("free").classList.add("hidden");
  refresh();
});

document.querySelectorAll(".modal").forEach((m) =>
  m.addEventListener("mousedown", (e) => { if (e.target === m) m.classList.add("hidden"); })
);

setInterval(async () => {
  if (!state || !state.running || !hasTauri()) return;
  try {
    const t = await inv("get_traffic");
    $("t-up").textContent = fmtRate(t.up);
    $("t-down").textContent = fmtRate(t.down);
    $("t-total").textContent = fmtBytes((t.total_up || 0) + (t.total_down || 0));
    $("t-uptime").textContent = fmtUptime(t.uptime_secs);
    graphSamples.push(t.down || 0);
    if (graphSamples.length > 60) graphSamples.shift();
    drawGraph();
  } catch (e) { /* ядро могло перезапуститься — тихо пропускаем */ }
}, 2000);

listen("status-changed", refresh);
listen("core-status", (e) => {
  if (e.payload === "downloading") {
    $("status-text").textContent = "Скачиваю ядро sing-box…";
    $("status-text").className = "status";
  }
});

(async function init() {
  if (!hasTauri()) {
    toast("Откройте это окно через SINFHY.exe");
    return;
  }
  await refresh();
  if (!(await gateTos())) return;
  if (state && state.settings.auto_connect && !state.running && state.servers.length) {
    try { await inv("connect"); } catch (e) { toast(String(e).replace(/^Error:\s*/i, "")); }
    refresh();
    return;
  }
  if (state && state.settings.auto_free && !state.servers.length) {
    openFree();
  }
  if (state && state.servers.length && state.servers.some((s) => s.ping == null)) {
    inv("ping_all").catch(() => {}).finally(refresh);
  }
})();
