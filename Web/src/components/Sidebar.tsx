"use client";
import clsx from "clsx";
import { MessageCircle, MessageCirclePlus, PanelLeftClose, PanelLeftOpen, Puzzle, Search, Settings, type LucideIcon } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import type { Chat } from "@/lib/chats";
import type { T } from "@/lib/i18n";
import { CorroMark, CorroWordmark } from "./Brand";
import { ChatMenu } from "./ChatMenu";

const COLLAPSE_KEY = "corro.sidebar.collapsed";

const startOfDay = (ms: number) => {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
};

export function groupChats(chats: Chat[], t: T) {
  const today = startOfDay(Date.now());
  const b = { today: [] as Chat[], yesterday: [] as Chat[], week: [] as Chat[], month: [] as Chat[], older: [] as Chat[] };
  for (const c of [...chats].sort((x, y) => y.updatedAt - x.updatedAt)) {
    const diff = Math.round((today - startOfDay(c.updatedAt)) / 86_400_000);
    if (diff <= 0) b.today.push(c);
    else if (diff === 1) b.yesterday.push(c);
    else if (diff <= 7) b.week.push(c);
    else if (diff <= 30) b.month.push(c);
    else b.older.push(c);
  }
  return (
    [
      [t.m.today, b.today],
      [t.m.yesterday, b.yesterday],
      [t.m.week, b.week],
      [t.m.month, b.month],
      [t.m.older, b.older],
    ] as const
  )
    .filter(([, items]) => items.length)
    .map(([label, items]) => ({ label, items }));
}

function RailButton({ icon: Icon, label, shortcut, expanded, active, badge, onClick }: { icon: LucideIcon; label: string; shortcut?: string; expanded: boolean; active?: boolean; badge?: number; onClick?: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={label}
      aria-label={label}
      className={clsx(
        "sidebar-rail-button group flex h-9 items-center gap-2 rounded-row text-footnote text-ink-muted transition-colors hover:text-ink",
        expanded ? "px-2" : "size-9 justify-center",
        active && "bg-surface-raised text-ink",
      )}
    >
      <span className="relative flex shrink-0">
        <Icon size={16} className="transition-transform duration-200 ease-out group-hover:scale-110" />
        {badge ? <span aria-hidden className="absolute -top-0.5 -right-0.5 size-2 rounded-full bg-good ring-2 ring-surface" /> : null}
      </span>
      {expanded && (
        <>
          <span className="truncate">{label}</span>
          {badge ? <span className="ml-auto rounded-full bg-good-bg px-1.5 text-caption font-medium text-good">{badge}</span> : null}
          {shortcut && <span className="ml-auto font-mono text-caption text-ink-muted">{shortcut}</span>}
        </>
      )}
    </button>
  );
}

