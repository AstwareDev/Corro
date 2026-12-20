"use client";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { buildContext, locStatus, requestLocation, type Privacy } from "@/lib/context";
import { fetchSuggestions, health, streamChat, type ChatMessage, type Effort, type RunOpts, type Speed } from "@/lib/api";
import { rememberFull, type Photo } from "@/lib/attach";
import { applyEvent, askedOf, loadChats, newChat, saveChats, titleFrom, toApi, type Chat } from "@/lib/chats";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { ArrowLeftRight, Building2, Coffee, Droplet, Egg, Euro, MessageCircle, PanelRight, ShoppingBasket, Store, type LucideIcon } from "lucide-react";
import { uid } from "@/lib/format";
import { DICTS, type Lang } from "@/lib/i18n";
import { Composer } from "./Composer";
import { HeroLockup } from "./Brand";
import { Mascot, type MascotEvent } from "./Mascot";
import { MessageView } from "./MessageView";
import { PluginsProvider } from "./PluginsContext";
import { PluginsModal } from "./PluginsModal";
import { SearchModal } from "./SearchModal";
import { SettingsModal } from "./SettingsModal";
import { Sidebar } from "./Sidebar";
import { buildSources, countSources } from "@/lib/sources";
import { SourcesPanel } from "./SourcesPanel";

const pref = (k: string) => {
  try {
    return localStorage.getItem(`corro.${k}`);
  } catch {
    return null;
  }
};
const setPref = (k: string, v: string) => {
  try {
    localStorage.setItem(`corro.${k}`, v);
  } catch {
  }
};

const SUGGEST_ICONS: Record<string, LucideIcon> = { basket: ShoppingBasket, exchange: ArrowLeftRight, egg: Egg, building: Building2, coffee: Coffee, euro: Euro, oil: Droplet, store: Store };

const NO_MESSAGES: ChatMessage[] = [];

