"use strict";

let monacoLoad = null;

function loadMonaco() {
  if (monacoLoad) return monacoLoad;
  monacoLoad = new Promise((resolve, reject) => {
    document.head.append(h("link", { rel: "stylesheet", href: "/vendor/monaco/monaco.css" }));
    const s = h("script", { src: "/vendor/monaco/monaco.js" });
    s.onload = () => {
      defineTheme(window.monaco);
      resolve(window.monaco);
    };
    s.onerror = () => {
      monacoLoad = null;
      reject(new Error("Could not load the code editor."));
    };
    document.head.append(s);
  });
  return monacoLoad;
}

function defineTheme(m) {
  m.editor.defineTheme("corro", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "string.key.json", foreground: "0b5cad" },
      { token: "string.value.json", foreground: "0b6e4f" },
      { token: "number.json", foreground: "8a5710" },
      { token: "keyword.json", foreground: "a21caf" },
      { token: "delimiter.bracket.json", foreground: "6e6e76" },
      { token: "delimiter.comma.json", foreground: "6e6e76" },
      { token: "delimiter.colon.json", foreground: "6e6e76" },
      { token: "comment.json", foreground: "a1a1aa" },
    ],
    colors: {
      "editor.background": "#ffffff",
      "editor.foreground": "#0d0d0d",
      "editorLineNumber.foreground": "#a1a1aa",
      "editorLineNumber.activeForeground": "#0d0d0d",
      "editor.lineHighlightBackground": "#f8f8f9",
      "editor.lineHighlightBorder": "#00000000",
      "editor.selectionBackground": "#cfe1ff",
      "editorCursor.foreground": "#0d0d0d",
      "editorIndentGuide.background1": "#ececef",
      "editorIndentGuide.activeBackground1": "#dcdce1",
      "editorWidget.background": "#ffffff",
      "editorWidget.border": "#ececef",
      "editorSuggestWidget.background": "#ffffff",
      "editorSuggestWidget.border": "#ececef",
      "editorSuggestWidget.selectedBackground": "#f3f5f7",
      "editorHoverWidget.background": "#ffffff",
      "editorHoverWidget.border": "#ececef",
      "scrollbarSlider.background": "#0d0d0d1a",
      "scrollbarSlider.hoverBackground": "#0d0d0d33",
      "editorGutter.background": "#ffffff",
      "editor.findMatchBackground": "#ffe9a8",
    },
  });
}

const EDITOR_OPTIONS = {
  theme: "corro",
  fontFamily: 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", Consolas, monospace',
  fontSize: 13,
  lineHeight: 20,
  minimap: { enabled: false },
  scrollBeyondLastLine: false,
  automaticLayout: true,
  tabSize: 2,
  padding: { top: 12, bottom: 12 },
  overviewRulerLanes: 0,
  hideCursorInOverviewRuler: true,
  renderLineHighlight: "line",
  folding: true,
  glyphMargin: false,
  lineNumbersMinChars: 3,
  scrollbar: { verticalScrollbarSize: 10, horizontalScrollbarSize: 10 },
  fixedOverflowWidgets: true,
  quickSuggestions: { strings: true, other: true, comments: false },
  guides: { indentation: true, bracketPairs: false },
  bracketPairColorization: { enabled: false },
  contextmenu: true,
  wordWrap: "on",
};

function makeEditor(el, uri, value, extra) {
  const m = window.monaco;
  el.replaceChildren();
  const model = m.editor.createModel(value, "json", m.Uri.parse(uri));
  return m.editor.create(el, { ...EDITOR_OPTIONS, model, ...extra });
}

const lab = { ready: false, defs: [], tab: "tool", part: "body", toolEd: null, toolOut: null, reqEd: null, reqOut: null, running: false };

const TOOL_EXAMPLES = {
  compare_basket: { items: [{ item: "milk", quantity: 2 }, { item: "eggs", quantity: 12 }, { item: "rice", quantity: 1 }], location: "Arabkir, Yerevan" },
  find_product: { query: "cocoa", names: ["կակաո", "какао"], brand: "Bonilat", details: true },
  product_details: { refs: ["sas:3979"] },
  best_exchange_rate: { currency: "USD", action: "sell", amount: 200, location: "Arabkir, Yerevan", transport: "taxi" },
  company_lookup: { query: "Ucom" },
  nearest_stores: { location: "Arabkir, Yerevan", transport: "auto" },
};

