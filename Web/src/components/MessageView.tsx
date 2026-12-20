"use client";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronRight, Copy, LoaderCircle, RotateCcw, Square, Volume2 } from "lucide-react";
import { memo, useEffect, useState } from "react";
import type { ChatMessage } from "@/lib/api";
import { askedOf } from "@/lib/chats";
import type { Lang, T } from "@/lib/i18n";
import { stopSpeech, toggleSpeech, useSpeech, useVoiceAvailable } from "@/lib/speech";
import { CorroMark, CorroMarkLoading } from "./Brand";
import { Markdown } from "./Markdown";
import { callHint, ToolTrace } from "./ToolTrace";
import { WidgetStack } from "./widgets";

const EASE = [0.16, 1, 0.3, 1] as const;
const fmt = (ms: number) => (ms < 60_000 ? `${Math.max(1, Math.round(ms / 1000))}s` : `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`);

function useElapsed(running: boolean) {
  const [start] = useState(() => Date.now());
  const [now, setNow] = useState(start);
  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(id);
  }, [running]);
  return now - start;
}

export const MessageView = memo(MessageViewImpl);

function CopyButton({ text, t }: { text: string; t: T }) {
  const [copied, setCopied] = useState(false);
  return (
    <button
      type="button"
      title={copied ? t.copied : t.copy}
      aria-label={t.copy}
      onClick={() => {
        void navigator.clipboard?.writeText(text);
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
      }}
      className="flex size-7 items-center justify-center rounded-row text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink"
    >
      {copied ? <Check size={14} /> : <Copy size={14} />}
    </button>
  );
}

