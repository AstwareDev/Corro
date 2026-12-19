/* eslint-disable @typescript-eslint/no-explicit-any */
import type { ChatMessage, ToolRun } from "./api";
import type { Lang, T } from "./i18n";
import { copyFor, type SourcesCopy } from "./sourcesCopy";

export type SourceKind = "store" | "rates" | "register" | "web" | "route" | "plugin" | "food" | "taxi" | "other";

export interface SourceCall {
  id: string;
  tool: string;
  label: string;
  detail: string;
  ms?: number;
  ok: boolean;
  error?: string;
  args?: Record<string, unknown>;
}
export interface SourceLink {
  title: string;
  url: string;
  domain: string;
}
export interface SourceEntry {
  key: string;
  kind: SourceKind;
  name: string;
  domain?: string;
  logo?: string;
  url?: string;
  what: string[];
  asOf: number | null;
  links: SourceLink[];
  calls: SourceCall[];
  failed: number;
}
export interface Turn {
  id: string;
  question: string;
  entries: SourceEntry[];
  calls: number;
  ms: number;
  failed: number;
}

const HIDDEN = new Set(["show_widget", "ask_user"]);

export const STALE_HOURS: Partial<Record<SourceKind, number>> = { store: 96, rates: 8 };

const STORES = {
  parma: { key: "store:parma", name: "Parma", domain: "parma.am", logo: "/logos/parma.png" },
  sas: { key: "store:sas", name: "SAS Market", domain: "sas.am", logo: "/logos/sas-tile.png" },
  city: { key: "store:city", name: "Yerevan City", domain: "yerevan-city.am", logo: "/logos/yerevan-city.png" },
};

function storeOf(name: unknown) {
  const n = String(name ?? "").toLowerCase();
  if (/\bsas\b/.test(n)) return STORES.sas;
  if (/parma|պարմա/.test(n)) return STORES.parma;
  if (/yerevan\s*city|yerevancity|երևան\s*սիթի/.test(n)) return STORES.city;
  return null;
}