const PRESETS = [
  { label: "Health check", method: "GET", path: "/api/health" },
  { label: "List tools", method: "GET", path: "/api/tools" },
  { label: "Server state", method: "GET", path: "/api/ops/state" },
  { label: "Job history", method: "GET", path: "/api/ops/history?limit=10" },
  { label: "Database summary", method: "GET", path: "/api/db/summary" },
  { label: "Products: milk", method: "GET", path: "/api/db/products?q=milk&sort=unit_price&limit=5" },
  { label: "Rates: USD cash", method: "GET", path: "/api/db/rates?currency=USD&channel=cash&limit=5" },
  { label: "Plugins", method: "GET", path: "/api/plugins" },
  { label: "Find a product", method: "POST", path: "/api/tool/find_product", body: { query: "milk" } },
  { label: "Compare a basket", method: "POST", path: "/api/tool/compare_basket", body: { items: [{ item: "milk" }, { item: "eggs" }] } },
  { label: "Best exchange rate", method: "POST", path: "/api/tool/best_exchange_rate", body: { currency: "USD", action: "sell", amount: 200 } },
  { label: "Chat, one reply (uses the model)", method: "POST", path: "/api/chat", body: { messages: [{ role: "user", content: "Where is milk cheapest?" }] } },
  { label: "Chat, event stream (first 6 s)", method: "POST", path: "/api/chat/stream", body: { messages: [{ role: "user", content: "Hi" }] } },
  { label: "Run the Central Bank job", method: "POST", path: "/api/ops/jobs/cba/run" },
];

const STATUS_TEXT = { 200: "OK", 201: "Created", 202: "Accepted", 204: "No Content", 400: "Bad Request", 403: "Forbidden", 404: "Not Found", 409: "Conflict", 429: "Too Many Requests", 500: "Internal Server Error", 502: "Bad Gateway", 503: "Service Unavailable" };

function skeleton(schema) {
  if (!schema || schema.type !== "object") return {};
  const out = {};
  for (const key of schema.required || []) {
    const p = (schema.properties || {})[key] || {};
    out[key] = p.enum ? p.enum[0] : p.type === "number" || p.type === "integer" ? 0 : p.type === "boolean" ? false : p.type === "array" ? [] : p.type === "object" ? {} : "";
  }
  return out;
}

function pretty(text) {
  try {
    return { text: JSON.stringify(JSON.parse(text), null, 2), json: true };
  } catch {
    return { text, json: false };
  }
}

function showOut(ed, raw) {
  const p = pretty(raw);
  window.monaco.editor.setModelLanguage(ed.getModel(), p.json ? "json" : "plaintext");
  ed.setValue(p.text);
  ed.setScrollTop(0);
}

function setMeta(el, r) {
  if (r.error) {
    el.replaceChildren(h("span", { class: "state bad" }, icon("circle-x"), r.error));
    return;
  }
  const cls = r.status < 400 ? "ok" : r.status < 500 ? "warn" : "bad";
  const parts = [h("span", { class: `state ${cls}` }, icon(cls === "ok" ? "circle-check" : cls === "warn" ? "triangle-alert" : "circle-x"), `${r.status} ${STATUS_TEXT[r.status] || r.statusText || ""}`.trim())];
  for (const t of [`${r.ms} ms`, bytes(r.size)]) parts.push(h("span", { class: "sep", text: "·" }), h("span", { class: "num", text: t }));
  el.replaceChildren(...parts);
}

