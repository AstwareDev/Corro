"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { Markdown } from "../Markdown";
import type { T } from "@/lib/i18n";
import { Footnote, Group, Row, Widget } from "./kit";
import { Logo } from "./Logo";

const host = (u: string) => { try { return new URL(u).hostname.replace(/^www\./, ""); } catch { return u; } };
const short = (s: string, n: number) => (s.length > n ? `${s.slice(0, n).trimEnd()}…` : s);
const flat = (s: string) => s.replace(/[#*_`>|\[\]]/g, "").replace(/\s+/g, " ").trim();
const clean = (u: string) => u.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "");

function Source({ url, domain, title, text }: { url: string; domain?: string; title?: string; text?: string }) {
  const d = domain ?? host(url);
  return (
    <Row
      href={url}
      wrap
      leadWidth={32}
      lead={<Logo name={d} domain={d} size={32} />}
      title={<span className="line-clamp-2">{title || d}</span>}
      sub={
        <span className="block">
          <span className="block truncate text-[12px] leading-4">{clean(url)}</span>
          {text ? <span className="mt-1 line-clamp-2 block">{text}</span> : null}
        </span>
      }
    />
  );
}

function SourceChips({ items }: { items: { domain?: string; url: string; title?: string }[] }) {
  const seen = new Set<string>();
  const sites = items.map((i) => ({ ...i, domain: i.domain ?? host(i.url) })).filter((i) => !seen.has(i.domain) && seen.add(i.domain));
  return (
    <div className="mt-3 flex flex-wrap gap-1.5">
      {sites.map((s) => (
        <a key={s.domain} href={s.url} target="_blank" rel="noopener noreferrer" title={s.title} className="inline-flex h-8 items-center gap-1.5 rounded-full bg-white pr-3 pl-1.5 text-[13px] text-ink shadow-[inset_0_0_0_0.5px_rgba(0,0,0,0.18)] transition-colors hover:bg-black/[0.04] active:scale-[0.97]">
          <Logo name={s.domain} domain={s.domain} size={20} className="!rounded-full" />
          {s.domain}
        </a>
      ))}
    </div>
  );
}

export function WebCard({ name, r, t }: { name: string; r: any; t: T }) {
  const c = t.card;
  const [more, setMore] = useState(false);
  const title = `${t.steps[name] ?? name}`;
  if (r.ok === false) {
    return (
      <Widget title={title} subtitle={c.viaWeb} trailing={<span className="text-[13px] text-muted">{c.webUnavailable}</span>}>
        <p className="text-[14px] leading-5 text-muted">{r.reason}</p>
      </Widget>
    );
  }
  let body: React.ReactNode = null;
  if (name === "web_search") {
    const hits: any[] = r.hits ?? [];
    const list = (
      <Group flat>{hits.map((h, i) => <Source key={i} url={h.url} domain={h.domain} title={h.title} text={flat(h.snippet ?? "")} />)}</Group>
    );
    body = r.answer ? (
      <>
        <p className="text-[16.5px] leading-[1.55] text-ink [overflow-wrap:anywhere]">{r.answer}</p>
        {hits.length ? <SourceChips items={hits} /> : null}
        {hits.length ? (
          <>
            <button type="button" onClick={() => setMore((m) => !m)} aria-expanded={more} className="mt-2 flex min-h-11 items-center gap-1 text-[14px] font-semibold text-ink">
              {more ? c.showLess : `${c.showResults} (${hits.length})`}
              <ChevronRight size={15} strokeWidth={2.2} className={`text-[#a1a1aa] transition-transform ${more ? "-rotate-90" : "rotate-90"}`} aria-hidden />
            </button>
            {more ? list : null}
          </>
        ) : null}
      </>
    ) : hits.length ? (
      list
    ) : (
      <p className="text-[14px] text-muted">{c.webNone}</p>
    );
  } else if (name === "web_extract" || name === "web_crawl") {
    const pages: any[] = r.pages ?? [];
    body = (
      <>
        {pages.length ? <Group flat>{pages.map((p, i) => <Source key={i} url={p.url} domain={p.domain} text={short(flat(p.text), 260)} />)}</Group> : <p className="text-[14px] text-muted">{c.webNone}</p>}
        {(r.failed ?? []).map((f: any, i: number) => <p key={i} className="mt-1.5 truncate text-[12px] text-muted">{f.url}: {f.error}</p>)}
      </>
    );
  } else if (name === "web_map") {
    const urls: string[] = r.urls ?? [];
    body = (
      <>
        <p className="mb-1 text-[13px] text-muted">{r.total ?? urls.length} {c.webPages} · {host(r.base_url ?? r.url ?? "")}</p>
        <Group flat>{urls.slice(0, 10).map((u, i) => <Row key={i} href={u} title={clean(u)} />)}</Group>
      </>
    );
  } else {
    body = (
      <>
        <div className="corro-selectable prose-corro text-[15px]"><Markdown text={r.report ?? ""} /></div>
        {(r.sources ?? []).length ? <SourceChips items={r.sources} /> : null}
      </>
    );
  }
  return (
    <Widget title={title} subtitle={r.cached ? `${c.viaWeb} · ${c.cached}` : c.viaWeb}>
      {body}
      <Footnote>{c.webCaveat}</Footnote>
    </Widget>
  );
}
