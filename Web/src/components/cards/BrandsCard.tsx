"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { ShieldCheck } from "lucide-react";
import { useState } from "react";
import { amd, dateShort } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { Footnote, Widget } from "./kit";
import { Logo } from "./Logo";

function Brand({ b, x, t }: { b: any; x?: any; t: T }) {
  const c = t.card;
  const [open, setOpen] = useState(false);
  const domains: any[] = [];
  for (const s of x?.sources ?? []) if (!domains.some((d) => d.domain === s.domain)) domains.push(s);
  const hasWeb = !!x?.web_ok && !!(x.summary || domains.length);
  const head = (
    <>
      <Logo name={b.brand} size={40} />
      <span className="min-w-0 flex-1 text-left">
        <span className="block truncate text-[15px] leading-5 font-semibold text-ink">{b.brand}</span>
        <span className="block text-[13px] leading-[18px] text-muted">{b.products} {c.products} · {b.stores.join(", ")}</span>
      </span>
      {hasWeb ? <ShieldCheck size={17} strokeWidth={2} className="shrink-0 text-[#22b04a]" aria-label={c.reputation} /> : null}
      <span className="shrink-0 text-right">
        <span className="num block text-[15px] leading-5 font-semibold text-ink">{amd(b.cheapest.price_amd)}</span>
        {b.cheapest.unit_price_amd ? <span className="num block text-[13px] leading-[18px] text-muted">{amd(b.cheapest.unit_price_amd)}/{b.cheapest.per}</span> : null}
      </span>
    </>
  );
  return (
    <li className="row-sep row-sep-inset relative py-2.5" style={{ ["--sep" as string]: "64px" }}>
      {hasWeb ? (
        <button type="button" onClick={() => setOpen((o) => !o)} aria-expanded={open} className="flex min-h-11 w-full items-center gap-3 text-left">{head}</button>
      ) : (
        <div className="flex min-h-11 w-full items-center gap-3">{head}</div>
      )}
      {open && hasWeb ? (
        <div className="mt-2 pl-[52px]">
          {x.summary ? <p className="text-[14px] leading-5 text-ink">{x.summary}</p> : null}
          {domains.length ? (
            <p className="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-[13px]">
              {domains.slice(0, 4).map((s: any) => (
                <a key={s.domain} href={s.url} target="_blank" rel="noopener noreferrer" className="text-muted underline decoration-black/20 underline-offset-2 transition-colors hover:text-ink">{s.domain}</a>
              ))}
            </p>
          ) : null}
        </div>
      ) : null}
    </li>
  );
}

export function BrandsCard({ r, t, lang }: { r: any; t: T; lang: Lang }) {
  const c = t.card;
  const [all, setAll] = useState(false);
  const rep = new Map<string, any>((r.reputation ?? []).map((x: any) => [x.brand, x]));
  const brands: any[] = r.brands ?? [];
  const ordered = [...brands.filter((b) => rep.has(b.brand)), ...brands.filter((b) => !rep.has(b.brand))].slice(0, 12);
  const shown = all ? ordered : ordered.slice(0, 5);
  return (
    <Widget title={`${c.brands}: ${r.query}`} subtitle={r.prices_as_of ? `${t.asOf} ${dateShort(r.prices_as_of, lang)}` : undefined}>
      <ul className="flat">
        {shown.map((b) => <Brand key={b.brand} b={b} x={rep.get(b.brand)} t={t} />)}
      </ul>
      {ordered.length > 5 ? (
        <button type="button" onClick={() => setAll((a) => !a)} aria-expanded={all} className="mt-1 flex min-h-11 w-full items-center justify-center rounded-xl text-[14px] font-medium text-ink transition-colors hover:bg-black/[0.04]">
          {all ? c.showLess : `${c.showAll} (${ordered.length})`}
        </button>
      ) : null}
      {r.reputation_note ? <Footnote>{c.webNote}</Footnote> : null}
    </Widget>
  );
}