function applySchemas() {
  const m = window.monaco;
  if (!m) return;
  const schemas = [];
  const def = lab.defs.find((d) => d.name === $("#tName").value);
  if (def && def.parameters) schemas.push({ uri: "inmemory://schema/tool-args", fileMatch: ["inmemory://corro/tool-args.json"], schema: def.parameters });
  const hit = /^\/api\/tool\/([^/?#]+)/.exec($("#rPath").value.trim());
  const rdef = hit && lab.defs.find((d) => d.name === hit[1]);
  if (rdef && rdef.parameters) schemas.push({ uri: "inmemory://schema/request-body", fileMatch: ["inmemory://corro/request-body.json"], schema: rdef.parameters });
  m.json.jsonDefaults.setDiagnosticsOptions({ validate: true, allowComments: false, enableSchemaRequest: false, schemas });
}

function describeTool(def) {
  const props = (def.parameters && def.parameters.properties) || {};
  const req = new Set((def.parameters && def.parameters.required) || []);
  const list = Object.entries(props).map(([k, v]) => `${k} (${v.type || "any"}${req.has(k) ? ", required" : ""})`);
  const d = $("#tDesc");
  d.replaceChildren(h("span", { text: def.description || "" }), list.length ? h("br") : null, list.length ? h("span", { class: "mono", text: list.join(" · ") }) : null);
}

function pickTool(name) {
  const def = lab.defs.find((d) => d.name === name);
  if (!def) return;
  describeTool(def);
  applySchemas();
  lab.toolEd.setValue(JSON.stringify(TOOL_EXAMPLES[name] || skeleton(def.parameters), null, 2));
}

async function initLab() {
  const m = await loadMonaco();
  lab.defs = await api("/api/tools");
  const sel = $("#tName");
  sel.replaceChildren(...lab.defs.map((d) => new Option(d.name, d.name)));
  lab.toolEd = makeEditor($("#tEditor"), "inmemory://corro/tool-args.json", "{}", {});
  lab.toolOut = makeEditor($("#tOut"), "inmemory://corro/tool-out.json", "", { readOnly: true, domReadOnly: true, renderLineHighlight: "none" });
  lab.reqEd = makeEditor($("#rEditor"), "inmemory://corro/request-body.json", "", {});
  lab.reqOut = makeEditor($("#rOut"), "inmemory://corro/request-out.json", "", { readOnly: true, domReadOnly: true, renderLineHighlight: "none" });
  lab.toolEd.addCommand(m.KeyMod.CtrlCmd | m.KeyCode.Enter, runToolCall);
  lab.reqEd.addCommand(m.KeyMod.CtrlCmd | m.KeyCode.Enter, sendRequest);
  pickTool(sel.value);
  setMethod($("#rMethod").value);
  lab.ready = true;
}

async function labEnter() {
  slideTo($("#labTabs .seg-hi"), $('#labTabs [aria-selected="true"]'), "x");
  slideTo($("#rTabs .seg-hi"), $('#rTabs [aria-selected="true"]'), "x");
  renderRecent();
  if (lab.ready || lab.loading) return;
  lab.loading = true;
  try {
    await initLab();
  } catch (e) {
    toast(e.message);
    for (const id of ["#tEditor", "#tOut", "#rEditor", "#rOut"]) $(id).replaceChildren(h("div", { class: "editor-wait", text: "The editor could not start." }));
  }
  lab.loading = false;
}

function setLabTab(tab) {
  lab.tab = tab;
  for (const b of document.querySelectorAll("#labTabs button")) b.setAttribute("aria-selected", String(b.dataset.tab === tab));
  for (const id of ["tool", "http", "smoke"]) $(`#lab-${id}`).hidden = id !== tab;
  slideTo($("#labTabs .seg-hi"), $('#labTabs [aria-selected="true"]'), "x");
  slideTo($("#rTabs .seg-hi"), $('#rTabs [aria-selected="true"]'), "x");
  $("#recentBlock").hidden = tab === "smoke" || !loadRecent().length;
  if (lab.ready) for (const ed of [lab.toolEd, lab.toolOut, lab.reqEd, lab.reqOut]) ed.layout();
}

function setMethod(method) {
  const get = method === "GET";
  if (lab.reqEd) lab.reqEd.updateOptions({ readOnly: get });
  $("#rEditor").style.opacity = get ? "0.5" : "1";
}

function loadRecent() {
  try {
    return JSON.parse(localStorage.getItem("corro.lab.recent") || "[]");
  } catch {
    return [];
  }
}

function pushRecent(entry) {
  const key = (e) => `${e.kind}|${e.method}|${e.path}|${e.body || ""}`;
  const list = [entry, ...loadRecent().filter((e) => key(e) !== key(entry))].slice(0, 8);
  localStorage.setItem("corro.lab.recent", JSON.stringify(list));
  renderRecent();
}

function renderRecent() {
  const list = loadRecent();
  $("#recentBlock").hidden = lab.tab === "smoke" || !list.length;
  const ul = $("#recent");
  ul.replaceChildren(
    ...list.map((e, i) => {
      const cls = e.status < 400 ? "ok" : e.status < 500 ? "warn" : "bad";
      return h(
        "li",
        { class: "row plain" },
        tile(e.kind === "tool" ? "wrench" : "braces"),
        h("div", {}, h("div", { class: "title mono", text: e.kind === "tool" ? e.name : `${e.method} ${e.path}` }), h("div", { class: "sub num", text: `${e.status} · ${e.ms} ms · ${clock(e.at)}` })),
        h("button", { class: "btn sm", type: "button", onclick: () => restoreRecent(i) }, icon("rotate-ccw"), "Load"),
      );
    }),
  );
}

function restoreRecent(i) {
  const e = loadRecent()[i];
  if (!e || !lab.ready) return;
  if (e.kind === "tool") {
    setLabTab("tool");
    $("#tName").value = e.name;
    describeTool(lab.defs.find((d) => d.name === e.name));
    applySchemas();
    lab.toolEd.setValue(e.body || "{}");
  } else {
    setLabTab("http");
    $("#rMethod").value = e.method;
    $("#rPath").value = e.path;
    setMethod(e.method);
    applySchemas();
    lab.reqEd.setValue(e.body || "");
  }
}

async function runToolCall() {
  if (!lab.ready || lab.running) return;
  const name = $("#tName").value;
  const body = lab.toolEd.getValue().trim() || "{}";
  try {
    JSON.parse(body);
  } catch (e) {
    setMeta($("#tMeta"), { error: `The arguments are not valid JSON: ${e.message}` });
    return;
  }
  lab.running = true;
  const btn = $("#tRun");
  btn.disabled = true;
  btn.replaceChildren(icon("loader-circle", "spin"), "Running");
  const t0 = performance.now();
  try {
    const res = await fetch(`/api/tool/${encodeURIComponent(name)}`, { method: "POST", headers: { "content-type": "application/json" }, body });
    const text = await res.text();
    const took = Math.round(performance.now() - t0);
    showOut(lab.toolOut, text);
    setMeta($("#tMeta"), { status: res.status, statusText: res.statusText, ms: took, size: new TextEncoder().encode(text).length });
    pushRecent({ kind: "tool", name, method: "POST", path: `/api/tool/${name}`, body, status: res.status, ms: took, at: Date.now() });
  } catch (e) {
    setMeta($("#tMeta"), { error: e.message });
  }
  btn.disabled = false;
  btn.replaceChildren(icon("play"), "Run", h("kbd", { text: "Ctrl ↵" }));
  lab.running = false;
}

async function readStream(res, ctrl, seconds) {
  const reader = res.body.getReader();
  const dec = new TextDecoder();
  let text = "";
  const timer = setTimeout(() => ctrl.abort(), seconds * 1000);
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      text += dec.decode(value, { stream: true });
    }
  } catch {
    text += "\n[stopped after " + seconds + " s]";
  }
  clearTimeout(timer);
  return text;
}