export function Sidebar({ t, chats, activeId, onSelect, onNew, onDelete, onSearch, onSettings, settingsOpen, onPlugins }: {
  t: T; chats: Chat[]; activeId: string; onSelect: (id: string) => void; onNew: () => void; onDelete: (id: string) => void;
  onSearch: () => void; onSettings: () => void; settingsOpen: boolean; onPlugins: () => void;
}) {
  const [collapsed, setCollapsed] = useState(false);
  const [narrow, setNarrow] = useState(false);
  const [peek, setPeek] = useState(false);
  const [hydrated, setHydrated] = useState(false);

  useEffect(() => {
    setCollapsed(localStorage.getItem(COLLAPSE_KEY) === "1");
    const mq = matchMedia("(max-width: 700px)");
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener("change", on);
    setHydrated(true);
    return () => mq.removeEventListener("change", on);
  }, []);

  const groups = useMemo(() => groupChats(chats.filter((c) => c.title), t), [chats, t]);

  if (!hydrated) return <div className="w-12 shrink-0 min-[701px]:w-64" />;

  const hidden = collapsed && !narrow;
  const rail = narrow;
  const expanded = !rail || peek;
  const toggle = () => {
    setPeek(false);
    if (narrow) return;
    setCollapsed((p) => {
      localStorage.setItem(COLLAPSE_KEY, p ? "0" : "1");
      return !p;
    });
  };
  const peekHandlers = rail
    ? {
        onMouseEnter: () => setPeek(true),
        onMouseLeave: () => setPeek(false),
        onFocusCapture: () => setPeek(true),
        onBlurCapture: (e: React.FocusEvent<HTMLDivElement>) => {
          if (!e.currentTarget.contains(e.relatedTarget)) setPeek(false);
        },
      }
    : {};
  const pick = (id: string) => {
    setPeek(false);
    onSelect(id);
  };

  return (
    <div {...peekHandlers} className={clsx("relative shrink-0 transition-[width] duration-[260ms] ease-[cubic-bezier(0.16,1,0.3,1)]", hidden ? "w-0" : rail ? "w-12" : "w-64")}>
      {hidden && (
        <button
          type="button"
          onClick={toggle}
          title={t.m.expand}
          aria-label={t.m.expand}
          className="fixed top-3 left-3 z-30 flex size-8 items-center justify-center rounded-row text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink"
        >
          <PanelLeftOpen size={16} />
        </button>
      )}
      <aside
        inert={hidden}
        aria-hidden={hidden || undefined}
        className={clsx(
          "absolute inset-y-0 left-0 z-30 flex flex-col overflow-hidden border-r border-border bg-surface transition-[width,box-shadow,transform] duration-[260ms] ease-[cubic-bezier(0.16,1,0.3,1)]",
          expanded ? "w-64" : "w-12",
          hidden && "-translate-x-full",
          rail && peek && "panel-shadow",
        )}
      >
        <div className="flex items-center gap-1 px-2 pt-2.5 pb-1">
          <div className="flex h-8 min-w-0 flex-1 items-center gap-2 overflow-hidden pl-2 text-ink">
            <CorroMark className="size-[18px] shrink-0" />
            {expanded && <CorroWordmark className="truncate text-body" />}
          </div>
          {expanded && !narrow && (
            <button
              type="button"
              onClick={toggle}
              title={t.m.collapse}
              aria-label={t.m.collapse}
              className="flex size-7 shrink-0 items-center justify-center rounded-row text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink"
            >
              <PanelLeftClose size={16} />
            </button>
          )}
        </div>

        <div className="flex flex-col gap-0.5 px-2 py-1.5">
          <RailButton icon={MessageCirclePlus} label={t.newChat} expanded={expanded} onClick={onNew} />
          <RailButton icon={Search} label={t.search} expanded={expanded} onClick={onSearch} />
          <RailButton icon={Puzzle} label={t.plugins} expanded={expanded} onClick={onPlugins} />
        </div>

        {expanded && (
          <div className="scroll-thin flex-1 overflow-y-auto px-2 pb-1">
            {groups.length === 0 ? (
              <p className="px-2 py-2 text-caption leading-relaxed text-ink-muted">{t.historyEmpty}</p>
            ) : (
              groups.map((g) => (
                <div key={g.label} className="mb-1.5">
                  <div className="px-2 pt-2.5 pb-1">
                    <span className="text-caption font-medium text-ink-muted">{g.label}</span>
                  </div>
                  <ul className="space-y-px">
                    {g.items.map((c) => (
                      <li key={c.id} className={clsx("sidebar-session-row group flex h-8 items-center gap-1 rounded-row px-2 transition-colors", c.id === activeId && "is-active")}>
                        <button type="button" onClick={() => pick(c.id)} title={c.title} className="flex min-w-0 flex-1 items-center gap-2 text-left text-footnote text-ink">
                          <MessageCircle size={14} className="shrink-0 text-ink-muted" />
                          <span className="min-w-0 flex-1 truncate">{c.title}</span>
                        </button>
                        <ChatMenu t={t} title={c.title} onDelete={() => onDelete(c.id)} />
                      </li>
                    ))}
                  </ul>
                </div>
              ))
            )}
          </div>
        )}

        <div className={clsx("mt-auto border-t border-hairline p-2", !expanded && "flex flex-col items-center gap-1")}>
          <RailButton icon={Settings} label={t.m.settings} expanded={expanded} active={settingsOpen} onClick={onSettings} />
        </div>
      </aside>
    </div>
  );
}
