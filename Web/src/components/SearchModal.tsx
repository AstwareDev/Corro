"use client";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { CornerDownLeft, MessageCircle, MessageCirclePlus, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Chat } from "@/lib/chats";
import type { T } from "@/lib/i18n";
import { ChatMenu } from "./ChatMenu";

const EASE = [0.16, 1, 0.3, 1] as const;

function bucket(ms: number, t: T) {
  const day = (x: number) => {
    const d = new Date(x);
    d.setHours(0, 0, 0, 0);
    return d.getTime();
  };
  const diff = Math.round((day(Date.now()) - day(ms)) / 86_400_000);
  return diff <= 0 ? t.m.today : diff === 1 ? t.m.yesterday : diff <= 7 ? t.m.week : diff <= 30 ? t.m.month : t.m.older;
}

export function SearchModal({ open, onClose, ...rest }: { open: boolean; onClose: () => void; t: T; chats: Chat[]; onSelect: (id: string) => void; onNew: () => void; onDelete: (id: string) => void }) {
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  if (!mounted) return null;
  return createPortal(<AnimatePresence>{open && <Dialog onClose={onClose} {...rest} />}</AnimatePresence>, document.body);
}

function Dialog({ onClose, t, chats, onSelect, onNew, onDelete }: { onClose: () => void; t: T; chats: Chat[]; onSelect: (id: string) => void; onNew: () => void; onDelete: (id: string) => void }) {
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const rows = useRef<Array<HTMLDivElement | null>>([]);

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    input.current?.focus();
    return () => {
      prev?.focus?.();
    };
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return chats
      .filter((c) => c.title && (!q || c.title.toLowerCase().includes(q) || c.messages.some((m) => m.content.toLowerCase().includes(q))))
      .sort((a, b) => b.updatedAt - a.updatedAt);
  }, [chats, query]);

  const total = filtered.length + 1;
  useEffect(() => {
    setSelected((i) => Math.min(i, total - 1));
  }, [total]);
  useEffect(() => {
    rows.current[selected]?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const choose = (i: number) => {
    if (i < filtered.length) onSelect(filtered[i].id);
    else onNew();
    onClose();
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelected((i) => Math.min(i + 1, total - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelected((i) => Math.max(i - 1, 0));
    } else if (e.key === "Enter" && e.target === input.current) {
      e.preventDefault();
      choose(selected);
    }
  };

  const row = (i: number) =>
    clsx("group flex h-10 w-full cursor-pointer items-center gap-2.5 rounded-row px-3 text-left transition-colors", i === selected && "bg-surface-raised");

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
        aria-label={t.m.searchChats}
        onKeyDown={onKeyDown}
        initial={{ opacity: 0, scale: 0.97, y: -6 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        exit={{ opacity: 0, scale: 0.97, y: -6 }}
        transition={{ duration: 0.18, ease: EASE }}
        className="popover-material flex max-h-[min(620px,calc(100dvh-48px))] w-full max-w-[660px] flex-col overflow-hidden rounded-[16px] border border-border"
      >
        <div className="flex items-center gap-3 border-b border-hairline px-5 pt-5 pb-4">
          <Search size={18} className="shrink-0 text-ink-muted" />
          <input
            ref={input}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelected(0);
            }}
            placeholder={t.m.searchChats}
            aria-label={t.m.searchChats}
            className="w-full bg-transparent text-body text-ink outline-none placeholder:text-ink-muted"
          />
          <button type="button" onClick={onClose} aria-label={t.m.close} className="flex size-6 shrink-0 items-center justify-center rounded-row text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink">
            <X size={15} />
          </button>
        </div>

        <div className="scroll-thin max-h-[440px] overflow-y-auto p-2">
          {filtered.length === 0 ? <p className="px-4 py-8 text-center text-body text-ink-muted">{t.m.noConv}</p> : null}
          {filtered.map((c, i) => (
            <div
              key={c.id}
              ref={(n) => {
                rows.current[i] = n;
              }}
              role="option"
              aria-selected={i === selected}
              title={c.title}
              onMouseEnter={() => setSelected(i)}
              onClick={() => choose(i)}
              className={row(i)}
            >
              <MessageCircle size={15} className="shrink-0 text-ink-muted" />
              <span className="min-w-0 flex-1 truncate text-body text-ink">{c.title}</span>
              {i === selected ? (
                <>
                  <ChatMenu t={t} title={c.title} onDelete={() => onDelete(c.id)} alwaysVisible />
                  <CornerDownLeft size={14} className="shrink-0 text-ink-muted" />
                </>
              ) : (
                <span className="shrink-0 text-caption tabular-nums text-ink-muted">{bucket(c.updatedAt, t)}</span>
              )}
            </div>
          ))}

          <div className="mx-3 my-1.5 border-t border-hairline" />
          <div
            ref={(n) => {
              rows.current[filtered.length] = n;
            }}
            role="option"
            aria-selected={selected === filtered.length}
            onMouseEnter={() => setSelected(filtered.length)}
            onClick={() => choose(filtered.length)}
            className={row(filtered.length)}
          >
            <MessageCirclePlus size={15} className="shrink-0 text-ink-muted" />
            <span className="min-w-0 flex-1 truncate text-body text-ink">{t.newChat}</span>
            {selected === filtered.length ? <CornerDownLeft size={14} className="shrink-0 text-ink-muted" /> : null}
          </div>
        </div>
      </motion.div>
    </motion.div>
  );
}