async function sendRequest() {
  if (!lab.ready || lab.running) return;
  const method = $("#rMethod").value;
  const path = "/" + $("#rPath").value.trim().replace(/^\/+/, "");
  const body = method === "POST" ? lab.reqEd.getValue().trim() : "";
  if (body) {
    try {
      JSON.parse(body);
    } catch (e) {
      setMeta($("#rMeta"), { error: `The body is not valid JSON: ${e.message}` });
      return;
    }
  }
  lab.running = true;
  const btn = $("#rSend");
  btn.disabled = true;
  btn.replaceChildren(icon("loader-circle", "spin"), "Sending");
  const ctrl = new AbortController();
  const t0 = performance.now();
  try {
    const res = await fetch(path, { method, headers: body ? { "content-type": "application/json" } : {}, body: body || undefined, signal: ctrl.signal });
    const stream = (res.headers.get("content-type") || "").includes("text/event-stream");
    const text = stream ? await readStream(res, ctrl, 6) : await res.text();
    const took = Math.round(performance.now() - t0);
    showOut(lab.reqOut, text);
    const hdrs = [...res.headers.entries()].sort((a, b) => a[0].localeCompare(b[0]));
    $("#rHdrs").replaceChildren(...hdrs.map(([k, v]) => h("div", {}, h("span", { class: "k", text: k }), h("span", { class: "v", text: v }))));
    setMeta($("#rMeta"), { status: res.status, statusText: res.statusText, ms: took, size: new TextEncoder().encode(text).length });
    pushRecent({ kind: "http", method, path, body, status: res.status, ms: took, at: Date.now() });
  } catch (e) {
    setMeta($("#rMeta"), { error: e.message });
  }
  btn.disabled = false;
  btn.replaceChildren(icon("send"), "Send", h("kbd", { text: "Ctrl ↵" }));
  lab.running = false;
}

