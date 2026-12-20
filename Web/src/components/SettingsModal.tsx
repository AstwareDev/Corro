"use client";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronDown, Info, Languages, Lock, Search, SlidersHorizontal, X, type LucideIcon } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { type Effort, type RunOpts, type Speed } from "@/lib/api";
import { describeContext, type Privacy } from "@/lib/context";
import { LANGS, type Lang, type T } from "@/lib/i18n";
import { Toggle } from "./Composer";

const EASE = [0.16, 1, 0.3, 1] as const;
type Tab = "general" | "model" | "data" | "about";
const NAV: { id: Tab; icon: LucideIcon }[][] = [
  [{ id: "general", icon: Languages }],
  [
    { id: "model", icon: SlidersHorizontal },
    { id: "data", icon: Lock },
  ],
  [{ id: "about", icon: Info }],
];

interface Row { tab: Tab; key: string; title: string; desc: string; badge?: string; control?: ReactNode; warn?: boolean }

type Props = {
  open: boolean; onClose: () => void; t: T; lang: Lang; onLang: (l: Lang) => void;
  opts: RunOpts; onOpts: (o: RunOpts) => void; speeds: Speed[]; chatCount: number; onClearAll: () => void;
  mascot: boolean; onMascot: (on: boolean) => void; suggest: boolean; onSuggest: (on: boolean) => void;
  privacy: Privacy; onPrivacy: (patch: Partial<Privacy>) => void; locBlocked: boolean;
};

export function SettingsModal(p: Props) {
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  if (!mounted) return null;
  return createPortal(<AnimatePresence>{p.open && <Dialog {...p} />}</AnimatePresence>, document.body);
}

