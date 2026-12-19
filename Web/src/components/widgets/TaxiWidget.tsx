"use client";
/* eslint-disable @typescript-eslint/no-explicit-any, @next/next/no-img-element */
import "leaflet/dist/leaflet.css";
import { Check, ChevronLeft, ChevronRight, Info, Zap } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { reportTaxiPrice } from "@/lib/api";
import { amd } from "@/lib/format";
import type { T } from "@/lib/i18n";

const INK = "#0d0d0d";
const ORANGE = "#FF5B2E";

const IMG: Record<string, string> = { start: "start", business: "business", comfortplus: "comfortplus", standart: "comfortplus", vip: "vip", ultimate: "ultimate", minivan: "minivan" };

function RouteMap({ r, label }: { r: any; label: string }) {
  const el = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let map: import("leaflet").Map | null = null;
    let dead = false;
    void import("leaflet").then((mod) => {
      const L: typeof import("leaflet") = (mod as any).default ?? mod;
      if (dead || !el.current) return;
      const line: [number, number][] = r.route?.length > 1 ? r.route : [[r.from.lat, r.from.lon], [r.to.lat, r.to.lon]];
      map = L.map(el.current, { zoomControl: false, scrollWheelZoom: false, attributionControl: true, zoomSnap: 0.25 });
      L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", { maxZoom: 19, attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>' }).addTo(map);
      L.polyline(line, { color: "#ffffff", weight: 9, opacity: 1, lineCap: "round", lineJoin: "round" }).addTo(map);
      L.polyline(line, { color: INK, weight: 5, opacity: 1, lineCap: "round", lineJoin: "round" }).addTo(map);
      const dot = (html: string, size: number) => L.divIcon({ className: "", iconSize: [size, size], iconAnchor: [size / 2, size / 2], html });
      L.marker([r.from.lat, r.from.lon], { icon: dot(`<div style="width:18px;height:18px;border-radius:50%;background:#fff;border:5px solid ${ORANGE};box-shadow:0 1px 5px rgba(0,0,0,.35)"></div>`, 18), interactive: false, keyboard: false }).addTo(map);
      L.marker([r.to.lat, r.to.lon], { icon: dot(`<div style="width:18px;height:18px;border-radius:50%;background:#fff;border:5px solid ${INK};box-shadow:0 1px 5px rgba(0,0,0,.4)"></div>`, 18), interactive: false, keyboard: false }).addTo(map);
      const mid = line[Math.floor(line.length / 2)];
      L.marker(mid, {
        icon: L.divIcon({ className: "", iconSize: [110, 28], iconAnchor: [55, 14], html: `<div style="display:flex;height:28px;align-items:center;justify-content:center;white-space:nowrap;background:${INK};color:#fff;font:600 12.5px/1 system-ui,sans-serif;border-radius:999px;border:2px solid #fff;box-shadow:0 2px 8px rgba(0,0,0,.3)">${label}</div>` }),
        interactive: false, keyboard: false,
      }).addTo(map);
      map.fitBounds(L.latLngBounds(line), { padding: [34, 30], maxZoom: 16 });
    });
    return () => {
      dead = true;
      map?.remove();
    };
  }, [r, label]);
  return <div ref={el} className="corro-map isolate h-[168px] w-full bg-soft" role="img" aria-label={`${r.from.name} → ${r.to.name}`} />;
}

function Car({ id, className }: { id: string; className?: string }) {
  return (
    <span className={`relative inline-block ${className ?? ""}`}>
      <img src={`/taxi/${IMG[id] ?? "start"}.png`} alt="" draggable={false} className="h-full w-auto select-none" />
      {id === "standart" ? (
        <span className="absolute -top-0.5 -right-1 grid size-[15px] place-items-center rounded-full bg-[#22c55e] text-white ring-2 ring-surface"><Zap size={9} strokeWidth={3} fill="currentColor" /></span>
      ) : null}
    </span>
  );
}

const range = (c: any) => `${amd(c.typical_low_amd)} – ${amd(c.typical_high_amd)}`;

