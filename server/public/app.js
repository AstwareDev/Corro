"use strict";

const $ = (s, r = document) => r.querySelector(s);
const nf = new Intl.NumberFormat("en-US");
const n = (x) => nf.format(x);
const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function h(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") e.className = v;
    else if (k === "text") e.textContent = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) e.setAttribute(k, v === true ? "" : v);
  }
  for (const kid of kids.flat()) if (kid != null) e.append(kid);
  return e;
}

const setText = (node, text) => {
  if (node.textContent !== text) node.textContent = text;
};

function hydrateIcons(root = document) {
  for (const i of root.querySelectorAll("i[data-icon]")) i.replaceWith(icon(i.dataset.icon, i.className));
}

async function api(path, opts) {
  const res = await fetch(path, opts);
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(body.error || `Request failed (${res.status})`), { status: res.status });
  return body;
}
const post = (url, body) => api(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

let skew = 0;
const now = () => Date.now() + skew;

function dur(ms) {
  const s = Math.max(0, Math.round(ms / 1000));
  if (s < 60) return `${s} s`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min`;
  const hr = Math.floor(m / 60);
  const rm = m % 60;
  if (hr < 24) return rm ? `${hr} h ${rm} min` : `${hr} h`;
  const d = Math.floor(hr / 24);
  const rh = hr % 24;
  return rh ? `${d} d ${rh} h` : `${d} d`;
}
const ago = (t) => (t == null ? "never" : now() - t < 45000 ? "just now" : `${dur(now() - t)} ago`);
const inn = (t) => (t - now() <= 45000 ? "any moment" : `in ${dur(t - now())}`);
const clock = (t) => new Date(t).toLocaleTimeString("en-GB", { hour12: false });
const stamp = (t) => new Date(t).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", hour12: false });
const ms = (v) => (v == null ? "–" : v >= 1000 ? `${(v / 1000).toFixed(1)} s` : `${n(v)} ms`);
const bytes = (b) => (b < 1024 ? `${b} B` : b < 1048576 ? `${(b / 1024).toFixed(1)} KB` : `${(b / 1048576).toFixed(1)} MB`);
const every = (v) => {
  const hrs = v / 3600000;
  if (hrs < 24) return `every ${hrs} hours`;
  const d = hrs / 24;
  return d === 7 ? "every week" : `every ${d} days`;
};
const parseIso = (s) => (s ? Date.parse(s) : null);

let S = null;
let logs = [];
const LOG_MAX = 1000;

function toast(message) {
  const t = $("#toast");
  t.textContent = message;
  t.hidden = false;
  t.style.animation = "none";
  void t.offsetWidth;
  t.style.animation = "";
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (t.hidden = true), 4500);
}

function confirmDialog(title, body, okLabel) {
  const d = $("#confirm");
  setText($("#cfTitle"), title);
  setText($("#cfBody"), body);
  setText($("#cfOk"), okLabel);
  return new Promise((resolve) => {
    d.addEventListener("close", () => resolve(d.returnValue === "ok"), { once: true });
    d.returnValue = "";
    d.showModal();
  });
}

function slideTo(hi, target, axis) {
  if (!target || !hi) return;
  const first = !hi.classList.contains("on");
  if (first) hi.style.transition = "none";
  if (axis === "y") {
    hi.style.height = `${target.offsetHeight}px`;
    hi.style.transform = `translateY(${target.offsetTop}px)`;
  } else {
    hi.style.width = `${target.offsetWidth}px`;
    hi.style.transform = `translateX(${target.offsetLeft}px)`;
  }
  if (first) {
    void hi.offsetWidth;
    hi.classList.add("on");
    hi.style.transition = "";
  }
}

function tween(el, to) {
  const prev = Number(el.dataset.v ?? NaN);
  el.dataset.v = String(to);
  cancelAnimationFrame(el.raf);
  if (!Number.isFinite(prev) || prev === to || reduceMotion) {
    setText(el, n(to));
    return;
  }
  const t0 = performance.now();
  const step = (t) => {
    const p = Math.min(1, (t - t0) / 450);
    const e = 1 - Math.pow(1 - p, 3);
    el.textContent = n(Math.round(prev + (to - prev) * e));
    if (p < 1) el.raf = requestAnimationFrame(step);
  };
  el.raf = requestAnimationFrame(step);
}

const VIEWS = ["overview", "jobs", "logs", "data", "tools", "chat"];
const TITLES = { overview: "Overview", jobs: "Jobs", logs: "Logs", data: "Data", tools: "Tools", chat: "Chat" };
const loaded = new Set();

function currentView() {
  const v = location.hash.slice(1);
  return VIEWS.includes(v) ? v : "overview";
}

function showView() {
  const v = currentView();
  for (const id of VIEWS) $(`#v-${id}`).hidden = id !== v;
  for (const a of document.querySelectorAll("#nav a")) {
    if (a.dataset.view === v) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  }
  slideTo($("#navHi"), $('#nav a[aria-current="page"]'), "y");
  document.title = `${TITLES[v]} · Corro server`;
  window.scrollTo(0, 0);
  if (v === "jobs") loadHistory();
  if (v === "logs") {
    renderLogs();
    renderTermLive();
  }
  if (v === "data" && !loaded.has("data")) {
    loaded.add("data");
    products(true);
    rates();
  }
  if (v === "tools") labEnter();
  renderAll();
}

const CONN = {
  connecting: { state: "connecting", icon: "loader-circle", spin: true, title: "Connecting", sub: "Reaching the server" },
  retry: { state: "connecting", icon: "loader-circle", spin: true, title: "Reconnecting", sub: "Trying again" },
  live: { state: "live", icon: "activity", spin: false, title: "Online", sub: "Receiving updates" },
  stale: { state: "offline", icon: "wifi-off", spin: false, title: "No updates", sub: "The stream went quiet" },
  offline: { state: "offline", icon: "wifi-off", spin: false, title: "Offline", sub: "Cannot reach the server" },
};
let connKey = "";

function setConn(key) {
  if (connKey === key) return;
  connKey = key;
  const c = CONN[key];
  $("#conn").dataset.state = c.state;
  $("#sbIcon").replaceChildren(icon(c.icon, c.spin ? "spin" : ""));
  setText($("#sbTitle"), c.title);
  setText($("#sbSub"), c.sub);
  renderTermLive();
}

function renderConnSub() {
  if (connKey === "live" && S) setText($("#sbSub"), `Up ${dur(S.uptime_s * 1000 + (now() - S.now))}`);
}

const STATE_ICON = { run: "loader-circle", ok: "circle-check", bad: "circle-x", warn: "triangle-alert", idle: "circle-dashed" };

function setState(el, cls, word) {
  const key = `${cls}|${word}`;
  if (el.dataset.k === key) return;
  el.dataset.k = key;
  el.className = `state ${cls}`;
  el.replaceChildren(icon(STATE_ICON[cls], cls === "run" ? "spin" : ""), h("span", { text: word }));
}

function tile(name) {
  return h("span", { class: "tile" }, icon(name));
}

function renderList(ul, rows, emptyText) {
  const sig = JSON.stringify(rows);
  if (ul.dataset.sig === sig) return;
  ul.dataset.sig = sig;
  if (!rows.length) {
    ul.replaceChildren(h("li", { class: "empty-note", text: emptyText }));
    return;
  }
  ul.replaceChildren(
    ...rows.map((r) => {
      const state = r.word ? h("span", {}) : null;
      if (state) setState(state, r.cls, r.word);
      return h(
        "li",
        { class: `row plain${r.icon ? "" : " notile"}` },
        r.icon ? tile(r.icon) : null,
        h("div", {}, h("div", { class: "title", text: r.title }), r.sub ? h("div", { class: "sub", text: r.sub }) : null),
        state ? h("div", { class: "meta" }, state) : h("div", { class: "meta num", text: r.right || "" }),
      );
    }),
  );
}

const JOB_ICONS = { rateam: "banknote", cba: "landmark", branches: "map-pin", orgbranches: "building-2", yerevancity: "store", parma: "store", sas: "store" };

function jobStatus(j) {
  if (j.running) return { word: "Running", cls: "run", line: `for ${dur(now() - j.last_start)}` };
  if (j.last_ok === false) return { word: "Failed", cls: "bad", line: ago(j.last_end) };
  if (j.last_start == null) return { word: "Never run", cls: "idle", line: "" };
  if (now() - j.last_start > j.every_ms) return { word: "Out of date", cls: "warn", line: `since ${stamp(j.last_start + j.every_ms)}` };
  return { word: "Up to date", cls: "ok", line: "" };
}

function lastLine(j) {
  if (j.last_end == null) return "Has not run yet";
  const parts = [`${j.running ? "Previous run" : "Last run"} ${ago(j.last_end)}`];
  const fromData = j.last_summary === "From the stored data";
  if (j.last_ok === false) parts.push(j.last_summary);
  else if (j.last_summary && !fromData) parts.push(j.last_summary);
  if (j.last_ms && !fromData) parts.push(`took ${dur(j.last_ms)}`);
  return parts.join(" · ");
}

function buildJobRow(job, detailed) {
  const title = h("div", { class: "title" });
  const line1 = h("div", { class: "sub" });
  const line2 = detailed ? h("div", { class: "sub" }) : null;
  const word = h("span", {});
  const next = h("div", { class: "sub" });
  const btn = h("button", { class: "btn", type: "button", "aria-label": `Run ${job.label} now` }, icon("play"), "Run now");
  const bar = h("div", { class: "progress", hidden: true });
  btn.addEventListener("click", () => runJob(job.name));
  const li = h("li", { class: "row" }, tile(JOB_ICONS[job.name] || "calendar-clock"), h("div", {}, title, line1, line2), h("div", { class: "status-col" }, word, next), btn, bar);
  return { li, title, line1, line2, word, next, btn, bar };
}

function updateJobRow(r, j, jobs) {
  const st = jobStatus(j);
  setText(r.title, j.label);
  setText(r.line1, lastLine(j));
  if (r.line2) setText(r.line2, `${j.detail} · ${every(j.every_ms)}`);
  setState(r.word, st.cls, st.word);
  let nextText = st.line;
  if (!j.running) {
    const sched = j.next != null ? `Next ${inn(j.next)}` : "Not scheduled";
    nextText = st.line ? `${st.line} · ${sched}` : sched;
  }
  setText(r.next, nextText);
  const blocker = jobs.find((x) => x.running && x.lane === j.lane && x.name !== j.name);
  r.btn.disabled = j.running || !!blocker;
  const hint = blocker ? `${blocker.label} is running. Wait for it to finish.` : "";
  if (r.btn.title !== hint) r.btn.title = hint;
  r.bar.hidden = !j.running;
}

const jobRows = { ov: new Map(), list: new Map() };

function syncJobRows(container, map, jobs, detailed) {
  for (const j of jobs) {
    let r = map.get(j.name);
    if (!r) {
      r = buildJobRow(j, detailed);
      map.set(j.name, r);
      container.append(r.li);
    }
    updateJobRow(r, j, jobs);
  }
}

async function runJob(name) {
  const j = S && S.jobs.find((x) => x.name === name);
  if (!j) return;
  if (j.heavy) {
    const last = j.last_ms && j.last_summary !== "From the stored data" ? ` It took ${dur(j.last_ms)} last time.` : "";
    const ok = await confirmDialog(`Run ${j.label} now?`, `This crawls the whole site at about one request per second.${last} Other jobs keep running meanwhile.`, "Run now");
    if (!ok) return;
  }
  try {
    await api(`/api/ops/jobs/${encodeURIComponent(name)}/run`, { method: "POST" });
  } catch (e) {
    toast(e.message);
  }
}

function renderStatus() {
  const up = S.uptime_s * 1000 + (now() - S.now);
  const line = $("#statusLine");
  const parts = [`Up ${dur(up)}`, `Port ${S.port}`, S.scheduler.running ? "Scheduler on" : "Scheduler off", S.tunnel ? `Public at ${S.tunnel.replace("https://", "")}` : "No public tunnel"];
  if (!line.querySelector(".state")) {
    const st = h("span", {});
    setState(st, "ok", "Running");
    line.replaceChildren(st, h("span", { class: "rest" }));
  }
  setText(line.querySelector(".rest"), parts.join(" · "));
}

function attentionItems() {
  const out = [];
  for (const j of S.jobs) {
    if (!j.running && j.last_ok === false) out.push({ id: `fail-${j.name}-${j.last_end}`, cls: "bad", word: "Failed", text: `${j.label} at ${clock(j.last_end)}: ${j.last_summary}`, action: { label: "Run again", fn: () => runJob(j.name) } });
  }
  if (!S.scheduler.running) out.push({ id: "sched", cls: "warn", word: "Scheduler off", text: "Data will not refresh on its own. Start the server with corro up.", action: { label: "Open jobs", href: "#jobs" } });
  const errs = S.http.last_hour.errors;
  if (errs > 0) out.push({ id: `errs-${errs}`, cls: "bad", word: "Errors", text: `${errs} request${errs === 1 ? "" : "s"} failed on the server in the last hour.`, action: { label: "View logs", href: "#logs" } });
  for (const s of S.services) if (!s.on && s.name === "Ultrafast model") out.push({ id: "ultra", cls: "warn", word: "Not set", text: `Ultrafast is unavailable. ${s.detail}.` });
  return out.slice(0, 4);
}

function renderAttention() {
  const ul = $("#attention");
  const items = attentionItems();
  const sig = JSON.stringify(items.map((i) => i.id + i.text));
  if (ul.dataset.sig === sig) return;
  ul.dataset.sig = sig;
  ul.hidden = items.length === 0;
  ul.replaceChildren(
    ...items.map((i) => {
      const st = h("span", {});
      setState(st, i.cls, i.word);
      return h("li", {}, st, h("span", { class: "text", text: i.text }), i.action ? (i.action.href ? h("a", { href: i.action.href, text: i.action.label }) : h("button", { class: "btn sm", type: "button", onclick: i.action.fn }, i.action.label)) : null);
    }),
  );
}

let chartBars = null;
let chartView = [];

function buildChart() {
  const box = $("#chart");
  chartBars = Array.from({ length: 60 }, () => {
    const b = h("i");
    b.style.height = "2px";
    return b;
  });
  box.replaceChildren(...chartBars);
  box.addEventListener("pointermove", (e) => {
    const rect = box.getBoundingClientRect();
    const i = Math.max(0, Math.min(59, Math.floor(((e.clientX - rect.left) / rect.width) * 60)));
    chartBars.forEach((b, k) => b.classList.toggle("hot", k === i));
    const t = Math.floor(now() / 60000) * 60000 - (59 - i) * 60000;
    const v = chartView[i] || 0;
    setText($("#chartReadout"), `${clock(t).slice(0, 5)} · ${v} request${v === 1 ? "" : "s"}`);
  });
  box.addEventListener("pointerleave", () => {
    chartBars.forEach((b) => b.classList.remove("hot"));
    renderChart();
  });
}

function renderChart() {
  const series = S.http.per_minute.requests;
  chartView = series;
  const max = Math.max(...series);
  const total = series.reduce((a, b) => a + b, 0);
  series.forEach((v, i) => {
    const b = chartBars[i];
    const height = max ? `${Math.max(2, (v / max) * 100)}%` : "2px";
    if (b.style.height !== height) b.style.height = height;
    b.classList.toggle("empty", v === 0);
  });
  const peakAt = max ? series.lastIndexOf(max) : -1;
  const peakTime = peakAt >= 0 ? clock(Math.floor(now() / 60000) * 60000 - (59 - peakAt) * 60000).slice(0, 5) : "";
  const readout = total ? `Last 60 minutes · peak ${max} a minute` : "No requests in the last hour";
  if (!$("#chart").matches(":hover")) setText($("#chartReadout"), readout);
  $("#chart").setAttribute("aria-label", total ? `Requests per minute over the last hour. ${total} in total, peak ${max} at ${peakTime}.` : "Requests per minute. No requests in the last hour.");
}

function renderFigures() {
  const http = S.http;
  const lh = http.last_hour;
  tween($("#fReq"), lh.requests);
  setText($("#fReqSub"), lh.requests ? `Peak ${Math.max(...http.per_minute.requests)} a minute` : "No traffic yet");
  tween($("#fChat"), lh.chats);
  setText($("#fChatSub"), S.chat.active ? `${S.chat.active} answering now` : S.chat.done ? `${n(S.chat.done)} answered since start` : "None yet");
  setText($("#fMed"), http.p50_ms == null ? "–" : ms(http.p50_ms));
  setText($("#fMedSub"), http.p95_ms == null ? "No samples yet" : `95% under ${ms(http.p95_ms)}`);
  tween($("#fErr"), lh.errors);
  setText($("#fErrSub"), !lh.requests ? "No traffic yet" : lh.errors ? `${((lh.errors / lh.requests) * 100).toFixed(1)}% of requests` : "All requests succeeded");
}

const STORE_NAMES = { parma: "Parma", sas: "SAS Market", yerevancity: "Yerevan City" };
const SERVICE_ICONS = { "Ultrafast model": "zap", "Standard model": "cpu", "Web search": "globe", "Live traffic": "route", "Read aloud": "volume-2", "Public tunnel": "link-2" };

function renderOverviewLists() {
  const d = S.data;
  const rows = d.stores.map((s) => ({ icon: "store", title: STORE_NAMES[s.store] || s.store, sub: `Updated ${ago(parseIso(s.newest))}`, right: `${n(s.products)} products` }));
  rows.push({ icon: "arrow-left-right", title: "Exchange rates", sub: `Updated ${ago(parseIso(d.rates.newest))}`, right: `${n(d.rates.quotes)} quotes` });
  rows.push({ icon: "landmark", title: "Central Bank rate", sub: d.central_bank.date ? `Rate of ${d.central_bank.date}` : "No data", right: d.central_bank.scraped ? `Updated ${ago(parseIso(d.central_bank.scraped))}` : "" });
  rows.push({ icon: "map-pin", title: "Locations", sub: `${n(d.locations.stores)} stores`, right: `${n(d.locations.banks)} banks and exchange points` });
  rows.push({ icon: "database", title: "Database", sub: `${n(d.snapshots)} rate snapshots`, right: `${(d.size_bytes / 1048576).toFixed(0)} MB` });
  renderList($("#ovData"), rows, "No data");

  const svc = S.services.map((s) => ({ icon: SERVICE_ICONS[s.name] || "server", title: s.name, sub: s.detail, word: s.on ? "Ready" : "Not set", cls: s.on ? "ok" : "warn" }));
  svc.push({ icon: "link-2", title: "Public tunnel", sub: S.tunnel ? S.tunnel.replace("https://", "") : "Start with corro up and set NGROK_URL", word: S.tunnel ? "Open" : "Off", cls: S.tunnel ? "ok" : "idle" });
  renderList($("#ovSvc"), svc, "");

  renderList(
    $("#ovTools"),
    S.tools.slice(0, 6).map((t) => ({ icon: "wrench", title: t.name, sub: `Average ${ms(t.avg_ms)}${t.errors ? ` · ${t.errors} with errors` : ""}`, right: `${n(t.calls)} call${t.calls === 1 ? "" : "s"}` })),
    "No tool calls yet",
  );
  renderList(
    $("#ovRoutes"),
    S.routes.slice(0, 6).map((r) => ({ icon: "server", title: r.route, sub: `Average ${ms(r.avg_ms)}${r.errors ? ` · ${r.errors} failed` : ""}`, right: `${n(r.count)}` })),
    "No requests yet",
  );
}

function renderJobsView() {
  const sched = S.scheduler;
  const banner = $("#schedBanner");
  banner.hidden = sched.running;
  if (!sched.running && !banner.firstChild) {
    banner.replaceChildren(icon("triangle-alert"), h("span", {}, h("b", { text: "Scheduler off. " }), "Jobs will not run on their own. Start the server with ", h("code", { text: "corro up" }), " to schedule them. You can still run any job by hand."));
  }
  setText($("#jobsStatus"), sched.running ? `Scheduler on since ${clock(sched.since)}. It checks every ${sched.tick_s} seconds.` : "");
  syncJobRows($("#jobList"), jobRows.list, S.jobs, true);
}

function renderNav() {
  const failed = S.jobs.filter((j) => !j.running && j.last_ok === false).length;
  const c = $("#jobsCount");
  c.hidden = failed === 0;
  setText(c, String(failed));
  c.title = `${failed} failed`;
}

function renderAll() {
  if (!S) return;
  renderNav();
  renderConnSub();
  const v = currentView();
  if (v === "overview") {
    renderStatus();
    renderAttention();
    renderFigures();
    renderChart();
    syncJobRows($("#ovJobs"), jobRows.ov, S.jobs, false);
    renderOverviewLists();
  } else if (v === "jobs") {
    renderJobsView();
  } else if (v === "data") {
    const d = S.data;
    setText($("#dataStatus"), `${(d.size_bytes / 1048576).toFixed(0)} MB database · ${n(d.stores.reduce((a, s) => a + s.products, 0))} products · ${n(d.rates.quotes)} exchange quotes · ${n(d.snapshots)} rate snapshots`);
  }
}

const SRC_COLORS = { scheduler: "#6d4bd1", scraper: "#0b6e4f", chat: "#1a66e0", tool: "#0e7490", http: "#a21caf", server: "#3f4650", tts: "#8a5710" };
const srcColor = (s) => SRC_COLORS[s] || "#3f4650";

function highlight(el, text, q) {
  if (!q) {
    el.textContent = text;
    return;
  }
  const lower = text.toLowerCase();
  const needle = q.toLowerCase();
  let at = 0;
  for (;;) {
    const i = lower.indexOf(needle, at);
    if (i < 0) break;
    if (i > at) el.append(text.slice(at, i));
    el.append(h("mark", { text: text.slice(i, i + needle.length) }));
    at = i + needle.length;
  }
  if (at < text.length) el.append(text.slice(at));
}

function lineEl(l, q, fresh) {
  const t = new Date(parseIso(l.at));
  const time = `${t.toLocaleTimeString("en-GB", { hour12: false })}.${String(t.getMilliseconds()).padStart(3, "0")}`;
  const msg = h("span", { class: "msg" });
  highlight(msg, l.msg, q);
  return h("li", { class: `line ${l.level}${fresh ? " fresh" : ""}` }, h("span", { class: "no", text: String(l.id) }), h("time", { text: time }), h("span", { class: "lv", text: l.level.toUpperCase() }), h("span", { class: "src", style: `color:${srcColor(l.source)}`, text: `[${l.source}]` }), msg);
}

let follow = true;
let unread = 0;
const promptLine = h("li", { class: "prompt-line", "aria-hidden": "true" }, h("span", { class: "ps", text: "❯" }), h("span", { class: "cursor" }));

function logPasses(l) {
  const level = $("#logLevel").value;
  if (level === "warn" && l.level === "info") return false;
  if (level === "error" && l.level !== "error") return false;
  const src = $("#logSource").value;
  if (src && l.source !== src) return false;
  const q = $("#logQ").value.trim().toLowerCase();
  return !q || `${l.source} ${l.msg}`.toLowerCase().includes(q);
}

function syncSources() {
  const sel = $("#logSource");
  const have = new Set(Array.from(sel.options, (o) => o.value));
  for (const s of new Set(logs.map((l) => l.source))) if (!have.has(s)) sel.append(new Option(s, s));
}

function renderTermLive() {
  const el = $("#termLive");
  const live = connKey === "live";
  const key = live ? (follow ? "stream" : "pause") : "off";
  if (el.dataset.k === key) return;
  el.dataset.k = key;
  el.className = `term-live${key === "stream" ? " on" : ""}`;
  el.replaceChildren(icon(key === "stream" ? "activity" : key === "pause" ? "circle-pause" : "wifi-off"), h("span", { text: key === "stream" ? "streaming" : key === "pause" ? "paused" : "disconnected" }));
}

function setFollow(v, scroll = true) {
  follow = v;
  $("#logFollow").setAttribute("aria-pressed", String(v));
  if (v) {
    unread = 0;
    $("#jump").hidden = true;
    if (scroll) {
      const list = $("#logList");
      list.scrollTop = list.scrollHeight;
    }
  }
  renderTermLive();
}

function renderLogs() {
  syncSources();
  const list = $("#logList");
  const q = $("#logQ").value.trim();
  const shown = logs.filter(logPasses);
  list.replaceChildren(...(shown.length ? shown.map((l) => lineEl(l, q)) : [h("li", { class: "empty-note", text: logs.length ? "No lines match the filter." : "No log lines yet." })]), promptLine);
  const errs = logs.filter((l) => l.level === "error").length;
  const warns = logs.filter((l) => l.level === "warn").length;
  setText($("#logStatus"), `${n(shown.length)} of ${n(logs.length)} lines · ${errs} error${errs === 1 ? "" : "s"} · ${warns} warning${warns === 1 ? "" : "s"}`);
  if (follow) list.scrollTop = list.scrollHeight;
}

function renderMiniLog() {
  $("#ovLog").replaceChildren(...(logs.length ? logs.slice(-6).map((l) => lineEl(l)) : [h("li", { class: "empty-note", text: "No log lines yet." })]));
}

function addLog(l) {
  logs.push(l);
  if (logs.length > LOG_MAX) logs.shift();
  if (currentView() === "overview") renderMiniLog();
  if (currentView() !== "logs") return;
  if (!logPasses(l)) return;
  const list = $("#logList");
  if (list.firstChild && list.firstChild.classList.contains("empty-note")) list.firstChild.remove();
  list.insertBefore(lineEl(l, $("#logQ").value.trim(), follow), promptLine);
  while (list.childElementCount > LOG_MAX + 1) list.firstChild.remove();
  syncSources();
  if (follow) list.scrollTop = list.scrollHeight;
  else {
    unread += 1;
    $("#jump").hidden = false;
    setText($("#jumpText"), `${unread} new line${unread === 1 ? "" : "s"}`);
  }
}

async function loadHistory() {
  try {
    const { runs } = await api("/api/ops/history?limit=30");
    const body = $("#histTable tbody");
    if (!runs.length) {
      body.replaceChildren(h("tr", {}, h("td", { colspan: 5, class: "sub", text: "No runs recorded yet." })));
      return;
    }
    body.replaceChildren(
      ...runs.map((r) => {
        const st = h("span", {});
        setState(st, r.ok ? "ok" : "bad", r.ok ? "Done" : "Failed");
        return h("tr", {}, h("td", { text: r.label }), h("td", { text: stamp(r.started) }), h("td", { class: "r", text: dur(r.ended - r.started) }), h("td", {}, st, h("span", { class: "sub", text: ` ${r.summary}` })), h("td", { text: r.via === "manual" ? "By hand" : "Schedule" }));
      }),
    );
  } catch (e) {
    toast(e.message);
  }
}

let off = 0;
const LIM = 25;
let pTimer = 0;

function dataTable(rows, cols) {
  return h(
    "table",
    { class: "tbl" },
    h("thead", {}, h("tr", {}, cols.map((c) => h("th", { class: c.r ? "r" : "", text: c.label })))),
    h("tbody", {}, rows.map((row) => h("tr", {}, cols.map((c) => h("td", { class: c.r ? "r" : "", text: c.fmt ? c.fmt(row[c.key], row) : (row[c.key] ?? "") }))))),
  );
}

async function products(reset) {
  if (reset) off = 0;
  const q = new URLSearchParams({ store: $("#pStore").value, unit: $("#pUnit").value, q: $("#pQ").value, sort: $("#pSort").value, limit: LIM, offset: off });
  try {
    const r = await api(`/api/db/products?${q}`);
    $("#products").replaceChildren(
      r.rows.length
        ? dataTable(r.rows, [
            { key: "store", label: "Store", fmt: (v) => STORE_NAMES[v] || v },
            { key: "name", label: "Name" },
            { key: "price", label: "Price", r: true, fmt: (v) => n(v) },
            { key: "unit_price", label: "Per unit", r: true, fmt: (v, row) => (v == null ? "" : `${n(v)} / ${row.unit}`) },
            { key: "fat", label: "Fat", r: true, fmt: (v) => (v == null ? "" : `${v}%`) },
            { key: "scraped_at", label: "Updated", fmt: (v) => ago(parseIso(v)) },
          ])
        : h("div", { class: "empty-note", text: "No products match." }),
    );
    setText($("#pInfo"), r.total ? `${n(off + 1)}–${n(Math.min(off + LIM, r.total))} of ${n(r.total)}` : "0 results");
    $("#pPrev").disabled = off === 0;
    $("#pNext").disabled = off + LIM >= r.total;
  } catch (e) {
    toast(e.message);
  }
}

async function rates() {
  const q = new URLSearchParams({ currency: $("#rCur").value.trim() || "USD", kind: $("#rKind").value, channel: $("#rCh").value, limit: 100 });
  try {
    const r = await api(`/api/db/rates?${q}`);
    $("#rates").replaceChildren(
      r.rows.length
        ? dataTable(r.rows, [
            { key: "name", label: "Name" },
            { key: "kind", label: "Kind", fmt: (v) => (v === "bank" ? "Bank" : "Exchange point") },
            { key: "buy", label: "Buy", r: true },
            { key: "sell", label: "Sell", r: true },
            { key: "updated_at", label: "Updated", fmt: (v) => (v ? ago(parseIso(v)) : "") },
          ])
        : h("div", { class: "empty-note", text: "No rates match." }),
    );
  } catch (e) {
    toast(e.message);
  }
}

let es = null;
let lastBeat = 0;

function onState(next) {
  S = next;
  skew = S.now - Date.now();
  lastBeat = Date.now();
  renderAll();
}

function connect() {
  es = new EventSource("/api/ops/stream");
  es.onopen = () => setConn("live");
  es.onerror = () => {
    if (es.readyState === EventSource.CLOSED) {
      setConn("offline");
      setTimeout(connect, 3000);
    } else {
      setConn("retry");
    }
  };
  es.addEventListener("hello", (e) => {
    const d = JSON.parse(e.data);
    logs = d.logs;
    if (d.state) onState(d.state);
    renderMiniLog();
    if (currentView() === "logs") renderLogs();
    setConn("live");
  });
  es.addEventListener("state", (e) => {
    onState(JSON.parse(e.data));
    setConn("live");
  });
  es.addEventListener("log", (e) => addLog(JSON.parse(e.data)));
  es.addEventListener("job", (e) => {
    const job = JSON.parse(e.data);
    if (!S) return;
    S.jobs = S.jobs.map((j) => (j.name === job.name ? job : j));
    renderAll();
    if (!job.running && currentView() === "jobs") loadHistory();
  });
}

function lock() {
  $("#shell").replaceChildren(h("div", { class: "locked" }, h("h1", { text: "Not available here" }), h("p", { text: "This panel only works on the computer that runs Corro. Open it at http://localhost:4000." })));
}

function wire() {
  hydrateIcons();
  buildChart();
  window.addEventListener("hashchange", showView);
  window.addEventListener("resize", () => slideTo($("#navHi"), $('#nav a[aria-current="page"]'), "y"));
  document.addEventListener("keydown", (e) => {
    const t = e.target;
    if (e.metaKey || e.ctrlKey || e.altKey || t.closest("input, textarea, select, dialog, [contenteditable]")) return;
    const i = Number(e.key);
    if (i >= 1 && i <= VIEWS.length) {
      location.hash = VIEWS[i - 1];
    } else if (e.key === "/") {
      e.preventDefault();
      location.hash = "logs";
      $("#logQ").focus();
    }
  });
  for (const id of ["#logQ", "#logLevel", "#logSource"]) $(id).addEventListener("input", renderLogs);
  $("#logFollow").addEventListener("click", () => setFollow(!follow));
  $("#jump").addEventListener("click", () => setFollow(true));
  $("#logList").addEventListener("scroll", () => {
    const l = $("#logList");
    const atEnd = l.scrollHeight - l.scrollTop - l.clientHeight < 40;
    if (!atEnd && follow) setFollow(false, false);
    else if (atEnd && !follow) setFollow(true, false);
  });
  $("#logClear").addEventListener("click", () => {
    logs = [];
    renderLogs();
    renderMiniLog();
  });
  $("#logSave").addEventListener("click", () => {
    const text = logs.filter(logPasses).map((l) => `${l.at} ${l.level} ${l.source}: ${l.msg}`).join("\n");
    const a = h("a", { href: URL.createObjectURL(new Blob([text], { type: "text/plain" })), download: `corro-log-${new Date().toISOString().slice(0, 16).replace(/[:T]/g, "-")}.txt` });
    a.click();
    URL.revokeObjectURL(a.href);
  });
  $("#pQ").addEventListener("input", () => {
    clearTimeout(pTimer);
    pTimer = setTimeout(() => products(true), 300);
  });
  for (const id of ["#pStore", "#pUnit", "#pSort"]) $(id).addEventListener("change", () => products(true));
  $("#pPrev").addEventListener("click", () => {
    off = Math.max(0, off - LIM);
    products();
  });
  $("#pNext").addEventListener("click", () => {
    off += LIM;
    products();
  });
  for (const id of ["#rKind", "#rCh", "#rCur"]) $(id).addEventListener("change", rates);
  labWire();
  setInterval(() => {
    renderAll();
    if (lastBeat && Date.now() - lastBeat > 7000 && es && es.readyState === EventSource.OPEN) setConn("stale");
  }, 1000);
}

async function boot() {
  setConn("connecting");
  try {
    const first = await api("/api/ops/state");
    wire();
    onState(first);
    showView();
    renderMiniLog();
    connect();
  } catch (e) {
    if (e.status === 403) lock();
    else {
      wire();
      showView();
      setConn("offline");
      toast(e.message);
    }
  }
}