function setRespPart(part) {
  lab.part = part;
  for (const b of document.querySelectorAll("#rTabs button")) b.setAttribute("aria-selected", String(b.dataset.part === part));
  slideTo($("#rTabs .seg-hi"), $('#rTabs [aria-selected="true"]'), "x");
  $("#rOut").hidden = part !== "body";
  $("#rHdrs").hidden = part !== "headers";
  if (part === "body" && lab.ready) lab.reqOut.layout();
}

function formatEditor(ed) {
  if (!ed) return;
  const p = pretty(ed.getValue());
  if (p.json) ed.setValue(p.text);
  else toast("Fix the JSON first, then format it.");
}

async function copyText(text, label) {
  try {
    await navigator.clipboard.writeText(text);
    toast(`${label} copied`);
  } catch {
    toast("Copy is blocked by the browser here");
  }
}

async function smoke() {
  const out = $("#smokeOut");
  const sum = $("#smokeSum");
  out.replaceChildren();
  sum.hidden = false;
  $("#smoke").disabled = true;
  const basket = TOOL_EXAMPLES.compare_basket;
  const checks = [
    ["compare_basket", basket, (r) => r.single_store_totals_amd?.length > 0 && r.prices_as_of && r.cheapest_split],
    ["compare_basket reports an unknown item", { items: [{ item: "unobtainium" }] }, (r) => r.not_found?.[0] === "unobtainium"],
    ["find_product", TOOL_EXAMPLES.find_product, (r) => r.cheapest_per_store?.length > 0],
    ["find_product with an unknown product", { query: "unobtainium" }, (r) => !!r.error],
    ["find_product with a staple", { query: "milk" }, (r) => r.matched_by === "staple" && r.cheapest_per_store?.length > 0],
    ["best_exchange_rate USD", { currency: "USD", action: "buy", amount: 200 }, (r) => r.best?.length > 0 && r.vs_central_bank],
    ["best_exchange_rate EUR", { currency: "EUR", action: "sell" }, (r) => r.best?.length > 0],
    ["company_lookup by tax ID (live register)", { query: "00024873" }, (r) => r.found && r.companies?.[0]?.taxId === "00024873" && r.companies[0].signals?.length],
    ["nearest_stores (live geocoding and routing)", TOOL_EXAMPLES.nearest_stores, (r) => r.nearest?.length === 3 && r.nearest.every((x) => x.km_one_way > 0 && x.km_one_way < 10)],
    ["compare_basket adds the trip cost", { items: basket.items, location: "Erebuni, Yerevan", transport: "taxi" }, (r) => r.trip?.nearest?.length && r.single_store_totals_amd.every((s) => s.grand_total_amd > s.total)],
    ["compare_basket with an unknown place gives a note", { items: [{ item: "milk" }], location: "Zzzz nowhere" }, (r) => !!r.location_note && r.single_store_totals_amd.length > 0],
    ["best_exchange_rate ranks by net", TOOL_EXAMPLES.best_exchange_rate, (r) => r.with_trip?.ranking?.length > 0 && r.with_trip.ranking.every((x) => x.net_amd === x.gross_amd - x.trip_cost_amd && x.address) && r.with_trip.best.open_now !== false],
    ["best_exchange_rate buy adds the trip", { currency: "EUR", action: "buy", amount: 300, location: "Shengavit, Yerevan" }, (r) => r.with_trip?.ranking?.every((x) => x.net_amd === x.gross_amd + x.trip_cost_amd)],
    ["company_lookup with no match", { query: "Zzqxj Nonexistent Holdings" }, (r) => r.found === false],
  ];
  let passed = 0;
  let done = 0;
  const paint = (running) => {
    const failed = done - passed;
    const st = h("span", {});
    setState(st, running ? "run" : failed ? "bad" : "ok", running ? `Running ${done + 1} of ${checks.length}` : failed ? `${failed} failed` : "All passed");
    sum.replaceChildren(st, h("span", { class: "sub", text: `${passed} of ${checks.length} passed` }));
  };
  paint(true);
  for (const [label, args, ok] of checks) {
    const name = label.split(" ")[0];
    let pass = false;
    let note = "";
    try {
      const r = await post(`/api/tool/${name}`, args);
      pass = !!ok(r);
      note = pass ? "" : JSON.stringify(r).slice(0, 140);
    } catch (e) {
      note = e.message;
    }
    done += 1;
    if (pass) passed += 1;
    const st = h("span", {});
    setState(st, pass ? "ok" : "bad", pass ? "Pass" : "Fail");
    out.append(h("li", {}, st, h("span", {}, label, note ? h("div", { class: "sub mono", text: note }) : null)));
    paint(done < checks.length);
  }
  $("#smoke").disabled = false;
}

