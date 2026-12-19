"use client";
import { motion } from "framer-motion";
import { ChevronRight, ExternalLink, Globe, X } from "lucide-react";
import { useMemo } from "react";
import { cx } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { isStale, type SourceCall, type SourceEntry, type Turn } from "@/lib/sources";
import { copyFor, since, type SourcesCopy } from "@/lib/sourcesCopy";
import { Logo } from "./cards/Logo";

const dur = (ms?: number) => (ms == null ? "" : ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`);

function CallLine({ call, c }: { call: SourceCall; c: SourcesCopy }) {
  return (
    <li className="py-1.5">
      <div className="flex items-baseline gap-2">
        <span className={cx("min-w-0 flex-1 break-words text-footnote", call.ok ? "text-ink" : "text-contradicted")}>{call.detail || call.label}</span>
        <span className="shrink-0 text-caption tabular-nums text-ink-faint">{dur(call.ms)}</span>
      </div>
      <div className="text-caption text-ink-muted">
        {call.detail ? `${call.label}` : ""}
        {!call.ok ? <span className="text-contradicted">{call.detail ? " · " : ""}{c.failed}{call.error ? `: ${call.error}` : ""}</span> : null}
      </div>
    </li>
  );
}

function EntryRow({ e, lang, c }: { e: SourceEntry; lang: Lang; c: SourcesCopy }) {
  const stale = isStale(e);
  const fresh = since(e.asOf, lang);
  const allFailed = e.failed > 0 && e.failed === e.calls.length;
  const sub = e.what.slice(0, 2).join(" · ") || (allFailed ? c.failed : "");
  const glyph = e.kind === "web" ? Globe : undefined;
  return (
    <details className="group rounded-row">
      <summary className="flex cursor-pointer list-none items-center gap-2.5 rounded-row px-2 py-2 hover:bg-surface-raised [&::-webkit-details-marker]:hidden">
        <Logo name={e.name} src={e.logo} domain={e.logo ? undefined : e.domain} glyph={e.logo || e.domain ? undefined : glyph} size={30} />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-footnote font-medium text-ink">{e.name}</span>
          <span className="block truncate text-caption text-ink-muted">{sub}</span>
        </span>
        <span className="shrink-0 text-right text-caption leading-tight">
          {e.failed > 0 ? <span className="block font-medium text-contradicted">{allFailed ? c.failed : `${e.failed} ${c.failed.toLowerCase()}`}</span> : null}
          {fresh ? <span className={cx("block tabular-nums", stale ? "font-medium text-partial" : "text-ink-muted")}>{fresh}{stale ? ` · ${c.stale}` : ""}</span> : null}
        </span>
        <ChevronRight size={13} className="shrink-0 text-ink-faint transition-transform group-open:rotate-90" />
      </summary>

      <div className="mx-2 mb-2 rounded-row bg-surface-raised px-3 py-2">
        <div className="text-caption font-medium text-ink-muted">{c.lookups} · {e.calls.length}</div>
        <ul className="divide-y divide-border">{e.calls.map((call) => <CallLine key={call.id} call={call} c={c} />)}</ul>

        {e.links.length ? (
          <>
            <div className="mt-2 text-caption font-medium text-ink-muted">{c.links} · {e.links.length}</div>
            <ul className="mt-0.5">
              {e.links.slice(0, 8).map((l) => (
                <li key={l.url}>
                  <a href={l.url} target="_blank" rel="noopener noreferrer" className="flex items-baseline gap-1.5 py-1 text-footnote text-ink hover:underline">
                    <span className="min-w-0 flex-1 truncate">{l.title}</span>
                    <span className="shrink-0 text-caption text-ink-muted">{l.domain}</span>
                  </a>
                </li>
              ))}
            </ul>
          </>
        ) : null}

        {e.url ? (
          <a href={e.url} target="_blank" rel="noopener noreferrer" className="mt-2 inline-flex items-center gap-1 text-caption font-medium text-ink hover:underline">
            {c.openSite}
            <ExternalLink size={11} />
          </a>
        ) : null}

        <details className="mt-2">
          <summary className="cursor-pointer text-caption text-ink-faint hover:text-ink-muted">{c.technical}</summary>
          <pre className="mt-1 max-h-48 overflow-auto font-mono text-[11px] leading-relaxed whitespace-pre-wrap break-words text-ink-muted">
            {e.calls.map((call) => `${call.tool}\n${JSON.stringify(call.args ?? {}, null, 2)}`).join("\n\n")}
          </pre>
        </details>
      </div>
    </details>
  );
}

function TurnBlock({ turn, open, lang, c }: { turn: Turn; open: boolean; lang: Lang; c: SourcesCopy }) {
  return (
    <details open={open} className="group/turn border-t border-border first:border-t-0">
      <summary className="flex cursor-pointer list-none items-start gap-2 px-2 pt-3 pb-1.5 [&::-webkit-details-marker]:hidden">
        <span className="min-w-0 flex-1">
          <span className="line-clamp-2 break-words text-footnote font-medium text-ink">{turn.question}</span>
          <span className="mt-0.5 block text-caption text-ink-muted tabular-nums">
            {c.sources(turn.entries.length)} · {c.lookupsN(turn.calls)}
            {turn.ms ? ` · ${dur(turn.ms)}` : ""}
            {turn.failed ? <span className="text-contradicted"> · {turn.failed} {c.failed.toLowerCase()}</span> : null}
          </span>
        </span>
        <ChevronRight size={13} className="mt-1 shrink-0 text-ink-faint transition-transform group-open/turn:rotate-90" />
      </summary>
      <div className="pb-1">
        {turn.entries.map((e) => (
          <EntryRow key={e.key} e={e} lang={lang} c={c} />
        ))}
      </div>
    </details>
  );
}

export function SourcesPanel({ turns, t, lang, onClose }: { turns: Turn[]; t: T; lang: Lang; onClose: () => void }) {
  const c = copyFor(lang);
  const ordered = useMemo(() => [...turns].reverse(), [turns]);
  const distinct = useMemo(() => new Set(turns.flatMap((x) => x.entries.map((e) => e.key))).size, [turns]);
  const lookups = turns.reduce((n, x) => n + x.calls, 0);
  return (
    <motion.aside
      initial={{ opacity: 0, y: -6, scale: 0.98 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      transition={{ duration: 0.18, ease: [0.16, 1, 0.3, 1] }}
      className="popover-material absolute top-14 right-3 z-20 flex max-h-[calc(100%-88px)] w-[368px] max-w-[calc(100vw-24px)] origin-top-right flex-col rounded-panel"
    >
      <div className="flex items-center justify-between px-4 pt-3.5 pb-1">
        <h2 className="text-footnote font-medium text-ink-muted">
          {t.sources} <span className="tabular-nums">{distinct}</span>
        </h2>
        <button type="button" onClick={onClose} aria-label={t.m.close} className="flex size-6 items-center justify-center rounded-row text-ink-muted hover:bg-surface-raised hover:text-ink">
          <X size={14} />
        </button>
      </div>
      <p className="px-4 pb-2 text-caption leading-relaxed text-ink-muted">
        {turns.length ? `${c.answers(turns.length)} · ${c.lookupsN(lookups)}. ` : ""}
        {c.hint}
      </p>
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-2 pb-2">
        {turns.length === 0 ? <p className="px-2 py-3 text-footnote text-ink-muted">{c.empty}</p> : null}
        {ordered.map((turn, i) => (
          <TurnBlock key={turn.id} turn={turn} open={i === 0} lang={lang} c={c} />
        ))}
      </div>
    </motion.aside>
  );
}

