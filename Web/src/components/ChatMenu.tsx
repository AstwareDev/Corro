"use client";
import clsx from "clsx";
import { AnimatePresence, motion } from "framer-motion";
import { MoreHorizontal, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { T } from "@/lib/i18n";

const EASE = [0.16, 1, 0.3, 1] as const;

export function ChatMenu({ t, title, onDelete, alwaysVisible }: { t: T; title: string; onDelete: () => void; alwaysVisible?: boolean }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  return (
    <div ref={ref} className="relative shrink-0" onClick={(e) => e.stopPropagation()}>
      <button
        type="button"
        title={t.m.more}
        aria-label={`${t.m.more}: ${title}`}
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className={clsx(
          "flex size-6 items-center justify-center rounded-row text-ink-muted transition-[opacity,color] hover:text-ink focus-visible:opacity-100",
          alwaysVisible ? "opacity-100" : "opacity-0 group-hover:opacity-100",
          open && "text-ink opacity-100",
        )}
      >
        <MoreHorizontal size={14} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: -4 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: -4 }}
            transition={{ duration: 0.14, ease: EASE }}
            className="popover-material absolute right-0 top-full z-[60] mt-1 w-36 origin-top-right overflow-hidden rounded-popover p-1"
          >
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                onDelete();
              }}
              className="flex w-full items-center gap-2 rounded-row px-2 py-1.5 text-left text-footnote text-contradicted transition-colors hover:bg-surface-raised"
            >
              <Trash2 size={13} className="shrink-0" />
              {t.m.del}
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