export function TaxiWidget({ r, t }: { r: any; t: T }) {
  const c = t.card;
  const classes: any[] = r.classes ?? [];
  const [sel, setSel] = useState(classes.find((x) => x.id === "start")?.id ?? classes[0]?.id);
  const [info, setInfo] = useState(false);
  const [reporting, setReporting] = useState(false);
  const [paid, setPaid] = useState("");
  const [sent, setSent] = useState<"idle" | "busy" | "ok" | "bad">("idle");
  const strip = useRef<HTMLUListElement>(null);
  const [edge, setEdge] = useState({ left: false, right: false });
  const cur = classes.find((x) => x.id === sel) ?? classes[0];

  const measure = useCallback(() => {
    const e = strip.current;
    if (e) setEdge({ left: e.scrollLeft > 4, right: e.scrollLeft + e.clientWidth < e.scrollWidth - 4 });
  }, []);
  useEffect(() => {
    const e = strip.current;
    if (!e) return;
    const ro = new ResizeObserver(measure);
    ro.observe(e);
    const id = requestAnimationFrame(measure);
    return () => {
      ro.disconnect();
      cancelAnimationFrame(id);
    };
  }, [measure]);

  if (!cur) return null;
  const live = cur.live_amd != null;
  const label = live ? amd(cur.live_amd) : `≈ ${amd(cur.typical_amd)}`;
  const name = (id: string, fallback: string) => c.taxiClass?.[id] ?? fallback;
  const scrollBy = (dir: number) => strip.current?.scrollBy({ left: dir * 240, behavior: "smooth" });
  const tr = r.traffic;
  const trLabel = tr ? { light: c.taxiLight, usual: c.taxiUsual, busy: c.taxiModerate, heavy: c.taxiHeavy }[tr.level as string] : null;

  const send = async () => {
    const price = Number(paid.replace(/[^\d]/g, ""));
    if (!price) return;
    setSent("busy");
    const ok = await reportTaxiPrice({ class: cur.id, km: r.km, km_out: r.km_outside_city ?? 0, minutes: r.minutes, base_amd: cur.base_amd, price_amd: price, traffic: r.traffic?.source ?? "none" });
    setSent(ok ? "ok" : "bad");
  };

  return (
    <section className="rise overflow-hidden rounded-2xl border border-border bg-surface">
      <RouteMap r={r} label={label} />
      <div className="space-y-2.5 p-3">
        <div className="flex items-start justify-between gap-3">
          <div className="relative min-w-0 flex-1 space-y-2 pl-5">
            <span className="absolute top-[7px] bottom-[7px] left-[5px] w-px bg-border-strong" />
            <div className="relative">
              <span className="absolute top-[3px] -left-5 size-[11px] rounded-full border-[3px] bg-surface" style={{ borderColor: ORANGE }} />
              <p className="truncate text-[14px] leading-tight text-ink">{r.from.name}</p>
            </div>
            <div className="relative">
              <span className="absolute top-[3px] -left-5 size-[11px] rounded-full border-[3px] bg-surface" style={{ borderColor: INK }} />
              <p className="truncate text-[14px] leading-tight text-ink">{r.to.name}</p>
            </div>
          </div>
          <div className="shrink-0 text-right text-[12px] leading-snug text-muted">
            <p className="num font-medium text-ink">{r.km} {c.km} · ~{r.minutes} {c.min}</p>
            {tr ? (
              <p className="flex items-center justify-end gap-1.5">
                <span className={`size-1.5 rounded-full ${tr.level === "heavy" ? "bg-bad" : tr.level === "busy" ? "bg-warn" : "bg-good"}`} />
                {trLabel}{Math.abs(tr.delay_min) >= 1 ? ` · ${tr.delay_min > 0 ? "+" : "−"}${Math.abs(tr.delay_min)} ${c.min}` : ""}
              </p>
            ) : (
              <p className="text-faint">{c.taxiNoTrafficShort}</p>
            )}
          </div>
        </div>

        <div className="relative -mx-3">
          <ul
            ref={strip} onScroll={measure} role="radiogroup" aria-label={c.taxiRide}
            className="flex snap-x snap-proximity scroll-px-3 gap-1.5 overflow-x-auto scroll-smooth px-3 py-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
          >
            {classes.map((k) => {
              const on = k.id === cur.id;
              return (
                <li key={k.id} className="shrink-0 snap-start">
                  <button
                    type="button" role="radio" aria-checked={on}
                    onClick={(e) => { setSel(k.id); setSent("idle"); e.currentTarget.scrollIntoView({ inline: "center", block: "nearest", behavior: "smooth" }); }}
                    className={`group flex w-[104px] flex-col items-start rounded-xl px-2.5 pt-2 pb-2 text-left transition-all duration-200 ${on ? "bg-soft ring-1 ring-ink" : "ring-1 ring-transparent hover:bg-soft/70"}`}
                  >
                    <Car id={k.id} className={`h-[31px] origin-bottom-left transition-transform duration-200 ${on ? "scale-110 drop-shadow-[0_3px_3px_rgba(0,0,0,0.18)]" : "opacity-90 group-hover:opacity-100"}`} />
                    <span className="mt-1.5 text-[12.5px] leading-tight text-ink">{name(k.id, k.name)}</span>
                    <span className="num mt-0.5 text-[12.5px] leading-tight font-semibold whitespace-nowrap text-ink">{c.taxiFrom} {amd(k.live_amd ?? k.from_amd)}</span>
                  </button>
                </li>
              );
            })}
          </ul>
          {edge.left ? <div className="pointer-events-none absolute inset-y-0 left-0 w-8 bg-gradient-to-r from-surface to-transparent" /> : null}
          {edge.right ? <div className="pointer-events-none absolute inset-y-0 right-0 w-10 bg-gradient-to-l from-surface to-transparent" /> : null}
          {edge.left ? (
            <button type="button" onClick={() => scrollBy(-1)} aria-label={c.taxiPrev} className="absolute top-1/2 left-1.5 grid size-7 -translate-y-1/2 place-items-center rounded-full border border-border bg-surface text-ink shadow-sm transition-transform hover:scale-105"><ChevronLeft size={15} /></button>
          ) : null}
          {edge.right ? (
            <button type="button" onClick={() => scrollBy(1)} aria-label={c.taxiNext} className="absolute top-1/2 right-1.5 grid size-7 -translate-y-1/2 place-items-center rounded-full border border-border bg-surface text-ink shadow-sm transition-transform hover:scale-105"><ChevronRight size={15} /></button>
          ) : null}
        </div>

        <div className="rounded-xl bg-soft/70 px-3.5 py-2.5">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0">
              <p className="text-[11.5px] text-faint">{live ? c.taxiLive : `${c.taxiEstimate} · ${name(cur.id, cur.name)}`}</p>
              <p className="num text-[20px] leading-tight font-semibold tracking-tight">
                {live ? amd(cur.live_amd) : range(cur)}
                {live && cur.eta_min ? <span className="ml-2 text-[12.5px] font-normal text-muted">{c.taxiCarIn} {cur.eta_min} {c.min}</span> : null}
              </p>
            </div>
            <button type="button" onClick={() => setInfo((v) => !v)} aria-expanded={info} aria-label={c.taxiHow} className="mt-0.5 shrink-0 text-faint transition-colors hover:text-ink"><Info size={16} /></button>
          </div>
          {!live ? <p className="mt-0.5 text-[11.5px] text-muted">{c.taxiLikely} ≈ {amd(cur.typical_amd)} · {cur.basis === "prior" ? c.taxiBasisPrior : `${c.taxiBasisN} ${cur.quotes_n} ${c.taxiRealPrices}`}</p> : null}
          {info ? (
            <div className="mt-2.5 space-y-1.5 border-t border-line pt-2.5 text-[12px] leading-relaxed text-muted">
              <p>{c.taxiInfoBase} <span className="num font-medium text-ink">{amd(cur.base_amd)}</span> ({c.taxiFrom} {amd(cur.from_amd)} {c.taxiInfoMin})</p>
              <p>{c.taxiInfoMultiplier}</p>
              {r.km < 3 ? <p>{c.taxiShortNote}</p> : null}
              {r.tariff_valid_until ? <p className="text-faint">{c.taxiTariffs} {r.tariff_valid_until}</p> : null}
            </div>
          ) : null}
        </div>

        <a href={r.deeplink} target="_blank" rel="noopener noreferrer" className="btn-shine flex h-11 w-full items-center justify-center rounded-xl bg-[#FFD60A] text-[14.5px] font-semibold text-black">
          {c.taxiOpen}
        </a>

        {!live ? (
          sent === "ok" ? (
            <p className="flex items-center gap-1.5 px-1 text-[12.5px] text-good"><Check size={14} />{c.taxiThanks}</p>
          ) : reporting ? (
            <div className="px-1">
              <form onSubmit={(e) => { e.preventDefault(); void send(); }} className="flex items-center gap-2">
                <input
                  autoFocus inputMode="numeric" value={paid} onChange={(e) => { setPaid(e.target.value); setSent("idle"); }} placeholder={`${name(cur.id, cur.name)}: ${c.taxiPricePh}`} aria-label={c.taxiReport}
                  className="h-9 min-w-0 flex-1 rounded-lg border border-border bg-surface px-3 text-[14px] outline-none focus:border-ink"
                />
                <button type="submit" disabled={!paid || sent === "busy"} className="h-9 rounded-lg bg-ink px-4 text-[13px] font-medium text-surface transition-opacity disabled:opacity-40">{c.taxiSend}</button>
              </form>
              {sent === "bad" ? <p className="mt-1.5 text-[12px] text-bad">{c.taxiReportFail}</p> : <p className="mt-1.5 text-[11.5px] text-faint">{c.taxiReportPrivacy}</p>}
            </div>
          ) : (
            <button type="button" onClick={() => setReporting(true)} className="px-1 text-[12.5px] text-muted underline-offset-2 transition-colors hover:text-ink hover:underline">{c.taxiReport}</button>
          )
        ) : (
          <p className="px-1 text-[11.5px] text-faint">{c.taxiLiveNote}</p>
        )}
      </div>
    </section>
  );
}
