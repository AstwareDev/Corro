"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { Wind } from "lucide-react";
import type { ReactNode } from "react";
import { num } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { AQ, type AqCopy } from "@/lib/pluginWidgets";
import { Card } from "../cards/ui";

const BANDS = [
  { max: 50, color: "#2f9e63" },
  { max: 100, color: "#d9a800" },
  { max: 150, color: "#ef8a1f" },
  { max: 200, color: "#d6453b" },
  { max: 300, color: "#8a4a9f" },
  { max: Infinity, color: "#7b1f36" },
];
const band = (aqi: number) => BANDS.findIndex((b) => aqi <= b.max);
const SCALE = [50, 50, 50, 50, 100, 40];

function Ring({ aqi, size = 76 }: { aqi: number; size?: number }) {
  const c = BANDS[band(aqi)].color;
  return (
    <span className="num flex shrink-0 items-center justify-center rounded-full font-semibold text-white" style={{ width: size, height: size, background: c, fontSize: size * 0.38 }}>
      {Math.round(aqi)}
    </span>
  );
}

function Scale({ aqi, label }: { aqi: number; label: string }) {
  const pos = Math.min(Math.max(aqi, 0), 340) / 340 * 100;
  return (
    <div className="mt-3" aria-label={label}>
      <div className="relative">
        <div className="flex h-1.5 overflow-hidden rounded-full">
          {SCALE.map((w, i) => <span key={i} style={{ width: `${(w / 340) * 100}%`, background: BANDS[i].color }} />)}
        </div>
        <span className="absolute top-1/2 size-3 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-ink shadow" style={{ left: `${pos}%` }} />
      </div>
    </div>
  );
}

function Metric({ label, value, unit }: { label: string; value: string; unit?: string }) {
  return (
    <div className="rounded-[10px] bg-soft px-3 py-2">
      <div className="text-[11px] text-muted">{label}</div>
      <div className="num text-[15px] font-medium text-ink">{value}{unit ? <span className="ml-0.5 text-[11px] font-normal text-muted">{unit}</span> : null}</div>
    </div>
  );
}

function Reading({ d, c }: { d: any; c: AqCopy }) {
  const aqi = Number(d.aqi);
  const b = band(aqi);
  const w = d.wind?.speed;
  return (
    <>
      <div className="flex items-center gap-4">
        <Ring aqi={aqi} />
        <div className="min-w-0">
          <div className="text-body font-semibold text-ink" style={{ color: BANDS[b].color }}>{c.bands[b]}</div>
          <p className="mt-0.5 text-[13px] leading-snug text-muted">{c.advice[b]}</p>
        </div>
      </div>
      <Scale aqi={aqi} label={c.scale} />
      <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-3">
        {d.pm25 != null ? <Metric label={c.pm25} value={num(d.pm25)} unit="µg/m³" /> : null}
        {d.pm10 != null ? <Metric label={c.pm10} value={num(d.pm10)} unit="µg/m³" /> : null}
        {d.no2 != null ? <Metric label="NO₂" value={num(d.no2)} /> : null}
        {d.o3 != null ? <Metric label="O₃" value={num(d.o3)} /> : null}
        {d.temperature != null ? <Metric label={c.temp} value={num(d.temperature)} unit="°C" /> : null}
        {d.humidity != null ? <Metric label={c.humidity} value={num(d.humidity, 0)} unit="%" /> : null}
        {w != null ? <Metric label={c.wind} value={num(w)} unit="m/s" /> : null}
      </div>
    </>
  );
}

function CityAverage({ d, c }: { d: any; c: AqCopy }) {
  const aqi = Number(d.aqi?.avg);
  const b = band(aqi);
  const span = d.days ? `${d.days} ${c.days}` : d.hours ? `${d.hours} ${c.hours}` : "";
  return (
    <>
      <div className="flex items-center gap-4">
        <Ring aqi={aqi} />
        <div className="min-w-0">
          <div className="text-body font-semibold" style={{ color: BANDS[b].color }}>{c.bands[b]}</div>
          <p className="mt-0.5 text-[13px] leading-snug text-muted">{c.avgCity} · {c.last} {span} · {c.max} AQI {Math.round(d.aqi?.max)}</p>
        </div>
      </div>
      <Scale aqi={aqi} label={c.scale} />
      <div className="mt-3 grid grid-cols-2 gap-2">
        {d.pm25 ? <Metric label={`${c.pm25} ${c.avg}`} value={num(d.pm25.avg)} unit="µg/m³" /> : null}
        {d.pm25 ? <Metric label={`${c.pm25} ${c.max}`} value={num(d.pm25.max)} unit="µg/m³" /> : null}
        {d.pm10 ? <Metric label={`${c.pm10} ${c.avg}`} value={num(d.pm10.avg)} unit="µg/m³" /> : null}
        {d.pm10 ? <Metric label={`${c.pm10} ${c.max}`} value={num(d.pm10.max)} unit="µg/m³" /> : null}
      </div>
    </>
  );
}

