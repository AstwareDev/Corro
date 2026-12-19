"use client";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronRight, Copy } from "lucide-react";
import { useState } from "react";
import type { ToolRun } from "@/lib/api";
import type { T } from "@/lib/i18n";

const EASE = [0.16, 1, 0.3, 1] as const;
const MAX_CHARS = 20_000;
const ARG_KEYS = ["query", "question", "location", "from", "url", "urls", "brand", "item", "widget"];

export function callHint(r: ToolRun): string {
  const a = (r.args ?? {}) as Record<string, unknown>;
  if (r.name === "taxi_price" && a.from && a.to) return `${String(a.from)} → ${String(a.to)}`;
  if (r.name === "compare_basket" && Array.isArray(a.items)) return (a.items as { item?: string }[]).map((i) => i.item).filter(Boolean).slice(0, 4).join(", ");
  for (const k of ARG_KEYS) {
    const v = a[k];
    const s = Array.isArray(v) ? String(v[0] ?? "") : typeof v === "string" ? v : "";
    if (s) return s.replace(/^https?:\/\/(www\.)?/, "");
  }
  return "";
}

const pretty = (v: unknown) => {
  const s = v === undefined ? "" : JSON.stringify(v, null, 2);
  return s.length > MAX_CHARS ? `${s.slice(0, MAX_CHARS)}\n… (${s.length - MAX_CHARS} more characters)` : s;
};

function Block({ label, text, t }: { label: string; text: string; t: T }) {
  const [copied, setCopied] = useState(false);
  return (
    <div>
      <div className="mb-1 flex items-center justify-between text-caption font-medium text-ink-muted">
        <span>{label}</span>
        <button
          type="button" title={t.copy} aria-label={`${t.copy} ${label}`}
          onClick={() => { void navigator.clipboard?.writeText(text); setCopied(true); setTimeout(() => setCopied(false), 1200); }}
          className="flex size-6 items-center justify-center rounded-row hover:bg-surface-raised hover:text-ink"
        >
          {copied ? <Check size={12} /> : <Copy size={12} />}
        </button>
      </div>
      <pre className="scroll-thin max-h-60 overflow-auto rounded-lg bg-soft p-2.5 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap break-words text-ink">{text || "–"}</pre>
    </div>
  );
}

function Row({ run, t }: { run: ToolRun; t: T }) {
  const [open, setOpen] = useState(false);
  const hint = callHint(run);
  const running = run.state === "running";
  const failed = !running && (run.result?.error || run.result?.ok === false);
  return (
    <div>
      <button type="button" onClick={() => setOpen((o) => !o)} aria-expanded={open} className="group flex w-full items-center gap-2 rounded-row py-1 text-left text-footnote">
        {running ? (
          <span className="spin inline-block size-3 shrink-0 rounded-full border-[1.5px] border-border border-t-ink" aria-hidden />
        ) : failed ? (
          <span className="flex size-3 shrink-0 items-center justify-center text-[11px] leading-none text-contradicted" aria-hidden>!</span>
        ) : (
          <Check size={13} className="shrink-0 text-corroborated" />
        )}
        <span className={clsx("min-w-0 truncate", running ? "text-ink" : "text-ink-muted group-hover:text-ink")}>
          {t.steps[run.name] ?? run.name}
          {hint ? <span className="text-ink-faint"> · {hint}</span> : null}
        </span>
        {!running && run.ms != null ? <span className="shrink-0 text-caption tabular-nums text-ink-faint">{run.ms < 1000 ? `${run.ms} ms` : `${(run.ms / 1000).toFixed(1)} s`}</span> : null}
        <ChevronRight size={12} className={clsx("shrink-0 text-ink-faint transition-transform", open && "rotate-90")} />
      </button>
      <AnimatePresence initial={false}>
        {open ? (
          <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.2, ease: EASE }} className="overflow-hidden">
            <div className="space-y-2.5 pt-1 pb-2 pl-5">
              <Block label={t.card.toolInput} text={pretty(run.args ?? (run.argsRaw ? safeParse(run.argsRaw) : {}))} t={t} />
              <Block label={t.card.toolOutput} text={running ? "…" : pretty(run.result)} t={t} />
            </div>
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>
  );
}

const safeParse = (s: string) => { try { return JSON.parse(s); } catch { return s; } };

export function ToolTrace({ tools, thinking, t }: { tools: ToolRun[]; thinking?: string; t: T }) {
  return (
    <div className="mb-3 ml-[9px] space-y-0.5 border-l border-border py-1 pl-4">
      {thinking ? <p className="mb-1.5 max-h-48 overflow-auto whitespace-pre-wrap text-footnote leading-relaxed text-ink-muted scroll-thin">{thinking}</p> : null}
      {tools.map((r) => <Row key={r.id} run={r} t={t} />)}
    </div>
  );
}
