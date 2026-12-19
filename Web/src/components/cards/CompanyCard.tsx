"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { Check, CircleAlert, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { dateShort } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { Footnote, Group, Line, Row, Widget } from "./kit";
import { Logo } from "./Logo";

const sentence = (s?: string) => (s ? s.toLocaleLowerCase("hy").replace(/(^|[\s,.(-])(\p{L})/gu, (_, p, ch) => p + ch.toLocaleUpperCase("hy")).replace(/\bRa\b/g, "RA") : s);

function ageYears(iso?: string): number | null {
  if (!iso) return null;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return null;
  return Math.max(0, Math.floor((Date.now() - d.getTime()) / (365.25 * 86_400_000)));
}

function Company({ x, t, lang }: { x: any; t: T; lang: Lang }) {
  const c = t.card;
  const [open, setOpen] = useState(false);
  const age = ageYears(x.registrationDate);
  const notes: any[] = (x.signals ?? []).filter((s: any) => s.level !== "ok");
  const active = x.statusKind === "active";
  const unknown = x.statusKind === "unknown";
  const strip = active ? "bg-[#eaf8ee] text-[#12652a]" : unknown ? "bg-[#f0f1f4] text-[#4a4f5a]" : "bg-[#fdecea] text-[#b3261e]";
  return (
    <div>
      <h4 className="text-[19px] leading-6 font-semibold tracking-[-0.015em] text-ink [overflow-wrap:anywhere]">{x.name}</h4>
      <div className={`mt-3 flex items-start gap-2.5 rounded-xl px-3 py-2.5 text-[14px] leading-5 ${strip}`}>
        {active ? <Check size={17} strokeWidth={2.4} className="mt-px shrink-0" aria-hidden /> : <CircleAlert size={17} strokeWidth={2.2} className="mt-px shrink-0" aria-hidden />}
        <span className="min-w-0 [overflow-wrap:anywhere]">
          {active ? c.regActive : unknown ? c.statusOther : c.statusInactive}
          {!active && x.statusText ? <span className="mt-0.5 block text-[13px] opacity-80">{x.statusText}</span> : null}
        </span>
      </div>
      <div className="mt-2">
        <Line label={c.registered}>{dateShort(x.registrationDate, lang)}{age != null ? ` · ${age} ${c.yearsShort}` : ""}</Line>
        <Line label={c.taxId}>{x.taxId ?? "–"}</Line>
        {x.address ? <Line label={c.address}>{sentence(x.address)}</Line> : null}
      </div>
      {notes.length ? (
        <div className="mt-1">
          <button type="button" onClick={() => setOpen((o) => !o)} aria-expanded={open} className="flex min-h-11 w-full items-center gap-2 text-left text-[14px] font-semibold text-[#8f4f00]">
            <TriangleAlert size={16} strokeWidth={2.1} aria-hidden />
            {c.worthKnowing} ({notes.length})
            <span aria-hidden className={`ml-auto text-[#a1a1aa] transition-transform ${open ? "rotate-90" : ""}`}>›</span>
          </button>
          {open ? (
            <ul className="space-y-2 pb-1 text-[14px] leading-5 text-ink">
              {notes.map((s, i) => <li key={i} className="[overflow-wrap:anywhere]">{s.text}</li>)}
            </ul>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

export function CompanyCard({ r, t, lang }: { r: any; t: T; lang: Lang }) {
  const c = t.card;
  if (!r.found) {
    return (
      <Widget title={c.registerFacts} subtitle="e-register.moj.am">
        <p className="text-[14px] leading-5 text-muted">{r.note ?? r.error}</p>
      </Widget>
    );
  }
  const companies: any[] = r.companies ?? [];
  return (
    <Widget title={c.registerFacts} subtitle="e-register.moj.am" trailing={<Logo name="e-register" domain="e-register.moj.am" size={28} />}>
      <div className="space-y-6">
        {companies.map((x) => <Company key={x.id} x={x} t={t} lang={lang} />)}
        {r.other_matches?.length ? (
          <div>
            <p className="mb-1 text-[13px] font-semibold text-muted">{r.total_matches ?? r.other_matches.length} {c.matches}</p>
            <Group flat>{r.other_matches.map((n: string, i: number) => <Row key={i} title={n} wrap />)}</Group>
            {!companies.length ? <p className="mt-2 text-[13px] leading-[18px] text-muted">{c.sendTaxId}</p> : null}
          </div>
        ) : null}
      </div>
      <Footnote>{c.disclaimer}</Footnote>
    </Widget>
  );
}