function Ranked({ rows, c, head }: { rows: { code: string; aqi: number; sub?: string }[]; c: AqCopy; head?: string }) {
  const top = Math.max(1, ...rows.map((x) => x.aqi));
  return (
    <>
      {head ? <p className="mb-2 text-[13px] text-muted">{head}</p> : null}
      <ul className="space-y-2">
        {rows.map((x) => (
          <li key={x.code} className="flex items-center gap-3">
            <Ring aqi={x.aqi} size={34} />
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline justify-between gap-2">
                <span className="truncate font-mono text-[12.5px] text-ink">{x.code}</span>
                <span className="shrink-0 text-[12px]" style={{ color: BANDS[band(x.aqi)].color }}>{c.bands[band(x.aqi)]}</span>
              </div>
              <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-soft">
                <div className="h-full rounded-full" style={{ width: `${Math.max(6, (x.aqi / top) * 100)}%`, background: BANDS[band(x.aqi)].color }} />
              </div>
              {x.sub ? <div className="mt-0.5 text-[11.5px] text-muted">{x.sub}</div> : null}
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}

function History({ d, c }: { d: any; c: AqCopy }) {
  const pts: number[] = [...(d.records ?? [])].reverse().map((x: any) => Number(x.aqi)).filter((n) => Number.isFinite(n));
  if (pts.length < 2) return <p className="text-[13px] text-muted">{c.noData}</p>;
  const lo = Math.min(...pts), hi = Math.max(...pts), W = 300, H = 56;
  const y = (v: number) => (hi === lo ? H / 2 : H - 4 - ((v - lo) / (hi - lo)) * (H - 8));
  const line = pts.map((v, i) => `${(i / (pts.length - 1)) * W},${y(v)}`).join(" ");
  const s = d.summary?.aqi;
  const last = pts[pts.length - 1];
  return (
    <>
      <div className="flex items-center gap-4">
        <Ring aqi={last} size={56} />
        <div className="min-w-0 text-[13px] text-muted">
          <span className="font-mono text-ink">{d.deviceCode}</span> · {c.last} {d.days} {c.days}
          {s ? <div className="num mt-0.5">{c.min} {Math.round(s.min)} · {c.avg} {Math.round(s.avg)} · {c.max} {Math.round(s.max)}</div> : null}
        </div>
      </div>
      <p className="mt-3 text-[11px] text-muted">{c.history}</p>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="mt-1 h-14 w-full overflow-visible" role="img" aria-label={c.history}>
        <polyline points={line} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" className="text-ink" />
      </svg>
    </>
  );
}

export function AirQualityWidget({ r, lang }: { r: any; t: T; lang: Lang }) {
  const c = AQ[lang];
  const d = r?.data;
  if (!d || typeof d !== "object") return null;
  const tool: string = r.tool ?? "";
  let meta: string | undefined;
  let body: ReactNode = null;

  if (tool === "get_nearest_sensor" || tool === "get_device_current") {
    if (d.aqi == null) return null;
    meta = `${c.sensor} ${d.code}${d.distanceKm != null ? ` · ${num(d.distanceKm * 1000, 0)} m ${c.away}` : ""}`;
    body = <Reading d={d} c={c} />;
  } else if (tool === "get_city_average") {
    if (d.aqi?.avg == null) return null;
    body = <CityAverage d={d} c={c} />;
  } else if (tool === "get_worst_locations") {
    const rows = (d.locations ?? []).map((x: any) => ({ code: x.deviceCode, aqi: Number(x.avgAqi), sub: `${c.max} AQI ${Math.round(x.maxAqi)} · ${c.pm25} ${num(x.avgPm25)}` }));
    if (!rows.length) return null;
    meta = `${c.last} ${d.hours} ${c.hours}`;
    body = <Ranked rows={rows} c={c} head={c.worst} />;
  } else if (tool === "get_all_devices" || tool === "get_devices_by_aqi") {
    const rows = [...(d.devices ?? [])].filter((x: any) => x.aqi != null).sort((a: any, b: any) => b.aqi - a.aqi).slice(0, 8).map((x: any) => ({ code: x.code, aqi: Number(x.aqi) }));
    if (!rows.length) return null;
    meta = d.deviceCount != null ? `${d.deviceCount} ${c.sensors}` : d.count != null ? `${d.count} ${c.sensors}` : undefined;
    body = <Ranked rows={rows} c={c} head={d.cityAverageAqi != null ? `${c.avgCity}: AQI ${Math.round(d.cityAverageAqi)}` : undefined} />;
  } else if (tool === "get_device_history") {
    body = <History d={d} c={c} />;
  } else {
    return null;
  }

  return (
    <Card title={c.title} icon={<Wind size={16} className="text-muted" />} meta={meta}>
      {body}
      <p className="mt-3 text-[11.5px] leading-relaxed text-faint">{c.source}</p>
    </Card>
  );
}
