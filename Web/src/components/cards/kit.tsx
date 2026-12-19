"use client";
import { ChevronRight, CircleAlert, CircleCheck, Info, TriangleAlert } from "lucide-react";
import { useState, type ReactNode } from "react";
import { cx } from "@/lib/format";

export const TINT = {
  green: { from: "#5fd97c", to: "#22b04a", soft: "rgba(52,199,89,.14)", ink: "#0b6e2c" },
  blue: { from: "#5eb0ff", to: "#0a7aff", soft: "rgba(10,122,255,.12)", ink: "#0a58c2" },
  orange: { from: "#ffbf4d", to: "#ff9500", soft: "rgba(255,149,0,.15)", ink: "#8f4f00" },
  red: { from: "#ff7a70", to: "#ff3b30", soft: "rgba(255,59,48,.12)", ink: "#b3261e" },
  teal: { from: "#62d6e8", to: "#1aa3c4", soft: "rgba(26,163,196,.14)", ink: "#0a6a82" },
  slate: { from: "#9aa5b8", to: "#5f6c84", soft: "rgba(95,108,132,.13)", ink: "#3f4a60" },
  gray: { from: "#b8bcc6", to: "#8b909c", soft: "rgba(120,124,136,.13)", ink: "#4a4f5a" },
} as const;
export type Tint = keyof typeof TINT;

export function Widget({ title, subtitle, trailing, children, footer, className }: {
  title: ReactNode; subtitle?: ReactNode; trailing?: ReactNode; children: ReactNode; footer?: ReactNode; className?: string;
}) {
  return (
    <section className={cx("rise overflow-hidden rounded-[20px] border border-black/[0.07] bg-surface shadow-[0_1px_2px_rgba(0,0,0,.04),0_10px_28px_-14px_rgba(0,0,0,.12)]", className)}>
      <header className="flex items-center gap-3 px-4 pt-4">
        <div className="min-w-0 flex-1">
          <h3 className="truncate text-[17px] leading-6 font-semibold tracking-[-0.015em] text-ink">{title}</h3>
          {subtitle ? <p className="truncate text-[13px] leading-[18px] text-muted">{subtitle}</p> : null}
        </div>
        {trailing ? <div className="shrink-0">{trailing}</div> : null}
      </header>
      <div className="px-4 pt-3 pb-4">{children}</div>
      {footer ? <div className="border-t border-black/[0.06] px-4 py-3">{footer}</div> : null}
    </section>
  );
}

export function Hero({ label, value, sub, aside }: { label?: ReactNode; value: ReactNode; sub?: ReactNode; aside?: ReactNode }) {
  return (
    <div className="flex items-end justify-between gap-3">
      <div className="min-w-0">
        {label ? <p className="text-[13px] leading-[18px] text-muted">{label}</p> : null}
        <p className="num text-[34px] leading-[1.1] font-semibold tracking-[-0.025em] whitespace-nowrap text-ink">{value}</p>
        {sub ? <p className="mt-1 text-[13px] leading-[18px] text-muted">{sub}</p> : null}
      </div>
      {aside ? <div className="shrink-0 pb-1">{aside}</div> : null}
    </div>
  );
}

export function Group({ children, className, flat }: { children: ReactNode; className?: string; flat?: boolean }) {
  return <ul className={cx(flat ? "flat" : "overflow-hidden rounded-[14px] bg-[#f5f6f8]", className)}>{children}</ul>;
}

export function Line({ label, children, strong, className }: { label: ReactNode; children: ReactNode; strong?: boolean; className?: string }) {
  return (
    <div className={cx("flex items-baseline justify-between gap-4 border-b border-black/[0.08] py-2.5 text-[15px] leading-5 last:border-0", strong && "font-semibold", className)}>
      <span className={cx("min-w-0 shrink-0 max-w-[45%]", strong ? "text-ink" : "text-muted")}>{label}</span>
      <span className="num min-w-0 flex-1 text-right text-ink [overflow-wrap:anywhere]">{children}</span>
    </div>
  );
}