function MessageViewImpl({ m, t, lang, onRetry, onAnswer }: { m: ChatMessage; t: T; lang: Lang; onRetry?: () => void; onAnswer?: (text: string) => void }) {
  const voice = useVoiceAvailable();
  const phase = useSpeech(m.id);
  useEffect(() => () => stopSpeech(m.id), [m.id]);
  const running = !!m.pending;
  const all = m.tools ?? [];
  const tools = all.filter((r) => r.name !== "show_widget" && r.name !== "ask_user");
  const asked = onAnswer ? askedOf(m) : null;
  const live = useElapsed(running);
  const [open, setOpen] = useState(false);
  const [wasLive] = useState(!!m.pending);

  if (m.role === "user") {
    return (
      <motion.div initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25, ease: EASE }} className="flex flex-col items-end">
        <div className="min-w-0 max-w-[75%] break-words rounded-2xl bg-ink px-4 py-2 text-body leading-normal text-surface">
          {m.images?.length ? (
            <div className="mb-2 flex flex-wrap justify-end gap-1.5">
              {m.images.map((src, i) => (
                // eslint-disable-next-line @next/next/no-img-element
                <img key={i} src={src} alt="" className="h-24 max-w-[9rem] rounded-[10px] object-cover" />
              ))}
            </div>
          ) : null}
          <Markdown text={m.content} onInk />
        </div>
        <div className="mt-1 flex items-center">
          <CopyButton text={m.content} t={t} />
        </div>
      </motion.div>
    );
  }

  const elapsed = running ? live : (m.ms ?? 0);
  const current = running ? tools.find((r) => r.state === "running") : undefined;
  const now = current ? `${t.steps[current.name] ?? current.name}${callHint(current) ? ` · ${callHint(current)}` : ""}` : null;
  const parts = [
    running ? (now ?? `${t.m.workingFor} ${fmt(elapsed)}`) : elapsed >= 1000 ? `${t.m.workedFor} ${fmt(elapsed)}` : null,
    running && now ? fmt(elapsed) : null,
    !running && tools.length ? `${tools.length} ${tools.length === 1 ? t.m.step : t.m.steps}` : null,
  ].filter(Boolean);
  const hasTrace = tools.length > 0 || !!m.thinking;
  const traceOpen = open || (running && !m.content && !!m.thinking);

  const head = (
    <>
      <motion.span initial={{ opacity: 0, scale: 0.2, rotate: -35 }} animate={{ opacity: 1, scale: 1, rotate: 0 }} transition={{ duration: 0.4, ease: EASE }} className="flex">
        {running ? <CorroMarkLoading className="size-5" /> : <CorroMark className="size-5" />}
      </motion.span>
      <span className="font-display text-body font-semibold uppercase leading-none tracking-[-0.02em]">Corro</span>
      {parts.length ? <span className="min-w-0 truncate text-caption font-medium tabular-nums text-ink-muted">{parts.join(" · ")}{running && !current && !m.content ? "…" : ""}</span> : null}
    </>
  );

  return (
    <motion.div initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25, ease: EASE }} className="min-w-0">
      {hasTrace ? (
        <button type="button" onClick={() => setOpen((o) => !o)} aria-expanded={traceOpen} className="flex items-center gap-1.5 rounded-row py-1.5 text-ink">
          {head}
          <ChevronRight size={13} className={clsx("shrink-0 text-ink-faint transition-transform", traceOpen && "rotate-90")} />
        </button>
      ) : (
        <div className="flex items-center gap-1.5 py-1.5 text-ink">{head}</div>
      )}

      <AnimatePresence initial={false}>
        {traceOpen && hasTrace && (
          <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.22, ease: EASE }} className="overflow-hidden">
            <ToolTrace tools={tools} thinking={m.thinking} t={t} />
          </motion.div>
        )}
      </AnimatePresence>

      <div className="mt-1.5 space-y-3">
        {m.content ? (
          <div className="corro-selectable text-prose leading-[1.65] text-ink">
            <Markdown text={m.content} streaming={running} animate={wasLive} />
          </div>
        ) : null}
        <WidgetStack tools={all} t={t} lang={lang} />
        {asked ? (
          <div className="space-y-2">
            {asked.options.length ? (
              <div className="flex flex-wrap gap-2" role="group" aria-label={asked.question}>
                {asked.options.map((o, i) => (
                  <motion.button
                    key={o}
                    type="button"
                    onClick={() => onAnswer!(o)}
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{ duration: 0.25, delay: 0.05 * i, ease: EASE }}
                    whileTap={{ scale: 0.97 }}
                    className="h-9 rounded-full border border-border-strong bg-surface px-4 text-footnote font-medium text-ink transition-colors hover:bg-surface-raised"
                  >
                    {o}
                  </motion.button>
                ))}
              </div>
            ) : null}
            <p className="text-caption text-ink-muted">{asked.options.length ? t.s.orType : t.s.typeBelow}</p>
          </div>
        ) : null}
        {m.notice ? <p className="text-footnote text-partial">{m.notice}</p> : null}
        {m.error ? (
          <div className="flex flex-wrap items-center gap-3 rounded-panel bg-bad-bg px-3.5 py-2.5 text-footnote text-contradicted">
            <span className="min-w-0 break-words">{m.error}</span>
            {onRetry ? (
              <button type="button" onClick={onRetry} className="flex items-center gap-1 rounded-full border border-current px-2.5 py-0.5 text-caption font-medium hover:opacity-70">
                <RotateCcw size={12} />
                {t.retry}
              </button>
            ) : null}
          </div>
        ) : null}
        {!running && m.content ? (
          <div className="flex items-center gap-1 text-ink-muted">
            <CopyButton text={m.content} t={t} />
            {voice ? (
              <button
                type="button"
                title={phase === "error" ? t.voiceError : phase === "idle" ? t.listen : t.stopListening}
                aria-label={phase === "idle" || phase === "error" ? t.listen : t.stopListening}
                aria-pressed={phase === "loading" || phase === "playing"}
                onClick={() => void toggleSpeech(m.id, m.content, lang)}
                className={clsx(
                  "flex size-7 items-center justify-center rounded-row transition-colors hover:bg-surface-raised hover:text-ink",
                  phase === "playing" && "text-ink",
                  phase === "error" && "text-contradicted",
                )}
              >
                {phase === "loading" ? <LoaderCircle size={14} className="animate-spin" /> : phase === "playing" ? <Square size={11} fill="currentColor" /> : <Volume2 size={14} />}
              </button>
            ) : null}
          </div>
        ) : null}
      </div>
    </motion.div>
  );
}
