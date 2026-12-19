"use client";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { ArrowLeft, Check, ChevronRight, ExternalLink, Loader2, Puzzle, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { createPortal } from "react-dom";
import { cityStatus, pluginAction, pluginsList, type PluginInfo } from "@/lib/api";
import type { Lang, T } from "@/lib/i18n";
import { PLUGINS, PLUGIN_UI, type Plugin } from "@/lib/plugins";
import { Chip } from "./cards/ui";
import { CitySignIn } from "./CityActions";
import { CITY_ACTION } from "@/lib/pluginWidgets";

const EASE = [0.16, 1, 0.3, 1] as const;
type UI = (typeof PLUGIN_UI)[Lang];

interface View { connected: boolean; connecting: boolean; error?: string; tools?: PluginInfo["tools"] }
interface Conn { enabled: string[]; onEnabled: Dispatch<SetStateAction<string[]>> }

export function PluginsModal({ open, onClose, t, lang, enabled, onEnabled }: { open: boolean; onClose: () => void; t: T; lang: Lang } & Conn) {
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  if (!mounted) return null;
  return createPortal(<AnimatePresence>{open && <Dialog onClose={onClose} t={t} lang={lang} enabled={enabled} onEnabled={onEnabled} />}</AnimatePresence>, document.body);
}

function Logo({ p, size }: { p: Plugin; size: number }) {
  return (
    <span className="flex shrink-0 items-center justify-center overflow-hidden rounded-[11px] border border-border bg-white" style={{ width: size, height: size, padding: size * 0.16 }}>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={p.logo} alt="" draggable={false} className="size-full object-contain" />
    </span>
  );
}

function Item({ p, lang, u, v, onOpen }: { p: Plugin; lang: Lang; u: UI; v: View; onOpen: () => void }) {
  return (
    <li className="border-b border-hairline last:border-b-0 sm:[&:nth-last-child(2):nth-child(odd)]:border-b-0">
      <button type="button" onClick={onOpen} className="group flex w-full items-start gap-3 rounded-[12px] p-3 text-left transition-colors hover:bg-surface-raised">
        <Logo p={p} size={44} />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-body font-semibold text-ink">{p.name}</span>
          <span className="mt-0.5 line-clamp-2 block text-footnote leading-snug text-ink-muted">{p.short[lang]}</span>
          <span className="mt-1 block truncate text-caption text-ink-muted">{u.kind} · {u.by} {p.author}</span>
        </span>
        {v.connecting ? (
          <Loader2 size={15} className="mt-3 shrink-0 animate-spin text-ink-muted" aria-label={u.connecting} />
        ) : v.connected ? (
          <span className="mt-2.5 inline-flex shrink-0 items-center gap-1 rounded-full bg-good-bg px-2 py-0.5 text-caption font-medium text-good"><Check size={11} strokeWidth={3} />{u.connected}</span>
        ) : (
          <ChevronRight size={16} className="mt-3 shrink-0 text-ink-muted opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100" />
        )}
      </button>
    </li>
  );
}

function Detail({ p, lang, u, v, unreachable, onBack, onConnect, onDisconnect }: {
  p: Plugin; lang: Lang; u: UI; v: View; unreachable: boolean; onBack: () => void; onConnect: () => void; onDisconnect: () => void;
}) {
  const [all, setAll] = useState(false);
  const [signedIn, setSignedIn] = useState<boolean | null>(null);
  const isCity = p.id === "yerevan-city";
  const ca = CITY_ACTION[lang];
  const refreshSession = useCallback(() => {
    if (!isCity || !v.connected) return setSignedIn(null);
    void cityStatus().then((r) => setSignedIn(r.ok ? r.data.signedIn : null));
  }, [isCity, v.connected]);
  useEffect(refreshSession, [refreshSession]);
  const names = v.tools?.length ? v.tools.map((x) => x.name) : p.tools;
  const tools = all ? names : names.slice(0, 4);
  const label = "text-caption font-medium text-ink-muted";
  const link = "inline-flex items-center gap-1 text-footnote text-ink underline-offset-2 hover:underline";
  return (
    <div>
      <button type="button" onClick={onBack} className="inline-flex items-center gap-1.5 rounded-row py-1 pr-2 text-footnote text-ink-muted transition-colors hover:text-ink">
        <ArrowLeft size={14} />{u.back}
      </button>

      <div className="mt-3 flex items-start gap-4">
        <Logo p={p} size={64} />
        <div className="min-w-0 flex-1">
          <h3 className="text-[19px] leading-tight font-semibold tracking-tight text-ink">{p.name}</h3>
          <p className="mt-1 text-footnote text-ink-muted">{u.by} {p.author} · {p.short[lang]}</p>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {v.connecting ? (
            <button type="button" disabled className="inline-flex h-8 items-center gap-1.5 rounded-full border border-border-strong px-3.5 text-[13px] font-medium text-ink-muted">
              <Loader2 size={14} className="animate-spin" />{u.connecting}
            </button>
          ) : v.connected ? (
            <>
              <span className="inline-flex h-8 items-center gap-1 rounded-full bg-good-bg px-3 text-[13px] font-medium text-good"><Check size={13} strokeWidth={3} />{u.connected}</span>
              <button type="button" onClick={onDisconnect} className="inline-flex h-8 items-center rounded-full border border-border-strong px-3.5 text-[13px] font-medium text-ink transition-colors hover:bg-surface-raised">{u.disconnect}</button>
            </>
          ) : (
            <button type="button" onClick={onConnect} className="inline-flex h-8 items-center rounded-full bg-ink px-3.5 text-[13px] font-medium text-surface transition-opacity hover:opacity-85">{u.connect}</button>
          )}
        </div>
      </div>
      {v.connecting ? <p className="mt-3 text-footnote text-ink-muted">{u.firstRun}</p> : null}
      {!v.connecting && v.error ? <p className="mt-3 text-footnote break-words text-bad">{u.failed}: {v.error}</p> : null}
      {unreachable && !v.connecting && !v.error ? <p className="mt-3 text-footnote text-warn">{u.unreachable}</p> : null}

      <div className="mt-5 grid gap-6 border-t border-hairline pt-5 md:grid-cols-[1fr_210px]">
        <div className="min-w-0">
          <p className="text-footnote leading-relaxed text-ink">{p.long[lang]}</p>

          <h4 className="mt-6 text-body font-semibold text-ink">{u.connectors}</h4>
          <div className="mt-2 rounded-[14px] bg-surface-raised p-3.5">
            <div className="flex items-center gap-2.5">
              <Logo p={p} size={28} />
              <span className="min-w-0 flex-1 truncate text-footnote font-medium text-ink">{p.name}</span>
              <span className={clsx("shrink-0 text-caption", v.connected ? "font-medium text-good" : "text-ink-muted")}>
                {v.connecting ? u.connecting : v.connected ? u.connected : u.notConnected}
              </span>
            </div>
            <dl className="mt-3 grid grid-cols-[84px_1fr] gap-x-3 gap-y-2.5 text-footnote">
              <dt className="text-ink-muted">{u.tools}</dt>
              <dd className="min-w-0">
                <span className="font-mono text-[12px] leading-relaxed break-words text-ink">{tools.join(", ")}{!all && names.length > 4 ? "…" : ""}</span>
                {names.length > 4 ? (
                  <button type="button" onClick={() => setAll((x) => !x)} className="mt-1 block text-footnote text-ink-muted underline-offset-2 hover:text-ink hover:underline">
                    {all ? u.showLess : `${u.showAll} ${names.length}`}
                  </button>
                ) : null}
              </dd>
              <dt className="text-ink-muted">{isCity && v.connected ? ca.account : u.signIn}</dt>
              <dd className={clsx(isCity && signedIn ? "font-medium text-good" : "text-ink")}>
                {isCity && v.connected ? (signedIn ? ca.signedIn : signedIn === false ? ca.signInNeeded : "…") : p.login ? u.signInRequired : u.signInNone}
              </dd>
            </dl>
          </div>
          {isCity && v.connected && signedIn === false ? <div className="mt-3"><CitySignIn lang={lang} onDone={refreshSession} /></div> : null}
          <p className="mt-4 rounded-[12px] bg-surface-raised px-3.5 py-2.5 text-footnote leading-relaxed text-ink-muted">{p.after[lang]}</p>
        </div>

        <aside className="space-y-4">
          <div>
            <p className={label}>{u.developer}</p>
            <p className="mt-0.5 flex flex-wrap items-center gap-1.5 text-footnote text-ink">{p.author}<Chip>{u.community}</Chip></p>
            <p className="mt-1 text-caption leading-snug text-ink-muted">{u.unofficial}</p>
          </div>
          <div>
            <p className={label}>{u.safety}</p>
            <p className="mt-0.5 text-footnote leading-snug text-ink">{p.safety[lang]}</p>
          </div>
          <div>
            <p className={label}>{u.authorization}</p>
            <p className="mt-0.5 text-footnote text-ink">{p.login ? u.signInRequired : u.signInNone}</p>
          </div>
          <div>
            <p className={label}>{u.licence}</p>
            <p className={clsx("mt-0.5 text-footnote leading-snug", p.license === "MIT" ? "text-ink" : "text-warn")}>{p.license === "MIT" ? u.mit : u.nonCommercial}</p>
          </div>
          <div>
            <p className={label}>{u.moreInfo}</p>
            <div className="mt-1 flex flex-col gap-1">
              <a href={`https://github.com/${p.repo}`} target="_blank" rel="noopener noreferrer" className={link}>{u.repo}<ExternalLink size={11} /></a>
              <a href={p.website} target="_blank" rel="noopener noreferrer" className={link}>{u.site}<ExternalLink size={11} /></a>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}

function Dialog({ onClose, t, lang, enabled, onEnabled }: { onClose: () => void; t: T; lang: Lang } & Conn) {
  const u = PLUGIN_UI[lang];
  const [sel, setSel] = useState<string | null>(null);
  const [infos, setInfos] = useState<Record<string, PluginInfo> | null | undefined>(undefined);
  const [busy, setBusy] = useState<Record<string, "connect" | "disconnect">>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const enabledNow = useRef(enabled);
  enabledNow.current = enabled;
  const plugin = PLUGINS.find((p) => p.id === sel) ?? null;

  const setInfo = useCallback((i: PluginInfo) => setInfos((m) => ({ ...(m ?? {}), [i.id]: i })), []);
  const done = useCallback((id: string) => setBusy((b) => Object.fromEntries(Object.entries(b).filter(([k]) => k !== id))), []);

  const connect = useCallback(async (id: string) => {
    setBusy((b) => ({ ...b, [id]: "connect" }));
    setErrors((e) => ({ ...e, [id]: "" }));
    const i = await pluginAction(id, "connect");
    done(id);
    if (!i) {
      setErrors((e) => ({ ...e, [id]: PLUGIN_UI[lang].unreachable }));
      return;
    }
    setInfo(i);
    if (i.status === "connected") onEnabled((ids) => (ids.includes(id) ? ids : [...ids, id]));
    else setErrors((e) => ({ ...e, [id]: i.error ?? "" }));
  }, [lang, onEnabled, setInfo, done]);

  const disconnect = useCallback(async (id: string) => {
    setBusy((b) => ({ ...b, [id]: "disconnect" }));
    onEnabled((ids) => ids.filter((x) => x !== id));
    const i = await pluginAction(id, "disconnect");
    done(id);
    if (i) setInfo(i);
  }, [onEnabled, setInfo, done]);

  useEffect(() => {
    let live = true;
    void pluginsList().then((list) => {
      if (!live) return;
      if (!list) {
        setInfos(null);
        return;
      }
      setInfos(Object.fromEntries(list.map((i) => [i.id, i])));
      for (const i of list) if (enabledNow.current.includes(i.id) && i.status === "off") void connect(i.id);
    });
    return () => {
      live = false;
    };
  }, [connect]);

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("keydown", key);
      prev?.focus?.();
    };
  }, [onClose]);

  const view = (id: string): View => {
    const i = infos?.[id];
    const connecting = busy[id] === "connect" || i?.status === "connecting";
    return {
      connecting,
      connected: !connecting && enabled.includes(id) && i?.status === "connected",
      error: errors[id] || (i?.status === "error" ? i.error : undefined),
      tools: i?.status === "connected" ? i.tools : undefined,
    };
  };

  return (
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.16 }}
      className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-black/30 p-6 backdrop-blur-[4px]"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <motion.div
        role="dialog"
        aria-modal="true"
        aria-label={u.title}
        initial={{ opacity: 0, scale: 0.97, y: -6 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        exit={{ opacity: 0, scale: 0.97, y: -6 }}
        transition={{ duration: 0.18, ease: EASE }}
        className="popover-material flex max-h-[min(700px,calc(100dvh-48px))] w-full max-w-[800px] flex-col overflow-hidden rounded-[16px] border border-border"
      >
        <div className="flex items-center justify-between gap-3 px-5 pt-4 pb-2">
          <h2 className="flex items-center gap-2 text-body font-semibold text-ink"><Puzzle size={17} className="text-ink-muted" />{u.title}</h2>
          <button type="button" onClick={onClose} aria-label={t.m.close} className="flex size-7 shrink-0 items-center justify-center rounded-row text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink">
            <X size={15} />
          </button>
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-5 pt-1 pb-5">
          {plugin ? (
            <Detail
              key={plugin.id}
              p={plugin}
              lang={lang}
              u={u}
              v={view(plugin.id)}
              unreachable={infos === null}
              onBack={() => setSel(null)}
              onConnect={() => void connect(plugin.id)}
              onDisconnect={() => void disconnect(plugin.id)}
            />
          ) : (
            <ul className="grid gap-x-6 sm:grid-cols-2">
              {PLUGINS.map((p) => <Item key={p.id} p={p} lang={lang} u={u} v={view(p.id)} onOpen={() => setSel(p.id)} />)}
            </ul>
          )}
        </div>

        <p className="border-t border-hairline px-5 py-3 text-caption leading-relaxed text-ink-muted">{u.foot}</p>
      </motion.div>
    </motion.div>
  );
}
