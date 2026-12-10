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

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function applyTheme(theme) {
  if (["dark", "light", "ocean"].includes(theme)) document.body.dataset.theme = theme;
}

function fmtBytes(n) {
  if (n == null) return "—";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let v = n, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)} ${u[i]}`;
}
const fmtRate = (n) => fmtBytes(n) + "/s";

function toast(msg) {
  $("toast").textContent = msg;
  $("toast").classList.remove("hidden");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.add("hidden"), 3500);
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

function render() {
  if (!state) return;
  applyTheme(state.settings.theme || "dark");
  const power = $("btn-power");
  power.classList.toggle("on", state.running);
  $("status-text").textContent = state.running ? "Подключено" : "Отключено";
  $("status-text").className = "status" + (state.running ? " ok" : "");
  const active = state.servers.find((s) => s.id === state.active_id);
  $("active-server").textContent = active ? active.name : "Сервер не выбран";
  $("srv-count").textContent = state.servers.length ? `· ${state.servers.length}` : "";
  renderServers();
}

function renderServers() {
  const list = $("server-list");
  list.innerHTML = "";
  if (!state.servers.length) {
    list.innerHTML =
      '<div class="empty">Нет серверов.<br>Добавьте подписку или ссылку vless / vmess / trojan / ss<br>кнопками внизу.</div>';
    return;
  }
  for (const s of state.servers) {
    const card = document.createElement("div");
    card.className = "server" + (s.id === state.active_id ? " active" : "");
    const ping = s.ping;
    const cls = ping == null ? "none" : ping < 150 ? "good" : ping < 400 ? "mid" : "bad";
    card.innerHTML = `
      <div class="srv-main">
        <div class="srv-name">${escapeHtml(s.name)}</div>
        <div class="srv-sub"><span class="proto">${escapeHtml(s.protocol)}</span>${escapeHtml(s.host)}:${s.port}</div>
      </div>
      <div class="srv-side">
        <span class="ping ${cls}">${ping == null ? "—" : ping + " мс"}</span>
        <button class="del" data-id="${s.id}" title="Удалить">✕</button>
      </div>`;
    card.addEventListener("click", async (e) => {
      if (e.target.classList.contains("del")) {
        try { await inv("delete_server", { id: e.target.dataset.id }); } catch (err) { toast(String(err)); }
        refresh();
        return;
      }
      try { await inv("set_active", { id: s.id }); } catch (err) { toast(String(err)); }
      refresh();
    });
    list.appendChild(card);
  }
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

async function pingAll() {
  if (!hasTauri() || !state) return;
  $("btn-ping-all").disabled = true;
  try { await inv("ping_all"); } catch (e) { toast(String(e)); }
  $("btn-ping-all").disabled = false;
  refresh();
}

$("btn-power").addEventListener("click", async () => {
  if (!hasTauri()) { toast("Запустите приложение через SINFHY.exe"); return; }
  if (!state) return;
  if (state.running) {
    try { await inv("disconnect"); } catch (e) { toast(String(e)); }
  } else {
    $("btn-power").classList.add("busy");
    try { await inv("connect"); } catch (e) { toast(String(e).replace(/^Error:\s*/i, "")); }
    $("btn-power").classList.remove("busy");
  }
  refresh();
});

$("btn-add-link").addEventListener("click", () => openModal("link"));
$("btn-add-sub").addEventListener("click", () => openModal("sub"));
$("btn-free").addEventListener("click", openFree);
$("free-close").addEventListener("click", () => $("free").classList.add("hidden"));
$("modal-close").addEventListener("click", () => $("modal").classList.add("hidden"));
$("modal-ok").addEventListener("click", submitModal);
$("modal-input").addEventListener("keydown", (e) => { if (e.key === "Enter") submitModal(); });
$("btn-ping-all").addEventListener("click", pingAll);

$("btn-settings").addEventListener("click", () => {
  if (!state) return;
  $("set-port").value = state.settings.mixed_port;
  $("set-auto").checked = state.settings.auto_connect;
  $("set-auto-free").checked = state.settings.auto_free;
  $("set-theme").value = state.settings.theme || "dark";
  $("settings-error").textContent = "";
  $("settings").classList.remove("hidden");
});
$("settings-close").addEventListener("click", () => $("settings").classList.add("hidden"));
$("settings-save").addEventListener("click", async () => {
  try {
    await inv("save_settings", {
      mixed_port: Number($("set-port").value),
      auto_connect: $("set-auto").checked,
      auto_free: $("set-auto-free").checked,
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
  $("free-status").textContent = "Ищу серверы сообщества (это занимает до 30 секунд)…";
  $("free-top").disabled = true;
  freeBusy = true;
  try {
    const res = await inv("free_search");
    freeResults = (res.servers || []).sort((a, b) => (a.ping ?? 99999) - (b.ping ?? 99999));
    $("free-status").textContent =
      `Найдено ${res.found} уникальных серверов, проверено ${freeResults.length} · источников: ${res.sources_ok}/4. ` +
      "Публичные серверы — без гарантий, используйте на свой риск.";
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
  for (const s of freeResults) {
    const row = document.createElement("div");
    row.className = "free-item";
    const cls = s.ping == null ? "none" : s.ping < 150 ? "good" : s.ping < 400 ? "mid" : "bad";
    row.innerHTML = `
      <div class="fi-name" title="${escapeHtml(s.name)}">${escapeHtml(s.name)}</div>
      <div class="fi-side">
        <span class="proto">${escapeHtml(s.protocol)}</span>
        <span class="ping ${cls}">${s.ping == null ? "—" : s.ping + " мс"}</span>
        <button class="fi-add" title="Добавить">+</button>
      </div>`;
    row.querySelector(".fi-add").addEventListener("click", async (e) => {
      e.stopPropagation();
      e.target.disabled = true;
      try {
        const added = await inv("add_free_server", { link: s.link });
        toast(added ? "Сервер добавлен" : "Такой сервер уже в списке");
        refresh();
      } catch (err) {
        toast(String(err).replace(/^Error:\s*/i, ""));
        e.target.disabled = false;
      }
    });
    list.appendChild(row);
  }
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
  if (state && state.settings.auto_connect && !state.running && state.servers.length) {
    try { await inv("connect"); } catch (e) { toast(String(e).replace(/^Error:\s*/i, "")); }
    refresh();
    return;
  }
  if (state && state.settings.auto_free && !state.servers.length) {
    openFree();
  }
})();