export function App() {
  const [ready, setReady] = useState(false);
  const [chats, setChats] = useState<Chat[]>([]);
  const [activeId, setActiveId] = useState("");
  const [lang, setLang] = useState<Lang>("en");
  const [opts, setOpts] = useState<RunOpts>({ speed: "ultrafast", effort: "off", research: false });
  const [mascotOn, setMascotOn] = useState(true);
  const [suggestOn, setSuggestOn] = useState(true);
  const [privacy, setPrivacy] = useState<Privacy>({ time: true, location: true });
  const [locBlocked, setLocBlocked] = useState(false);
  const [speeds, setSpeeds] = useState<Speed[]>(["standard", "ultrafast"]);
  const [searchOpen, setSearchOpen] = useState(false);
  const [pluginsOpen, setPluginsOpen] = useState(false);
  const [plugins, setPlugins] = useState<string[]>([]);
  const closePlugins = useCallback(() => setPluginsOpen(false), []);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [panel, setPanel] = useState(false);
  const [down, setDown] = useState(false);
  const abort = useRef<AbortController | null>(null);
  const [suggest, setSuggest] = useState<{ chatId: string; items: string[] } | null>(null);
  const suggestCtl = useRef<AbortController | null>(null);
  const stopped = useRef(false);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  const t = DICTS[lang];
  const active = useMemo(() => chats.find((c) => c.id === activeId), [chats, activeId]);
  const messages = active?.messages ?? NO_MESSAGES;
  const sourceTurns = useMemo(() => buildSources(messages, t, lang), [messages, t, lang]);

  useEffect(() => {
    const block = (e: DragEvent) => {
      const el = e.target instanceof Element ? e.target : (e.target as Node | null)?.parentElement;
      if (!el?.closest(".corro-selectable, input, textarea, [contenteditable]:not([contenteditable='false'])")) e.preventDefault();
    };
    document.addEventListener("dragstart", block);
    return () => document.removeEventListener("dragstart", block);
  }, []);

  useEffect(() => {
    const saved = loadChats();
    const fresh = newChat();
    setChats([fresh, ...saved]);
    setActiveId(fresh.id);
    const l = pref("lang");
    setLang(l === "ru" || l === "hy" || l === "en" ? l : navigator.language.startsWith("ru") ? "ru" : navigator.language.startsWith("hy") ? "hy" : "en");
    const sp = pref("speed"), ef = pref("effort");
    setOpts({
      speed: sp === "standard" || sp === "ultrafast" ? sp : "ultrafast",
      effort: (["off", "low", "high", "max"] as Effort[]).includes(ef as Effort) ? (ef as Effort) : "off",
      research: pref("research") === "1",
    });
    try {
      const ids: unknown = JSON.parse(pref("plugins") ?? "[]");
      if (Array.isArray(ids)) setPlugins(ids.filter((x): x is string => typeof x === "string"));
    } catch {
    }
    setMascotOn(pref("mascot") !== "0");
    setSuggestOn(pref("suggest") !== "0");
    setPrivacy({ time: pref("ctxTime") !== "0", location: pref("ctxLoc") !== "0" });
    setReady(true);
    void health().then((h) => {
      setDown(!h);
      if (h?.speeds?.length) {
        setSpeeds(h.speeds);
        setOpts((o) => (h.speeds!.includes(o.speed) ? o : { ...o, speed: h.speeds![0] }));
      }
    });
  }, []);

  useEffect(() => {
    document.documentElement.lang = lang;
    setPref("lang", lang);
  }, [lang]);
  useEffect(() => {
    if (!ready) return;
    setPref("speed", opts.speed);
    setPref("effort", opts.effort);
    setPref("research", opts.research ? "1" : "0");
    setPref("plugins", JSON.stringify(plugins));
    setPref("mascot", mascotOn ? "1" : "0");
    setPref("suggest", suggestOn ? "1" : "0");
    setPref("ctxTime", privacy.time ? "1" : "0");
    setPref("ctxLoc", privacy.location ? "1" : "0");
  }, [opts, mascotOn, suggestOn, privacy, plugins, ready]);
  useEffect(() => {
    if (suggestOn) return;
    suggestCtl.current?.abort();
    setSuggest(null);
  }, [suggestOn]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((o) => !o);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  useEffect(() => {
    if (!ready) return;
    const id = setTimeout(() => saveChats(chats.filter((c) => c.messages.length)), 500);
    return () => clearTimeout(id);
  }, [chats, ready]);

  useEffect(() => {
    const el = scroller.current;
    if (el && stick.current) el.scrollTo({ top: el.scrollHeight });
  }, [messages]);

  const patchMessage = useCallback((chatId: string, msgId: string, f: (m: ChatMessage) => ChatMessage) => {
    setChats((cs) => cs.map((c) => (c.id === chatId ? { ...c, updatedAt: Date.now(), messages: c.messages.map((m) => (m.id === msgId ? f(m) : m)) } : c)));
  }, []);

  const run = useCallback(
    async (chatId: string, history: ChatMessage[]) => {
      const reply: ChatMessage = { id: uid(), role: "assistant", content: "", pending: true, tools: [] };
      stick.current = true;
      stopped.current = false;
      suggestCtl.current?.abort();
      setSuggest(null);
      setChats((cs) => cs.map((c) => (c.id === chatId ? { ...c, updatedAt: Date.now(), messages: [...history, reply] } : c)));
      setBusy(true);
      const ctrl = new AbortController();
      abort.current = ctrl;
      let queue: Parameters<typeof applyEvent>[1][] = [];
      let timer: ReturnType<typeof setTimeout> | undefined;
      const flush = () => {
        clearTimeout(timer);
        timer = undefined;
        if (!queue.length) return;
        const evs = queue;
        queue = [];
        patchMessage(chatId, reply.id, (m) => evs.reduce((acc, e) => applyEvent(acc, e), m));
      };
      try {
        const context = await buildContext(privacy, lang);
        setLocBlocked(locStatus() === "blocked");
        await streamChat(toApi(history), { ...opts, context, plugins, signal: ctrl.signal }, (e) => {
          queue.push(e);
          timer ??= setTimeout(flush, 33);
        });
        flush();
        patchMessage(chatId, reply.id, (m) => (m.pending ? { ...m, pending: false } : m));
        setDown(false);
      } catch (e) {
        flush();
        if (ctrl.signal.aborted) {
          patchMessage(chatId, reply.id, (m) => ({ ...m, pending: false }));
        } else {
          const unreachable = e instanceof TypeError;
          if (unreachable) setDown(true);
          patchMessage(chatId, reply.id, (m) => ({ ...m, pending: false, error: unreachable ? t.serverDown : (e as Error).message }));
        }
      } finally {
        setBusy(false);
        abort.current = null;
      }
    },
    [patchMessage, opts, privacy, plugins, lang, t.serverDown],
  );

  const send = useCallback(
    (text: string, photos: Photo[] = []) => {
      if (!active) return;
      const content = text || (photos.length ? t.s.photoPrompt : "");
      if (!content) return;
      const user: ChatMessage = { id: uid(), role: "user", content, ...(photos.length ? { images: photos.map((p) => p.thumb) } : {}) };
      if (photos.length) rememberFull(user.id, photos.map((p) => p.full));
      const history = [...active.messages, user];
      setChats((cs) => cs.map((c) => (c.id === active.id ? { ...c, title: c.title || titleFrom(content) } : c)));
      void run(active.id, history);
    },
    [active, run, t.s.photoPrompt],
  );

  const retry = useCallback(() => {
    if (!active || busy) return;
    const lastUser = active.messages.map((m) => m.role).lastIndexOf("user");
    if (lastUser >= 0) void run(active.id, active.messages.slice(0, lastUser + 1));
  }, [active, busy, run]);

  const stop = () => {
    stopped.current = true;
    abort.current?.abort();
  };

  const startNew = () => {
    if (busy) stop();
    const existing = chats.find((c) => !c.messages.length);
    if (existing) return setActiveId(existing.id);
    const c = newChat();
    setChats((cs) => [c, ...cs]);
    setActiveId(c.id);
  };

  const remove = (id: string) => {
    const rest = chats.filter((c) => c.id !== id);
    const keep = rest.length ? rest : [newChat()];
    setChats(keep);
    if (id === activeId) setActiveId(keep[0].id);
  };

  const clearAll = () => {
    const c = newChat();
    setChats([c]);
    setActiveId(c.id);
    saveChats([]);
  };

  const [mascotEvent, setMascotEvent] = useState<MascotEvent>(null);
  const wasBusy = useRef(false);
  useEffect(() => {
    if (wasBusy.current && !busy) {
      const last = messages.at(-1);
      if (last?.role === "assistant") {
        if (last.error) setMascotEvent({ kind: "error", at: Date.now() });
        else if (askedOf(last)) { }
        else if ((last.tools ?? []).some((r) => r.state === "done" && r.result && !(r.result as { error?: unknown }).error)) {
          const saving = (last.tools ?? []).map((r) => (r.result as { saving_vs_best_single_store_amd?: number } | undefined)?.saving_vs_best_single_store_amd ?? 0).find((v) => v > 0);
          setMascotEvent({ kind: "success", chip: saving ? `−${Math.round(saving).toLocaleString("en-US")} ֏` : null, at: Date.now() });
        }
        if (suggestOn && !last.error && !stopped.current && last.content.trim() && !askedOf(last)) {
          const ctl = new AbortController();
          suggestCtl.current = ctl;
          void fetchSuggestions(messages.slice(-4).map((m) => ({ role: m.role, content: m.content })), lang, ctl.signal).then((items) => {
            if (!ctl.signal.aborted && items.length) setSuggest({ chatId: activeId, items });
          });
        }
      }
    }
    wasBusy.current = busy;
  }, [busy, messages, lang, activeId, suggestOn]);

  if (!ready) return null;
  const empty = messages.length === 0;
  const lastFailed = messages.at(-1)?.error;
  const asking = !busy && !!askedOf(messages.at(-1));
  const ghost = !busy && !asking && suggest?.chatId === activeId ? suggest.items : undefined;

  const sourceCount = countSources(sourceTurns);

  return (
    <PluginsProvider value={plugins}>
    <div className="relative flex h-dvh overflow-hidden bg-surface">
      <Sidebar
        t={t}
        chats={chats}
        activeId={activeId}
        onSelect={setActiveId}
        onNew={startNew}
        onDelete={remove}
        onSearch={() => setSearchOpen(true)}
        onSettings={() => setSettingsOpen(true)}
        settingsOpen={settingsOpen}
        onPlugins={() => setPluginsOpen(true)}
      />

      <main className="relative flex min-w-0 flex-1 flex-col">
        {!empty && <div className="absolute top-3 right-3 z-20">
          <button
            type="button"
            onClick={() => setPanel((p) => !p)}
            aria-pressed={panel}
            title={t.sources}
            aria-label={t.sources}
            className={clsx(
              "flex h-8 items-center gap-1.5 rounded-row px-2 text-footnote transition-colors",
              panel ? "bg-surface-sunken text-ink" : "bg-surface-raised text-ink-muted hover:text-ink",
            )}
          >
            <PanelRight size={16} />
            {sourceCount ? <span className="tabular-nums">{sourceCount}</span> : null}
          </button>
        </div>}
        <AnimatePresence>{panel ? <SourcesPanel key="sources" turns={sourceTurns} t={t} lang={lang} onClose={() => setPanel(false)} /> : null}</AnimatePresence>

        {down ? <div className="mx-auto mt-3 w-fit max-w-[90%] rounded-full bg-warn-bg px-4 py-1.5 text-footnote text-partial">{t.serverDown}</div> : null}

        {empty ? (
          <div className="scroll-thin grid flex-1 grid-cols-[minmax(0,1fr)] grid-rows-[1fr_auto_1fr] justify-items-center overflow-y-auto px-5">
            <div className={clsx("flex w-full max-w-[768px] items-end justify-center pt-6", mascotOn ? "pb-8 max-sm:pb-24" : "pb-8")}>
                <HeroLockup className="h-[38px] w-auto text-ink sm:h-[46px]" />
            </div>
            <div className="relative w-full max-w-[768px]">
                {mascotOn && <Mascot busy={busy} event={mascotEvent} asking={asking} greet className="z-10" size={104} />}
                <Composer t={t} busy={busy} opts={opts} onOpts={setOpts} speeds={speeds} onSend={send} onStop={stop} autoFocus placement="bottom" tall />
            </div>
            <div className="w-full max-w-[768px] self-start pt-5 pb-6">
              <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.4, delay: 0.35, ease: [0.16, 1, 0.3, 1] }} className="corro-marquee -mx-2 py-1">
                <div className="corro-marquee-track">
                  {[0, 1].map((copy) => (
                    <div key={copy} className="flex shrink-0 gap-2 pr-2" aria-hidden={copy === 1 || undefined}>
                      {t.suggestions.map((s) => {
                        const Icon = SUGGEST_ICONS[s.icon] ?? MessageCircle;
                        return (
                          <button
                            key={s.title}
                            type="button"
                            tabIndex={copy === 1 ? -1 : undefined}
                            onClick={() => send(s.prompt)}
                            title={s.prompt}
                            className="flex h-9 shrink-0 items-center gap-2 rounded-full border border-border bg-surface px-3.5 text-footnote text-ink transition-colors hover:border-border-strong hover:bg-surface-raised"
                          >
                            <Icon size={15} className="text-ink-muted" />
                            {s.title}
                          </button>
                        );
                      })}
                    </div>
                  ))}
                </div>
              </motion.div>
            </div>
          </div>
        ) : (
          <>
            <div
              ref={scroller}
              onScroll={(e) => {
                const el = e.currentTarget;
                stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 120;
              }}
              className="scroll-thin min-h-0 flex-1 overflow-y-auto px-5"
            >
              <div className="mx-auto w-full max-w-[768px] space-y-8 pt-14 pb-24">
                {messages.map((m, i) => (
                  <MessageView key={m.id} m={m} t={t} lang={lang} onRetry={i === messages.length - 1 && lastFailed && !busy ? retry : undefined} onAnswer={i === messages.length - 1 && asking ? (a) => send(a) : undefined} />
                ))}
              </div>
            </div>
            <div className="shrink-0 px-5 pb-2">
              <div className="mx-auto w-full max-w-[768px]">
                <div className="relative">
                  {mascotOn && <Mascot busy={busy} event={mascotEvent} asking={asking} className="z-10" size={84} />}
                  <Composer t={t} busy={busy} opts={opts} onOpts={setOpts} speeds={speeds} onSend={send} onStop={stop} autoFocus asking={asking} ghost={ghost} />
                </div>
                <p className="py-2 text-center text-caption text-ink-muted">{t.m.disclaimer}</p>
              </div>
            </div>
          </>
        )}
      </main>

      <PluginsModal open={pluginsOpen} onClose={closePlugins} t={t} lang={lang} enabled={plugins} onEnabled={setPlugins} />
      <SearchModal open={searchOpen} onClose={() => setSearchOpen(false)} t={t} chats={chats} onSelect={setActiveId} onNew={startNew} onDelete={remove} />
      <SettingsModal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        t={t}
        lang={lang}
        onLang={setLang}
        opts={opts}
        onOpts={setOpts}
        speeds={speeds}
        chatCount={chats.filter((c) => c.title).length}
        onClearAll={clearAll}
        mascot={mascotOn}
        onMascot={setMascotOn}
        suggest={suggestOn}
        onSuggest={setSuggestOn}
        privacy={privacy}
        locBlocked={locBlocked}
        onPrivacy={(patch) => {
          setPrivacy((prev) => ({ ...prev, ...patch }));
          if (patch.location === true && !privacy.location) void requestLocation().then((s) => setLocBlocked(s === "blocked"));
          if (patch.location === false) setLocBlocked(false);
        }}
      />
    </div>
    </PluginsProvider>
  );
}