export function Row({ lead, title, sub, trailing, trailingSub, href, onClick, chevron, tone, inset, wrap, leadWidth = 40, className }: {
  lead?: ReactNode; title: ReactNode; sub?: ReactNode; trailing?: ReactNode; trailingSub?: ReactNode; href?: string; onClick?: () => void; chevron?: boolean; tone?: "best"; inset?: boolean; wrap?: boolean; leadWidth?: number; className?: string;
}) {
  const body = (
    <>
      {lead ? <span className="shrink-0">{lead}</span> : null}
      <span className="min-w-0 flex-1">
        <span className={cx("block text-[15px] leading-5 font-medium text-ink", wrap ? "[overflow-wrap:anywhere]" : "truncate")}>{title}</span>
        {sub ? <span className="mt-px block text-[13px] leading-[18px] text-muted [overflow-wrap:anywhere]">{sub}</span> : null}
      </span>
      {trailing || trailingSub ? (
        <span className="shrink-0 text-right">
          {trailing ? <span className="num block text-[15px] leading-5 font-semibold text-ink">{trailing}</span> : null}
          {trailingSub ? <span className="num mt-px block text-[13px] leading-[18px] text-muted">{trailingSub}</span> : null}
        </span>
      ) : null}
      {(chevron ?? !!(href || onClick)) ? <ChevronRight size={15} strokeWidth={2.2} className="shrink-0 text-[#b6b9c2]" aria-hidden /> : null}
    </>
  );
  const cls = cx(
    "row-sep relative flex min-h-[52px] w-full gap-3 px-3 py-2.5 text-left", wrap ? "items-start" : "items-center",
    (inset ?? !!lead) ? "row-sep-inset" : "",
    (href || onClick) && "transition-[background-color,transform] duration-150 hover:bg-black/[0.035] active:bg-black/[0.06]",
    tone === "best" && "bg-white/70",
    className,
  );
  const style = { "--sep": `${24 + leadWidth}px` } as React.CSSProperties;
  return (
    <li>
      {href ? (
        <a href={href} target="_blank" rel="noopener noreferrer" className={cls} style={style}>{body}</a>
      ) : onClick ? (
        <button type="button" onClick={onClick} className={cls} style={style}>{body}</button>
      ) : (
        <div className={cls} style={style}>{body}</div>
      )}
    </li>
  );
}

export function Pill({ tint = "gray", dot, children, className }: { tint?: Tint; dot?: boolean; children: ReactNode; className?: string }) {
  const t = TINT[tint];
  return (
    <span style={{ background: t.soft, color: t.ink }} className={cx("inline-flex h-[22px] items-center gap-1.5 rounded-full px-2.5 text-[12px] leading-none font-semibold whitespace-nowrap", className)}>
      {dot ? <span aria-hidden className="size-1.5 rounded-full" style={{ background: t.to }} /> : null}
      {children}
    </span>
  );
}

export const Eyebrow = ({ children, className }: { children: ReactNode; className?: string }) => (
  <h4 className={cx("mb-1.5 px-1 text-[13px] leading-[18px] font-semibold text-muted", className)}>{children}</h4>
);

export function Disclosure({ label, children, defaultOpen = false }: { label: ReactNode; children: ReactNode; defaultOpen?: boolean }) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <div className="mt-3">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        className="-mx-1 flex min-h-9 items-center gap-1 rounded-lg px-1 text-[13px] font-medium text-muted transition-colors hover:text-ink"
      >
        <ChevronRight size={14} strokeWidth={2.4} className={cx("transition-transform duration-200", open && "rotate-90")} />
        {label}
      </button>
      {open ? <div className="mt-1 text-[13px] leading-relaxed text-muted">{children}</div> : null}
    </div>
  );
}

export const Footnote = ({ children }: { children: ReactNode }) => <p className="mt-3 px-1 text-[12px] leading-[17px] text-muted">{children}</p>;

export function Stack({ children }: { children: ReactNode }) {
  return <span className="inline-flex items-center [&>*+*]:-ml-1.5 [&>*]:ring-2 [&>*]:ring-surface">{children}</span>;
}

export function KV({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <li className="row-sep flex min-h-11 items-baseline gap-3 px-3 py-2.5 text-[15px] leading-5">
      <span className="w-[104px] shrink-0 text-muted">{label}</span>
      <span className="num min-w-0 flex-1 text-ink [overflow-wrap:anywhere]">{children}</span>
    </li>
  );
}

export function Signal({ level, children }: { level: "ok" | "warn" | "bad" | "info"; children: ReactNode }) {
  const m = { ok: [CircleCheck, TINT.green.to], warn: [TriangleAlert, TINT.orange.to], bad: [CircleAlert, TINT.red.to], info: [Info, TINT.slate.to] } as const;
  const [Icon, color] = m[level];
  return (
    <li className="row-sep flex items-start gap-2.5 px-3 py-2.5">
      <Icon size={18} strokeWidth={2} style={{ color }} className="mt-px shrink-0" aria-hidden />
      <span className="min-w-0 text-[14px] leading-5 text-ink [overflow-wrap:anywhere]">{children}</span>
    </li>
  );
}