function Dialog({ onClose, t, lang, onLang, opts, onOpts, speeds, chatCount, onClearAll, mascot, onMascot, suggest, onSuggest, privacy, onPrivacy, locBlocked }: Props) {
  const m = t.m;
  const [tab, setTab] = useState<Tab>("general");
  const [q, setQ] = useState("");
  const [armed, setArmed] = useState(false);

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prev?.focus?.();
    };
  }, [onClose]);
  useEffect(() => setArmed(false), [tab]);

  const sectionTitle: Record<Tab, string> = { general: m.yourSetup, model: m.answers, data: m.privacy, about: m.about };

  const rows: Row[] = [
    { tab: "general", key: "lang", title: t.language, desc: m.languageHint, control: <LangSelect lang={lang} onLang={onLang} /> },
    {
      tab: "general", key: "mascot", title: m.mascot, desc: m.mascotHint,
      control: (
        <button type="button" role="switch" aria-checked={mascot} aria-label={m.mascot} onClick={() => onMascot(!mascot)} className="flex h-8 items-center">
          <Toggle on={mascot} />
        </button>
      ),
    },
    {
      tab: "model", key: "speed", title: m.speed, desc: `${m.speedHint} ${opts.speed === "ultrafast" ? m.ultrafastHint : m.standardHint}.`,
      control: <Segmented value={opts.speed} onChange={(v) => onOpts({ ...opts, speed: v as Speed })} items={(["standard", "ultrafast"] as Speed[]).map((s) => ({ id: s, label: s === "ultrafast" ? m.ultrafast : m.standard, disabled: !speeds.includes(s) }))} />,
    },
    {
      tab: "model", key: "thinking", title: m.thinking,
      desc: m.thinkingHint,
      warn: opts.effort === "max",
      control: <Segmented value={opts.effort} onChange={(v) => onOpts({ ...opts, effort: v as Effort })} items={(["off", "low", "high", "max"] as Effort[]).map((e) => ({ id: e, label: m[e], warn: e === "max" }))} />,
    },
    {
      tab: "model", key: "research", title: m.research, desc: m.researchHint,
      control: (
        <button type="button" role="switch" aria-checked={opts.research} aria-label={m.research} onClick={() => onOpts({ ...opts, research: !opts.research })} className="flex h-8 items-center">
          <Toggle on={opts.research} />
        </button>
      ),
    },
    {
      tab: "model", key: "suggest", title: m.suggestTitle, desc: m.suggestHint,
      control: (
        <button type="button" role="switch" aria-checked={suggest} aria-label={m.suggestTitle} onClick={() => onSuggest(!suggest)} className="flex h-8 items-center">
          <Toggle on={suggest} />
        </button>
      ),
    },
    {
      tab: "data", key: "ctxTime", title: m.ctxTimeTitle, desc: m.ctxTimeHint,
      control: (
        <button type="button" role="switch" aria-checked={privacy.time} aria-label={m.ctxTimeTitle} onClick={() => onPrivacy({ time: !privacy.time })} className="flex h-8 items-center">
          <Toggle on={privacy.time} />
        </button>
      ),
    },
    {
      tab: "data", key: "ctxLoc", title: m.ctxLocTitle, desc: privacy.location && locBlocked ? m.ctxLocBlocked : m.ctxLocHint, warn: privacy.location && locBlocked,
      control: (
        <button type="button" role="switch" aria-checked={privacy.location} aria-label={m.ctxLocTitle} onClick={() => onPrivacy({ location: !privacy.location })} className="flex h-8 items-center">
          <Toggle on={privacy.location} />
        </button>
      ),
    },
    { tab: "data", key: "ctxSent", title: m.ctxSentTitle, desc: describeContext(privacy, lang, m.ctxNone, m.ctxNoPos) },
    { tab: "data", key: "history", title: m.historyTitle, badge: m.localOnly, desc: m.dataHint, control: <span className="text-footnote tabular-nums text-ink-muted">{chatCount}</span> },
    {
      tab: "data", key: "delete", title: t.deleteAll, desc: m.deleteAllHint,
      control: (
        <button
          type="button"
          disabled={!chatCount}
          onClick={() => {
            if (!armed) return setArmed(true);
            onClearAll();
            setArmed(false);
          }}
          className={clsx(
            "h-8 rounded-row px-3 text-footnote font-medium transition-colors disabled:opacity-40",
            armed ? "bg-contradicted text-white hover:opacity-90" : "bg-surface-raised text-contradicted hover:bg-surface-sunken",
          )}
        >
          {armed ? `${m.del}?` : m.del}
        </button>
      ),
    },
    { tab: "about", key: "sources", title: m.sourcesTitle, desc: m.aboutText },
    { tab: "about", key: "prices", title: m.pricesTitle, desc: m.pricesHint },
  ];

  const query = q.trim().toLowerCase();
  const visible = query ? rows.filter((r) => `${r.title} ${r.desc}`.toLowerCase().includes(query)) : rows.filter((r) => r.tab === tab);
  const groups = (query ? (["general", "model", "data", "about"] as Tab[]) : [tab]).map((g) => ({ tab: g, rows: visible.filter((r) => r.tab === g) })).filter((g) => g.rows.length);

  return (
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.16 }}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 p-3 backdrop-blur-[4px] sm:p-6"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <motion.div
        role="dialog"
        aria-modal="true"
        aria-label={m.settings}
        initial={{ opacity: 0, scale: 0.97, y: 8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        exit={{ opacity: 0, scale: 0.97, y: 8 }}
        transition={{ duration: 0.2, ease: EASE }}
        className="modal-material flex h-[min(720px,calc(100dvh-24px))] w-full max-w-[1000px] flex-col overflow-hidden rounded-[14px]"
      >
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-border px-5">
          <h2 className="text-title font-semibold tracking-[-0.01em]">{m.settings}</h2>
          <button type="button" onClick={onClose} aria-label={m.close} className="flex size-8 items-center justify-center rounded-row text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink">
            <X size={18} />
          </button>
        </header>

        <div className="flex min-h-0 flex-1 flex-col sm:flex-row">
          <nav aria-label={m.settings} className="scroll-thin shrink-0 border-b border-border p-3 sm:w-[232px] sm:overflow-y-auto sm:border-r sm:border-b-0">
            <label className="mb-3 flex h-9 items-center gap-2 rounded-row bg-surface-raised px-2.5 text-ink-muted">
              <Search size={15} className="shrink-0" />
              <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={m.searchSettings} aria-label={m.searchSettings} className="w-full bg-transparent text-body text-ink outline-none placeholder:text-ink-muted" />
            </label>
            <div className="flex gap-1 overflow-x-auto sm:flex-col sm:gap-0">
              {NAV.map((group, gi) => (
                <div key={gi} className={clsx("flex gap-1 sm:flex-col sm:gap-0.5", gi > 0 && "sm:mt-2 sm:border-t sm:border-border sm:pt-2")}>
                  {group.map(({ id, icon: Icon }) => {
                    const active = !query && tab === id;
                    return (
                      <button
                        key={id}
                        type="button"
                        onClick={() => {
                          setQ("");
                          setTab(id);
                        }}
                        aria-current={active ? "page" : undefined}
                        className={clsx(
                          "flex h-9 shrink-0 items-center gap-2.5 rounded-row px-2.5 text-left text-body whitespace-nowrap transition-colors",
                          active ? "bg-surface-raised font-medium text-ink" : "text-ink-muted hover:bg-surface-raised hover:text-ink",
                        )}
                      >
                        <Icon size={16} className="shrink-0" />
                        {m[id]}
                      </button>
                    );
                  })}
                </div>
              ))}
            </div>
          </nav>

          <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-5 py-5 sm:px-7">
            {groups.length === 0 ? <p className="py-10 text-center text-body text-ink-muted">{m.noSettings}</p> : null}
            {groups.map((g, gi) => (
              <section key={g.tab} className={clsx(gi > 0 && "mt-8")}>
                <h3 className="mb-1 text-[15px] font-semibold tracking-[-0.01em]">{sectionTitle[g.tab]}</h3>
                <div>
                  {g.rows.map((r) => (
                    <div key={r.key} className="flex flex-col gap-3 border-b border-border py-4 last:border-b-0 sm:flex-row sm:items-center sm:justify-between sm:gap-8">
                      <div className="min-w-0 max-w-[520px]">
                        <div className="flex items-center gap-2">
                          <span className="text-body font-medium text-ink">{r.title}</span>
                          {r.badge ? <span className="rounded-[5px] bg-surface-raised px-1.5 py-px text-[11px] font-medium text-ink-muted">{r.badge}</span> : null}
                        </div>
                        <p className={clsx("mt-1 text-footnote leading-relaxed", r.warn ? "text-partial" : "text-ink-muted")}>{r.desc}</p>
                      </div>
                      {r.control ? <div className="shrink-0">{r.control}</div> : null}
                    </div>
                  ))}
                </div>
              </section>
            ))}
          </div>
        </div>
      </motion.div>
    </motion.div>
  );
}