const arr = (v: unknown): any[] => (Array.isArray(v) ? v : []);
const text = (v: unknown, max = 90): string => {
  const s = typeof v === "string" ? v.replace(/\s+/g, " ").trim() : "";
  return s.length > max ? `${s.slice(0, max - 1).trimEnd()}…` : s;
};
const when = (v: unknown): number | null => {
  const t = typeof v === "string" ? Date.parse(v) : NaN;
  return Number.isFinite(t) ? t : null;
};
export const hostOf = (u: unknown): string => {
  try {
    return new URL(String(u)).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
};
const link = (title: unknown, url: unknown, domain?: unknown): SourceLink | null => {
  const u = typeof url === "string" && /^https?:\/\//.test(url) ? url : "";
  if (!u) return null;
  const d = text(domain, 60) || hostOf(u);
  return { title: text(title, 110) || d, url: u, domain: d };
};

const failedOf = (res: any) => Boolean(res?.error) || res?.ok === false;

function detailOf(r: ToolRun, res: any): string {
  const a: any = r.args ?? {};
  switch (r.name) {
    case "compare_basket":
      return text(arr(a.items).map((i) => (Number(i.quantity) > 1 ? `${i.item} ×${i.quantity}` : i.item)).join(", "));
    case "find_product":
    case "browse_category":
      return text([a.query, a.brand].filter(Boolean).join(" · "));
    case "brand_reputation":
      return text(a.brand);
    case "product_details":
      return text(arr(a.refs).join(", "));
    case "best_exchange_rate":
      return text([a.currency, a.action, a.amount].filter(Boolean).join(" "));
    case "company_lookup":
    case "food_facts":
    case "web_search":
      return text(a.query ?? a.barcode);
    case "nearest_stores":
      return text(a.location);
    case "taxi_price":
      return text(`${a.from ?? ""} → ${a.to ?? ""}`);
    case "web_extract":
      return text(arr(a.urls).map(hostOf).filter(Boolean).join(", "));
    case "web_crawl":
    case "web_map":
      return text(hostOf(a.url));
    case "web_research":
      return text(a.question);
    case "ycity__search_products":
      return text(a.query);
    case "ycity__add_to_cart": {
      const name = text(res?.data?.addedItem?.name, 60) || `#${a.productId ?? ""}`;
      return a.grams ? `${name} · ${a.grams} g` : a.count ? `${name} × ${a.count}` : name;
    }
    case "ycity__remove_from_cart":
      return `#${a.productId ?? ""}`;
    default:
      return "";
  }
}

interface Target {
  key: string;
  kind: SourceKind;
  name: string;
  domain?: string;
  logo?: string;
  url?: string;
  what?: string;
  asOf?: number | null;
  links?: (SourceLink | null)[];
}

const storeTarget = (s: ReturnType<typeof storeOf>, what: string, asOf: unknown, links: (SourceLink | null)[] = []): Target | null =>
  s ? { key: s.key, kind: "store", name: s.name, domain: s.domain, logo: s.logo, url: `https://${s.domain}`, what, asOf: when(asOf), links } : null;

function routeTarget(source: unknown, c: SourcesCopy): Target | null {
  if (source === "osrm") return { key: "route:osm", kind: "route", name: c.names.osm, domain: "openstreetmap.org", url: "https://www.openstreetmap.org", what: c.w.routing };
  if (source === "estimate") return { key: "route:estimate", kind: "route", name: c.names.estimate, what: c.w.routingEstimate };
  return null;
}

const webTarget = (c: SourcesCopy, what: string, links: (SourceLink | null)[]): Target => ({ key: "web", kind: "web", name: c.names.web, what, links });

function targetsOf(r: ToolRun, res: any, c: SourcesCopy): Target[] {
  const out: (Target | null)[] = [];
  const n = r.name;
  const rows = (list: any[], pick: (x: any) => unknown) => list.map(pick);

  if (n === "compare_basket") {
    const buy = arr(res.cheapest_split?.buy);
    const names = new Set<string>([...rows(arr(res.single_store_totals_amd), (x) => x.store), ...rows(buy, (x) => x.store), ...rows(arr(res.stores_missing_items), (x) => x.store)].filter(Boolean).map(String));
    for (const s of names) {
      const k = buy.filter((b) => b.store === s).length;
      out.push(storeTarget(storeOf(s), k ? c.w.itemsPriced(k) : c.w.prices, res.prices_as_of));
    }
    if (res.trip) out.push(routeTarget(res.trip.distance_source, c));
  } else if (n === "find_product" || n === "browse_category") {
    const found = [...arr(res.cheapest_per_store), ...arr(res.cheapest_overall)];
    const brands = arr(res.brands);
    const names = new Set<string>([...found.map((x) => x.store), ...brands.flatMap((b) => arr(b.stores)), ...brands.map((b) => b.cheapest?.store)].filter(Boolean).map(String));
    for (const s of names) {
      const mine = [...found, ...brands.map((b) => b.cheapest)].filter((x) => x && x.store === s && x.url).slice(0, 2);
      out.push(storeTarget(storeOf(s), n === "browse_category" ? c.w.brandCompare : c.w.productSearch, res.prices_as_of, mine.map((x) => link(x.product, x.url))));
    }
    if (n === "browse_category") {
      const srcs = arr(res.reputation).flatMap((x) => arr(x.sources));
      if (srcs.length) out.push(webTarget(c, c.w.reputation, srcs.map((s) => link(s.title, s.url, s.domain))));
    }
  } else if (n === "product_details") {
    for (const d of arr(res.details)) {
      out.push(storeTarget(storeOf(d.store), c.w.productPages, null, [link(d.product, d.url)]));
      if (d.ingredients_source === "open_food_facts" || d.open_food_facts_url) {
        out.push({ key: "off", kind: "food", name: c.names.off, domain: "openfoodfacts.org", url: "https://world.openfoodfacts.org", what: c.w.labelData, links: [link(d.product, d.open_food_facts_url)] });
      }
    }
  } else if (n === "brand_reputation") {
    out.push(webTarget(c, c.w.reputation, arr(res.sources).map((s) => link(s.title, s.url, s.domain))));
  } else if (n === "best_exchange_rate") {
    const at = arr(res.best).map((b) => when(b.updated_at)).filter((x): x is number => x != null);
    out.push({ key: "rates", kind: "rates", name: "rate.am", domain: "rate.am", url: "https://www.rate.am", what: c.w.rates, asOf: at.length ? Math.min(...at) : null });
    if (res.vs_central_bank?.date) {
      out.push({ key: "cba", kind: "other", name: c.names.cba, domain: "cba.am", url: "https://www.cba.am", what: c.w.cbaRate(String(res.vs_central_bank.date)), asOf: when(`${res.vs_central_bank.date}T00:00:00Z`) });
    }
    if (res.with_trip) out.push(routeTarget(res.with_trip.distance_source, c));
  } else if (n === "company_lookup") {
    const found = res.found === true;
    out.push({
      key: "register",
      kind: "register",
      name: c.names.register,
      domain: "e-register.moj.am",
      url: "https://e-register.moj.am",
      what: found ? c.matchesN(Number(res.total_matches) || arr(res.companies).length) : c.w.noMatch,
      asOf: when(arr(res.companies)[0]?.fetched_at ?? res.fetched_at),
    });
  } else if (n === "nearest_stores") {
    for (const s of new Set(arr(res.nearest).map((x) => x.store))) out.push(storeTarget(storeOf(s), c.w.locations, null));
    out.push(routeTarget(res.distance_source, c));
  } else if (n === "taxi_price") {
    out.push({ key: "yandex", kind: "taxi", name: c.names.yandex, domain: "taxi.yandex.com", url: "https://taxi.yandex.com/en_am/yerevan/tariff/", what: res.tariff_source === "live" ? c.w.tariffs : c.w.tariffsBuiltIn });
    if (res.traffic) out.push({ key: "mapbox", kind: "route", name: c.names.mapbox, domain: "mapbox.com", url: "https://www.mapbox.com", what: c.w.traffic });
    out.push(routeTarget(res.route_source === "estimate" ? "estimate" : "osrm", c));
  } else if (n === "food_facts") {
    out.push({ key: "off", kind: "food", name: c.names.off, domain: "openfoodfacts.org", url: "https://world.openfoodfacts.org", what: res.found ? text(res.name, 60) || c.w.labelData : c.w.notFound, links: [res.found ? link(res.name, res.url, "openfoodfacts.org") : null] });
  } else if (n === "web_search") {
    const hits = arr(res.hits);
    out.push(webTarget(c, c.w.webResults(hits.length), hits.map((h) => link(h.title, h.url, h.domain))));
  } else if (n === "web_extract" || n === "web_crawl") {
    const pages = arr(res.pages);
    out.push(webTarget(c, c.w.pagesRead(pages.length), pages.map((p) => link(p.title ?? p.url, p.url, p.domain))));
  } else if (n === "web_map") {
    out.push(webTarget(c, c.w.pagesRead(arr(res.urls).length), arr(res.urls).slice(0, 5).map((u) => link(u, u))));
  } else if (n === "web_research") {
    out.push(webTarget(c, c.w.research, arr(res.sources).map((s) => link(s.title, s.url, s.domain))));
  } else if (n.startsWith("ycity__")) {
    const cart = n !== "ycity__search_products" && n !== "ycity__list_addresses";
    out.push({
      key: "ycity",
      kind: "plugin",
      name: STORES.city.name,
      domain: STORES.city.domain,
      logo: STORES.city.logo,
      url: cart ? "https://yerevan-city.am/shop/basket" : "https://yerevan-city.am",
      what: n === "ycity__search_products" ? c.w.productSearch : n === "ycity__list_addresses" ? c.w.addresses : c.w.yourCart,
    });
  } else if (n.startsWith("aqi__")) {
    out.push({ key: "air", kind: "plugin", name: c.names.air, domain: "yerevan.am", url: "https://gis.yerevan.am", what: c.w.airReadings });
  }
  return out.filter((x): x is Target => x != null);
}

function fallbackTarget(r: ToolRun, c: SourcesCopy, label: string): Target {
  const n = r.name;
  if (n === "compare_basket" || n === "find_product" || n === "browse_category" || n === "product_details" || n === "nearest_stores") return { key: "catalogue", kind: "store", name: c.names.catalogue };
  if (n === "best_exchange_rate") return { key: "rates", kind: "rates", name: "rate.am", domain: "rate.am", url: "https://www.rate.am" };
  if (n === "company_lookup") return { key: "register", kind: "register", name: c.names.register, domain: "e-register.moj.am", url: "https://e-register.moj.am" };
  if (n === "taxi_price") return { key: "yandex", kind: "taxi", name: c.names.yandex, domain: "taxi.yandex.com" };
  if (n === "food_facts") return { key: "off", kind: "food", name: c.names.off, domain: "openfoodfacts.org" };
  if (n.startsWith("web_") || n === "brand_reputation") return { key: "web", kind: "web", name: c.names.web };
  if (n.startsWith("ycity__")) return { key: "ycity", kind: "plugin", name: STORES.city.name, domain: STORES.city.domain, logo: STORES.city.logo };
  if (n.startsWith("aqi__")) return { key: "air", kind: "plugin", name: c.names.air, domain: "yerevan.am" };
  return { key: `tool:${n}`, kind: "other", name: label };
}

function buildTurn(id: string, question: string, runs: ToolRun[], t: T, c: SourcesCopy): Turn {
  const map = new Map<string, SourceEntry>();
  let calls = 0;
  let ms = 0;
  let failed = 0;
  for (const r of runs) {
    if (r.state !== "done" || HIDDEN.has(r.name)) continue;
    const res: any = r.result ?? {};
    const bad = failedOf(res);
    const label = t.steps[r.name] ?? r.name;
    const call: SourceCall = { id: r.id, tool: r.name, label, detail: detailOf(r, res), ms: r.ms, ok: !bad, error: bad ? text(res.error ?? "", 200) || undefined : undefined, args: r.args };
    calls += 1;
    ms += r.ms ?? 0;
    if (bad) failed += 1;
    const targets = bad ? [fallbackTarget(r, c, label)] : targetsOf(r, res, c);
    for (const tg of targets.length ? targets : [fallbackTarget(r, c, label)]) {
      let e = map.get(tg.key);
      if (!e) {
        e = { key: tg.key, kind: tg.kind, name: tg.name, domain: tg.domain, logo: tg.logo, url: tg.url, what: [], asOf: null, links: [], calls: [], failed: 0 };
        map.set(tg.key, e);
      }
      if (tg.what && !e.what.includes(tg.what)) e.what.push(tg.what);
      if (tg.asOf != null && (e.asOf == null || tg.asOf < e.asOf)) e.asOf = tg.asOf;
      if (tg.url && !e.url) e.url = tg.url;
      for (const l of tg.links ?? []) if (l && !e.links.some((x) => x.url === l.url)) e.links.push(l);
      e.calls.push(call);
      if (bad) e.failed += 1;
    }
  }
  for (const e of map.values()) {
    if (e.kind === "web" && e.links.length) e.what = [`${c.pagesN(e.links.length)} · ${c.sitesN(new Set(e.links.map((l) => l.domain)).size)}`];
  }
  return { id, question, entries: [...map.values()], calls, ms, failed };
}

export function buildSources(messages: ChatMessage[], t: T, lang: Lang): Turn[] {
  const c = copyFor(lang);
  const turns: Turn[] = [];
  let question = "";
  for (const m of messages) {
    if (m.role === "user") {
      question = text(m.content, 140);
      continue;
    }
    const turn = buildTurn(m.id, question || c.noQuestion, m.tools ?? [], t, c);
    if (turn.calls > 0) turns.push(turn);
  }
  return turns;
}

export function countSources(turns: Turn[]): number {
  return new Set(turns.flatMap((x) => x.entries.map((e) => e.key))).size;
}

export function isStale(e: SourceEntry, now = Date.now()): boolean {
  const limit = STALE_HOURS[e.kind];
  return limit != null && e.asOf != null && now - e.asOf > limit * 3600_000;
}
