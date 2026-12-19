import type { ReactNode } from "react";
import { cx } from "@/lib/format";

export function Card({ title, meta, children, className }: { title: string; meta?: ReactNode; icon?: ReactNode ; children: ReactNode; className?: string }) {
  return (
    <section className={cx("rise overflow-hidden rounded-[20px] border border-black/[0.07] bg-surface shadow-[0_1px_2px_rgba(0,0,0,.04),0_10px_28px_-14px_rgba(0,0,0,.12)]", className)}>
      <header className="flex items-center justify-between gap-3 px-4 pt-4 pb-3">
        <h3 className="min-w-0 truncate text-[17px] leading-6 font-semibold tracking-[-0.015em] text-ink">{title}</h3>
        {meta ? <span className="shrink-0 text-[13px] text-muted">{meta}</span> : null}
      </header>
      <div className="px-4 pb-4">{children}</div>
    </section>
  );
}

type Tone = "neutral" | "good" | "warn" | "bad";
const TONES: Record<Tone, string> = {
  neutral: "bg-[rgba(120,124,136,.13)] text-[#4a4f5a]",
  good: "bg-[rgba(52,199,89,.14)] text-[#0b6e2c]",
  warn: "bg-[rgba(255,149,0,.15)] text-[#8f4f00]",
  bad: "bg-[rgba(255,59,48,.12)] text-[#b3261e]",
};

export function Chip({ tone = "neutral", children, className }: { tone?: Tone; children: ReactNode; className?: string }) {
  return <span className={cx("inline-flex min-h-[22px] items-center gap-1 rounded-full px-2.5 py-0.5 text-[12px] font-semibold leading-4", TONES[tone], className)}>{children}</span>;
}

export function Bar({ value, max, strong }: { value: number; max: number; strong?: boolean }) {
  const w = max > 0 ? Math.max(4, Math.round((value / max) * 100)) : 0;
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-soft">
      <div className={cx("h-full rounded-full transition-[width] duration-700", strong ? "bg-ink" : "bg-faint/60")} style={{ width: `${w}%` }} />
    </div>
  );
}

export function Fold({ label, children }: { label: string; children: ReactNode }) {
  return (
    <details className="group mt-3 text-[13px] text-muted">
      <summary className="cursor-pointer select-none list-none font-medium hover:text-ink [&::-webkit-details-marker]:hidden">
        <span className="mr-1 inline-block transition-transform group-open:rotate-90">›</span>
        {label}
      </summary>
      <div className="mt-1.5 leading-relaxed">{children}</div>
    </details>
  );
}

export const Note = ({ children }: { children: ReactNode }) => <p className="mt-3 text-[12px] leading-[17px] text-muted">{children}</p>;