function Segmented({ value, onChange, items }: { value: string; onChange: (v: string) => void; items: { id: string; label: string; disabled?: boolean; warn?: boolean }[] }) {
  return (
    <div role="radiogroup" className="flex rounded-row bg-surface-raised p-0.5">
      {items.map((x) => (
        <button
          key={x.id}
          type="button"
          role="radio"
          aria-checked={value === x.id}
          disabled={x.disabled}
          onClick={() => onChange(x.id)}
          className={clsx(
            "h-8 rounded-[6px] px-3 text-footnote whitespace-nowrap transition-colors disabled:cursor-not-allowed disabled:opacity-40",
            value === x.id ? "bg-surface font-medium shadow-[0_1px_2px_rgba(13,13,18,0.08)]" : "text-ink-muted hover:text-ink",
            value === x.id && x.warn && "text-partial",
          )}
        >
          {x.label}
        </button>
      ))}
    </div>
  );
}

function LangSelect({ lang, onLang }: { lang: Lang; onLang: (l: Lang) => void }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const cur = LANGS.find((l) => l.id === lang) ?? LANGS[0];
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  return (
    <div ref={ref} className="relative w-[220px]">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="listbox"
        aria-expanded={open}
        className="flex h-9 w-full items-center gap-2.5 rounded-row bg-surface-raised px-3 text-left text-body transition-colors hover:bg-surface-sunken"
      >
        <Flag src={cur.flag} />
        <span className="flex-1">{cur.label}</span>
        <ChevronDown size={15} className={clsx("text-ink-muted transition-transform", open && "rotate-180")} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.ul
            role="listbox"
            initial={{ opacity: 0, y: -4, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.98 }}
            transition={{ duration: 0.14, ease: EASE }}
            className="popover-material absolute right-0 left-0 top-full z-10 mt-1 origin-top rounded-popover p-1"
          >
            {LANGS.map((l) => (
              <li key={l.id}>
                <button
                  type="button"
                  role="option"
                  aria-selected={l.id === lang}
                  onClick={() => {
                    onLang(l.id);
                    setOpen(false);
                  }}
                  className="flex h-9 w-full items-center gap-2.5 rounded-row px-2.5 text-left text-body transition-colors hover:bg-surface-raised"
                >
                  <Flag src={l.flag} />
                  <span className="flex-1">{l.label}</span>
                  {l.id === lang && <Check size={14} className="text-ink" />}
                </button>
              </li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}

// eslint-disable-next-line @next/next/no-img-element
const Flag = ({ src }: { src: string }) => <img src={src} alt="" width={20} height={14} className="h-3.5 w-5 shrink-0 rounded-[2px] object-cover ring-1 ring-black/10" />;