let chatCtrl = null;
const chatHistory = [];

async function chat() {
  const text = $("#cQ").value.trim();
  if (!text) return;
  chatHistory.push({ role: "user", content: text });
  const turn = h("div", { class: "turn" }, h("div", { class: "ask", text }));
  $("#cOut").append(turn);
  $("#cGo").disabled = true;
  $("#cStop").disabled = false;
  chatCtrl = new AbortController();
  const t0 = performance.now();
  let firstText = null;
  let firstThink = null;
  let think = null;
  let ans = null;
  const tools = {};
  const counts = {};
  const info = () => setText($("#cInfo"), [counts.step ? `${counts.step} step${counts.step === 1 ? "" : "s"}` : "", counts.tool_start ? `${counts.tool_start} tool call${counts.tool_start === 1 ? "" : "s"}` : "", firstThink ? `first thinking ${firstThink} ms` : "", firstText ? `first text ${firstText} ms` : ""].filter(Boolean).join(" · "));
  const on = (type, d) => {
    counts[type] = (counts[type] || 0) + 1;
    const t = Math.round(performance.now() - t0);
    if (type === "step") {
      think = null;
      ans = null;
    } else if (type === "thinking") {
      firstThink ??= t;
      if ($("#cThink").checked) {
        if (!think) {
          think = h("div", { class: "think" });
          turn.append(think);
        }
        think.textContent += d.text;
      }
    } else if (type === "text") {
      firstText ??= t;
      if (!ans) {
        ans = h("div", { class: "answer" });
        turn.append(ans);
      }
      ans.textContent += d.text;
    } else if (type === "tool_start") {
      const args = h("div", { class: "args" });
      const box = h("div", { class: "toolcall" }, h("div", { class: "name" }, icon("wrench"), d.name), args);
      tools[d.id] = { box, args };
      turn.append(box);
    } else if (type === "tool_args") {
      if (tools[d.id]) tools[d.id].args.textContent += d.delta;
    } else if (type === "tool_result") {
      const tl = tools[d.id];
      if (tl) tl.box.append(h("details", {}, h("summary", { text: `${d.result?.error ? "Error" : "Result"} in ${d.ms} ms` }), h("pre", { text: JSON.stringify(d.result, null, 2) })));
    } else if (type === "done") {
      if (!ans) turn.append(h("div", { class: "answer", text: d.reply }));
      turn.append(h("div", { class: "sub num", text: `Done in ${d.ms} ms, ${d.steps} step${d.steps === 1 ? "" : "s"}` }));
      chatHistory.push({ role: "assistant", content: d.reply });
    } else if (type === "notice") {
      turn.append(h("div", { class: "sub", text: d.message }));
    } else if (type === "error") {
      const st = h("span", {});
      setState(st, "bad", "Error");
      turn.append(h("div", {}, st, ` ${d.message}`));
    }
    info();
  };
  try {
    const res = await fetch("/api/chat/stream", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ messages: chatHistory, thinking: $("#cThink").checked }), signal: chatCtrl.signal });
    if (!res.ok) throw new Error((await res.json().catch(() => ({}))).error || res.status);
    const reader = res.body.getReader();
    const dec = new TextDecoder();
    let buf = "";
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      buf += dec.decode(value, { stream: true });
      let i;
      while ((i = buf.indexOf("\n\n")) >= 0) {
        const frame = buf.slice(0, i);
        buf = buf.slice(i + 2);
        const ev = /^event: (.+)$/m.exec(frame)?.[1];
        const data = /^data: (.+)$/m.exec(frame)?.[1];
        if (ev && data) on(ev, JSON.parse(data));
      }
    }
  } catch (e) {
    turn.append(h("div", { class: e.name === "AbortError" ? "sub" : "", text: e.name === "AbortError" ? "Stopped" : e.message }));
  }
  $("#cGo").disabled = false;
  $("#cStop").disabled = true;
}

