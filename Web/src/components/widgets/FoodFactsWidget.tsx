"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { useState } from "react";
import type { T } from "@/lib/i18n";
import { Disclosure, Footnote, Widget } from "../cards/kit";

const NUTRI = { A: "#038141", B: "#85bb2f", C: "#fecb02", D: "#ee8100", E: "#e63e11" } as const;
const NOVA = { 1: "#00aa00", 2: "#e6b800", 3: "#ff6600", 4: "#e60000" } as const;
const LEVEL = { low: "#1a7f37", moderate: "#8f4f00", high: "#b3261e" } as const;
const DOT = { low: "#34c759", moderate: "#ff9500", high: "#ff3b30" } as const;

const cap = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1) : s);
const num = (n: unknown) => (typeof n === "number" ? (Math.round(n * 10) / 10).toLocaleString("en-US") : null);

function NutriScale({ grade, t }: { grade: string | null; t: T }) {
  const f = t.food;
  return (
    <div role="img" aria-label={grade ? `${f.nutriscore} ${grade}` : f.noScore}>
      <p className="text-[13px] leading-[18px] text-muted">{f.nutriscore}</p>
      <div className="mt-1.5 flex items-end gap-[3px]">
        {(Object.keys(NUTRI) as (keyof typeof NUTRI)[]).map((g) => {
          const on = g === grade;
          return (
            <span
              key={g}
              style={{ background: NUTRI[g], color: g === "C" ? "#3a2f00" : "#fff", opacity: grade && !on ? 0.28 : grade ? 1 : 0.22 }}
              className={`flex items-center justify-center font-bold transition-all ${on ? "h-11 w-10 rounded-[10px] text-[22px] shadow-[0_2px_6px_rgba(0,0,0,.18)]" : "h-8 w-7 rounded-[7px] text-[13px]"}`}
            >
              {g}
            </span>
          );
        })}
      </div>
      {!grade ? <p className="mt-1 text-[12px] text-muted">{f.noScore}</p> : null}
    </div>
  );
}

function NovaScale({ group, t }: { group: number | null; t: T }) {
  const f = t.food;
  if (!group) return null;
  return (
    <div role="img" aria-label={`NOVA ${group}: ${f.nova[group - 1]}`}>
      <p className="text-[13px] leading-[18px] text-muted">NOVA</p>
      <div className="mt-1.5 flex items-center gap-2">
        <span style={{ background: NOVA[group as 1 | 2 | 3 | 4] }} className="flex h-11 w-9 items-center justify-center rounded-[10px] text-[20px] font-bold text-white shadow-[0_2px_6px_rgba(0,0,0,.18)]">
          {group}
        </span>
        <span className="max-w-[9rem] text-[13px] leading-[17px] font-medium text-ink">{f.nova[group - 1]}</span>
      </div>
    </div>
  );
}

function Photo({ src, alt }: { src: string | null; alt: string }) {
  const [bad, setBad] = useState(false);
  if (!src || bad) return null;
  return (
    <span className="flex size-[92px] shrink-0 items-center justify-center overflow-hidden rounded-[18px] bg-white shadow-[inset_0_0_0_1px_rgba(0,0,0,0.08)]">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={src} alt={alt} loading="lazy" referrerPolicy="no-referrer" onError={() => setBad(true)} className="size-[86%] object-contain" />
    </span>
  );
}

export function FoodFactsWidget({ r, t }: { r: any; t: T }) {
  const f = t.food;
  const per = r.per_100g ?? {};
  const levels = r.levels ?? {};
  const rows: [string, string, unknown][] = [
    ["fat", f.fat, per.fat_g],
    ["saturated_fat", f.saturatedFat, per.saturated_fat_g],
    ["sugars", f.sugars, per.sugars_g],
    ["salt", f.salt, per.salt_g],
  ];
  const facts: [string, string | null][] = [
    [f.energy, num(per.kcal) ? `${num(per.kcal)} kcal` : null],
    [f.protein, num(per.protein_g) ? `${num(per.protein_g)} g` : null],
    [f.carbs, num(per.carbs_g) ? `${num(per.carbs_g)} g` : null],
    [f.fiber, num(per.fiber_g) != null ? `${num(per.fiber_g)} g` : null],
  ];
  const sub = [r.brands, r.quantity].filter(Boolean).join(" · ");

  return (
    <Widget title={r.name ?? r.query} subtitle={sub || undefined}>
      <div className="flex flex-wrap items-center gap-x-6 gap-y-4">
        <Photo src={r.image ?? null} alt={r.name ?? ""} />
        <NutriScale grade={r.nutriscore ?? null} t={t} />
        <NovaScale group={r.nova ?? null} t={t} />
      </div>

      {rows.some(([k, , v]) => levels[k] || num(v)) ? (
        <div className="mt-5">
          <p className="mb-0.5 text-[13px] font-semibold text-muted">{f.per100}</p>
          {rows.map(([k, label, v]) => {
            const lv = levels[k] as keyof typeof LEVEL | undefined;
            if (!lv && !num(v)) return null;
            return (
              <div key={k} className="flex items-center gap-3 border-b border-black/[0.08] py-2.5 text-[15px] leading-5 last:border-0">
                <span aria-hidden className="size-2.5 shrink-0 rounded-full" style={{ background: lv ? DOT[lv] : "#c5c8d0" }} />
                <span className="min-w-0 flex-1 text-ink">{label}</span>
                {lv ? <span className="text-[14px] font-semibold" style={{ color: LEVEL[lv] }}>{f.level[lv]}</span> : null}
                <span className="num w-16 shrink-0 text-right text-muted">{num(v) != null ? `${num(v)} g` : "–"}</span>
              </div>
            );
          })}
        </div>
      ) : null}

      {facts.some(([, v]) => v) ? (
        <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">
          {facts.filter(([, v]) => v).map(([label, v]) => (
            <div key={label} className="rounded-[14px] bg-[#f5f6f8] px-3 py-2.5">
              <p className="text-[12px] leading-4 text-muted">{label}</p>
              <p className="num mt-0.5 text-[17px] leading-6 font-semibold text-ink">{v}</p>
            </div>
          ))}
        </div>
      ) : null}

      {r.allergens?.length || r.additives?.length || r.labels?.length ? (
        <div className="mt-4 space-y-1.5 text-[14px] leading-5">
          {r.allergens?.length ? <p><span className="font-semibold text-[#b3261e]">{f.contains}:</span> <span className="text-ink">{r.allergens.join(", ")}</span></p> : null}
          {r.additives?.length ? <p><span className="font-semibold text-ink">{f.additives}:</span> <span className="text-muted">{r.additives.join(", ")}</span></p> : null}
          {r.labels?.length ? <p><span className="font-semibold text-ink">{f.labels}:</span> <span className="text-muted">{r.labels.slice(0, 5).map(cap).join(" · ")}</span></p> : null}
        </div>
      ) : null}

      {r.ingredients ? (
        <Disclosure label={f.ingredients}>
          <p className="text-[14px] leading-[21px] text-ink">{r.ingredients}</p>
        </Disclosure>
      ) : null}

      <Footnote>
        {f.source}{" "}
        {r.url ? (
          <a href={r.url} target="_blank" rel="noopener noreferrer" className="font-medium text-ink underline decoration-black/20 underline-offset-2 hover:decoration-black/60">
            {f.view}
          </a>
        ) : null}
      </Footnote>
    </Widget>
  );
}