function labWire() {
  for (const b of document.querySelectorAll("#labTabs button")) b.addEventListener("click", () => setLabTab(b.dataset.tab));
  for (const b of document.querySelectorAll("#rTabs button")) b.addEventListener("click", () => setRespPart(b.dataset.part));
  window.addEventListener("resize", () => {
    slideTo($("#labTabs .seg-hi"), $('#labTabs [aria-selected="true"]'), "x");
    slideTo($("#rTabs .seg-hi"), $('#rTabs [aria-selected="true"]'), "x");
  });
  $("#tName").addEventListener("change", () => pickTool($("#tName").value));
  $("#tRun").addEventListener("click", runToolCall);
  $("#tFormat").addEventListener("click", () => formatEditor(lab.toolEd));
  $("#tReset").addEventListener("click", () => pickTool($("#tName").value));
  $("#tCopy").addEventListener("click", () => lab.ready && copyText(lab.toolOut.getValue(), "Response"));
  const preset = $("#rPreset");
  preset.replaceChildren(new Option("Samples", ""), ...PRESETS.map((p, i) => new Option(`${p.method}  ${p.label}`, String(i))));
  $("#rPaths").replaceChildren(...PRESETS.map((p) => h("option", { value: p.path })));
  preset.addEventListener("change", () => {
    const p = PRESETS[Number(preset.value)];
    preset.value = "";
    if (!p || !lab.ready) return;
    $("#rMethod").value = p.method;
    $("#rPath").value = p.path;
    setMethod(p.method);
    applySchemas();
    lab.reqEd.setValue(p.body ? JSON.stringify(p.body, null, 2) : "");
  });
  $("#rMethod").addEventListener("change", () => setMethod($("#rMethod").value));
  $("#rPath").addEventListener("input", applySchemas);
  $("#rPath").addEventListener("keydown", (e) => e.key === "Enter" && sendRequest());
  $("#rSend").addEventListener("click", sendRequest);
  $("#rFormat").addEventListener("click", () => formatEditor(lab.reqEd));
  $("#rCopy").addEventListener("click", () => lab.ready && copyText(lab.part === "headers" ? $("#rHdrs").innerText : lab.reqOut.getValue(), lab.part === "headers" ? "Headers" : "Response"));
  $("#recentClear").addEventListener("click", () => {
    localStorage.removeItem("corro.lab.recent");
    renderRecent();
  });
  $("#smoke").addEventListener("click", smoke);
  $("#cGo").addEventListener("click", chat);
  $("#cStop").addEventListener("click", () => chatCtrl?.abort());
  $("#cClear").addEventListener("click", () => {
    chatHistory.length = 0;
    $("#cOut").replaceChildren();
    setText($("#cInfo"), "");
  });
}
