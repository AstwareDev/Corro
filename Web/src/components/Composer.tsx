"use client";
import clsx from "clsx";
import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import { ArrowUp, Check, ChevronDown, ChevronRight, Gauge, ImagePlus, Info, Loader2, Square, Telescope, X } from "lucide-react";
import { createPortal } from "react-dom";
import { BoltIcon } from "./BoltIcon";
import { useEffect, useRef, useState } from "react";
import { type Effort, type RunOpts, type Speed } from "@/lib/api";
import type { T } from "@/lib/i18n";
import { isPhoto, MAX_PHOTOS, toPhoto, type Photo } from "@/lib/attach";
import { MdEditor } from "./MdEditor";

const EASE = [0.16, 1, 0.3, 1] as const;
const EFFORTS: Effort[] = ["off", "low", "high", "max"];

export function Composer({ t, busy, opts, onOpts, speeds, onSend, onStop, autoFocus, placement = "top", tall, asking, ghost }: {
  asking?: boolean; ghost?: string[]; t: T; busy: boolean; opts: RunOpts; onOpts: (o: RunOpts) => void; speeds: Speed[];
  onSend: (text: string, photos: Photo[]) => void; onStop: () => void; autoFocus?: boolean; placement?: "top" | "bottom"; tall?: boolean;
}) {
  const [text, setText] = useState("");
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [reading, setReading] = useState(0);
  const [note, setNote] = useState("");
  const [drag, setDrag] = useState(false);
  const pick = useRef<HTMLInputElement>(null);
  const empty = !text.trim() && !photos.length;
  const submit = () => {
    if (empty || busy || reading) return;
    onSend(text.trim(), photos);
    setText("");
    setPhotos([]);
  };

  const flash = (m: string) => {
    setNote(m);
    setTimeout(() => setNote((n) => (n === m ? "" : n)), 4000);
  };
  const photosLeft = useRef(MAX_PHOTOS);
  useEffect(() => {
    photosLeft.current = MAX_PHOTOS - photos.length - reading;
  });
  const addFiles = (files: File[]) => {
    const imgs = files.filter(isPhoto);
    if (!imgs.length) return;
    const take = imgs.slice(0, Math.max(0, photosLeft.current));
    if (take.length < imgs.length) flash(t.s.attachMax);
    if (!take.length) return;
    setReading((n) => n + take.length);
    for (const f of take) {
      toPhoto(f)
        .then((p) => setPhotos((ps) => (ps.length < MAX_PHOTOS ? [...ps, p] : ps)))
        .catch(() => flash(t.s.attachFail))
        .finally(() => setReading((n) => n - 1));
    }
  };

  return (
    <div
      onDragOver={(e) => {
        if ([...e.dataTransfer.types].includes("Files")) {
          e.preventDefault();
          setDrag(true);
        }
      }}
      onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && setDrag(false)}
      onDrop={(e) => {
        setDrag(false);
        if (e.dataTransfer.files.length) {
          e.preventDefault();
          addFiles([...e.dataTransfer.files]);
        }
      }}
      className={clsx("corro-composer relative rounded-[24px] border bg-surface px-4 pb-2.5 transition-colors", drag ? "border-toggle ring-2 ring-toggle/25" : "border-border", tall ? "pt-4" : "pt-3.5")}
    >
      {drag ? <p aria-hidden className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center rounded-[24px] bg-surface/85 text-footnote font-medium text-ink">{t.s.dropHere}</p> : null}
      <AnimatePresence>
        {busy && (
          <motion.div key="ring" aria-hidden initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.35 }} className="pointer-events-none absolute inset-0">
            <span className="corro-thinking-glow" />
            <span className="corro-thinking-ring" />
          </motion.div>
        )}
      </AnimatePresence>

      {photos.length || reading ? (
        <div className="mb-2 flex flex-wrap gap-2">
          {photos.map((p) => (
            <div key={p.id} className="group relative size-14 shrink-0">
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={p.thumb} alt="" className="size-14 rounded-[10px] border border-border object-cover" />
              <button
                type="button"
                onClick={() => setPhotos((ps) => ps.filter((x) => x.id !== p.id))}
                aria-label={t.s.removePhoto}
                title={t.s.removePhoto}
                className="absolute -top-1.5 -right-1.5 flex size-[18px] items-center justify-center rounded-full bg-ink text-surface shadow-sm transition-transform hover:scale-110"
              >
                <X size={11} strokeWidth={3} />
              </button>
            </div>
          ))}
          {Array.from({ length: reading }, (_, i) => (
            <div key={`r${i}`} className="flex size-14 shrink-0 items-center justify-center rounded-[10px] border border-border bg-surface-raised text-ink-muted"><Loader2 size={16} className="animate-spin" /></div>
          ))}
        </div>
      ) : null}

      <MdEditor
        onFiles={addFiles}
        value={text}
        onChange={setText}
        onSubmit={submit}
        placeholder={asking ? t.s.answerPh : t.placeholder}
        label={asking ? t.s.answerPh : t.placeholder}
        autoFocus={autoFocus}
        ghost={busy || photos.length ? undefined : ghost}
        className={tall ? "min-h-[84px] text-[15px]" : "min-h-[44px] text-body"}
      />

      {note ? <p role="status" className="mt-1 px-1 text-caption text-bad">{note}</p> : null}

      <div className="mt-2 flex items-center justify-between">
        <div className="flex items-center gap-1">
        <input ref={pick} type="file" accept="image/*" multiple hidden onChange={(e) => { addFiles([...(e.target.files ?? [])]); e.target.value = ""; }} />
        <button
          type="button"
          onClick={() => pick.current?.click()}
          disabled={photos.length + reading >= MAX_PHOTOS}
          aria-label={t.s.attach}
          title={`${t.s.attach}: ${t.s.attachHint}`}
          className="flex size-8 items-center justify-center rounded-full text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink disabled:opacity-40 disabled:hover:bg-transparent"
        >
          <ImagePlus size={16} />
        </button>
        <button
          type="button"
          aria-pressed={opts.research}
          onClick={() => onOpts({ ...opts, research: !opts.research })}
          title={t.m.researchHint}
          className={clsx(
            "flex h-8 items-center gap-1.5 rounded-full border px-2.5 text-footnote transition-colors",
            opts.research ? "bg-toggle/12 font-medium text-[#1766c9] ring-1 ring-toggle/45 hover:bg-toggle/20" : "border-transparent text-ink-muted hover:bg-surface-raised hover:text-ink",
          )}
        >
          <Telescope size={15} />
          {t.m.research}
        </button>
        </div>

        <div className="flex items-center gap-1.5">
          <ModelMenu t={t} opts={opts} onOpts={onOpts} speeds={speeds} placement={placement} />
          <motion.button
            type="button"
            onClick={busy ? onStop : submit}
            disabled={!busy && empty}
            aria-label={busy ? t.stop : t.send}
            whileTap={{ scale: 0.92 }}
            animate={{ backgroundColor: busy || !empty ? "var(--corro-accent)" : "var(--corro-surface-raised)" }}
            transition={{ duration: 0.2, ease: EASE }}
            className={clsx("relative flex size-8 shrink-0 items-center justify-center rounded-full", busy || !empty ? "text-surface" : "text-ink-muted")}
          >
            <AnimatePresence mode="popLayout" initial={false}>
              {busy ? (
                <motion.span key="stop" initial={{ opacity: 0, scale: 0.4, rotate: -90 }} animate={{ opacity: 1, scale: 1, rotate: 0 }} exit={{ opacity: 0, scale: 0.4, rotate: 90 }} transition={{ duration: 0.22, ease: EASE }} className="absolute inset-0 flex items-center justify-center">
                  <Square size={12} fill="currentColor" />
                </motion.span>
              ) : (
                <motion.span key="send" initial={{ opacity: 0, scale: 0.4, rotate: 90 }} animate={{ opacity: 1, scale: 1, rotate: 0 }} exit={{ opacity: 0, scale: 0.4, rotate: -90 }} transition={{ duration: 0.22, ease: EASE }} className="absolute inset-0 flex items-center justify-center">
                  <ArrowUp size={15} />
                </motion.span>
              )}
            </AnimatePresence>
          </motion.button>
        </div>
      </div>
    </div>
  );
}

type Panel = "speed" | "thinking";

function ModelMenu({ t, opts, onOpts, speeds, placement }: { t: T; opts: RunOpts; onOpts: (o: RunOpts) => void; speeds: Speed[]; placement: "top" | "bottom" }) {
  const m = t.m;
  const above = placement === "top";
  const [open, setOpen] = useState(false);
  const [panel, setPanel] = useState<Panel | null>(null);
  const [stacked, setStacked] = useState(false);
  const [shift, setShift] = useState(0);
  const [infoOpen, setInfoOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const mq = matchMedia("(max-width: 639px)");
    const on = () => setStacked(mq.matches);
    on();
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) close();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  function close() {
    setOpen(false);
    setPanel(null);
  }
  function toggle() {
    if (open) return close();
    if (ref.current && !stacked) setShift(Math.max(0, Math.max(EFFORT_W, SPEED_W) + 14 - (innerWidth - ref.current.getBoundingClientRect().right)));
    setOpen(true);
  }

  const speedLabel = opts.speed === "ultrafast" ? m.ultrafast : m.standard;
  const rows: { key: Panel; title: string; value: string }[] = [
    { key: "speed", title: m.speed, value: speedLabel },
    { key: "thinking", title: m.thinking, value: m[opts.effort] },
  ];

  return (
    <div className="relative" ref={ref}>
      <button
        type="button"
        onClick={toggle}
        aria-expanded={open}
        aria-haspopup="menu"
        className="flex items-center gap-1.5 rounded-full px-2 py-1 text-footnote font-medium transition-colors hover:bg-surface-raised"
      >
        <span className="text-ink">{speedLabel}</span>
        {opts.effort !== "off" && <span className="text-ink-muted">{m[opts.effort]}</span>}
        <ChevronDown size={13} className={clsx("text-ink-muted transition-transform", open && "rotate-180")} />
      </button>

      <SpeedInfoPopup open={infoOpen} onClose={() => setInfoOpen(false)} m={m} />

      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: above ? 6 : -6, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: above ? 6 : -6, scale: 0.98 }}
            transition={{ duration: 0.16, ease: EASE }}
            style={{ right: shift }}
            className={clsx("popover-material absolute z-30 w-56 rounded-popover p-1.5", above ? "bottom-full mb-2 origin-bottom-right" : "top-full mt-2 origin-top-right")}
          >
            {rows.map((r) => (
              <button
                key={r.key}
                type="button"
                onMouseEnter={() => !stacked && setPanel(r.key)}
                onFocus={() => setPanel(r.key)}
                onClick={() => setPanel(stacked && panel === r.key ? null : r.key)}
                className={clsx("flex w-full items-center gap-2 rounded-row px-2.5 py-2 text-left transition-colors", panel === r.key ? "bg-surface-raised" : "hover:bg-surface-raised")}
              >
                <span className="flex-1 text-footnote text-ink">{r.title}</span>
                <span className={clsx("text-footnote", "text-ink-muted")}>{r.value}</span>
                <ChevronRight size={13} className="text-ink-muted" />
              </button>
            ))}

            <div className="my-1 border-t border-border" />
            <ToggleRow label={m.research} icon={<Telescope size={13} className="shrink-0 text-ink-muted" />} on={opts.research} onChange={(v) => onOpts({ ...opts, research: v })} />

            <AnimatePresence mode="popLayout" initial={false}>
              {panel === "speed" && (
                <Submenu key="speed" stacked={stacked} side="right" width={SPEED_W}>
                  <div className="flex items-center justify-between px-2.5 pt-1 pb-1">
                    <p className="text-caption font-medium text-ink-muted">{m.speed}</p>
                    <button
                      type="button"
                      onClick={() => {
                        setInfoOpen(true);
                        close();
                      }}
                      aria-haspopup="dialog"
                      aria-label={m.speedInfo}
                      title={m.speedInfo}
                      className="grid size-5 place-items-center rounded-full text-ink-muted transition-colors hover:bg-surface-raised hover:text-ink"
                    >
                      <Info size={14} />
                    </button>
                  </div>
                  {(["standard", "ultrafast"] as Speed[]).map((s) => {
                    const off = !speeds.includes(s);
                    return (
                      <Option
                        key={s}
                        icon={s === "ultrafast" ? <BoltIcon size={15} className="shrink-0 text-ink-muted" /> : <Gauge size={15} className="shrink-0 text-ink-muted" />}
                        label={s === "ultrafast" ? m.ultrafast : m.standard}
                        hint={off ? m.unavailable : undefined}
                        selected={opts.speed === s}
                        disabled={off}
                        onClick={() => {
                          onOpts({ ...opts, speed: s });
                          close();
                        }}
                      />
                    );
                  })}
                </Submenu>
              )}
              {panel === "thinking" && (
                <Submenu key="thinking" stacked={stacked} side="right" width={EFFORT_W}>
                  <EffortSlider
                    label={m.thinking}
                    value={opts.effort}
                    names={{ off: m.off, low: m.low, high: m.high, max: m.max }}
                    onChange={(e) => onOpts({ ...opts, effort: e })}
                  />
                </Submenu>
              )}
            </AnimatePresence>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function SpeedInfoPopup({ open, onClose, m }: { open: boolean; onClose: () => void; m: T["m"] }) {
  const calm = useReducedMotion();
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const f = requestAnimationFrame(() => panel.current?.focus());
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", onKey);
    return () => {
      cancelAnimationFrame(f);
      document.removeEventListener("keydown", onKey);
    };
  }, [open, onClose]);
  if (typeof document === "undefined") return null;
  const rows: { label: string; a: string; b: string }[] = [
    { label: m.speedRowSpeed, a: m.speedTimeStandard, b: m.speedTimeUltra },
    { label: m.speedRowAccuracy, a: m.speedAccStandard, b: m.speedAccUltra },
    { label: m.speedRowVersion, a: m.speedVerStandard, b: m.speedVerUltra },
    { label: m.speedRowHost, a: "NVIDIA NIM", b: "Modal" },
  ];
  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.16 }}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 p-4 backdrop-blur-[4px]"
          onMouseDown={(e) => e.target === e.currentTarget && onClose()}
        >
          <motion.div
            ref={panel}
            tabIndex={-1}
            style={{ outline: "none" }}
            role="dialog"
            aria-modal="true"
            aria-labelledby="speed-info-title"
            initial={calm ? { opacity: 0 } : { opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={calm ? { opacity: 0 } : { opacity: 0, scale: 0.96, y: 10 }}
            transition={{ duration: 0.22, ease: EASE }}
            className="modal-material w-full max-w-[460px] rounded-[20px] outline-none px-5 pt-5 pb-5 sm:px-6 sm:pt-6 sm:pb-6"
          >
            <div className="flex items-start justify-between gap-4">
              <div>
                <h2 id="speed-info-title" className="text-[19px] leading-tight font-semibold tracking-[-0.015em]">{m.speed}</h2>
                <p className="mt-1 text-[14px] text-ink-muted">{m.speedSub}</p>
              </div>
              <button type="button" onClick={onClose} aria-label={m.close} className="-mt-1 -mr-1 grid size-9 shrink-0 place-items-center rounded-full bg-surface-raised text-ink-muted transition-colors hover:bg-surface-sunken hover:text-ink">
                <X size={17} />
              </button>
            </div>

            <div className="relative mt-5 grid grid-cols-[76px_1fr_1fr] sm:grid-cols-[92px_1fr_1fr]">
              <div aria-hidden className="pointer-events-none absolute inset-y-[-4px] right-[-6px] w-[calc((100%-76px)/2+6px)] rounded-2xl bg-toggle/10 sm:w-[calc((100%-92px)/2+6px)]" />
              <div />
              <div className="relative flex items-center gap-2 py-2 pl-1">
                <Gauge size={18} className="shrink-0 text-ink-muted" />
                <span className="text-[15px] font-semibold">{m.standard}</span>
              </div>
              <div className="relative flex items-center gap-2 py-2 pl-3">
                <BoltIcon size={18} filled className="shrink-0 text-[#1766c9]" />
                <span className="text-[15px] font-semibold">{m.ultrafast}</span>
              </div>
              {rows.map((r) => (
                <div key={r.label} className="contents">
                  <div className="relative flex items-center border-t border-border py-3 pr-2 text-[13px] text-ink-muted">{r.label}</div>
                  <div className="relative flex items-center border-t border-border py-3 pl-1 text-[15px] font-medium">{r.a}</div>
                  <div className="relative flex items-center border-t border-toggle/20 py-3 pl-3 text-[15px] font-medium">{r.b}</div>
                </div>
              ))}
            </div>

            <p className="mt-4 text-[13px] leading-relaxed text-ink-muted">{m.speedFoot}</p>

            <button type="button" onClick={onClose} className="mt-4 h-10 w-full rounded-row bg-ink text-footnote font-medium text-surface transition-opacity hover:opacity-90">
              {m.close}
            </button>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

const THUMB = 24;
const TRACK = 18;
const EFFORT_W = 168;
const SPEED_W = 236;
const BLUE = "var(--corro-toggle)";
const MAX_COLOR = "#ff8a1f";

function EffortSlider({ label, value, names, onChange }: { label: string; value: Effort; names: Record<Effort, string>; onChange: (e: Effort) => void }) {
  const track = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);
  const last = EFFORTS.length - 1;
  const index = EFFORTS.indexOf(value);
  const at = (i: number) => `calc(${THUMB / 2}px + (100% - ${THUMB}px) * ${i / last})`;

  const pick = (clientX: number) => {
    const r = track.current?.getBoundingClientRect();
    if (!r) return;
    const ratio = Math.min(1, Math.max(0, (clientX - r.left - THUMB / 2) / (r.width - THUMB)));
    const next = EFFORTS[Math.round(ratio * last)];
    if (next !== value) onChange(next);
  };
  const step = (d: number) => onChange(EFFORTS[Math.min(last, Math.max(0, index + d))]);

  return (
    <div className="px-1.5 pt-1.5 pb-1">
      <div className="flex justify-center">
        <span style={{ color: value === "max" ? MAX_COLOR : undefined }} className="relative inline-flex h-6 min-w-[56px] items-center justify-center overflow-hidden rounded-[8px] bg-surface-raised px-2.5 text-[13px] font-medium transition-colors duration-200">
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.span key={value} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.14, ease: EASE }}>
              {names[value]}
            </motion.span>
          </AnimatePresence>
        </span>
      </div>

      <div
        ref={track}
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={last}
        aria-valuenow={index}
        aria-valuetext={names[value]}
        onPointerDown={(e) => {
          dragging.current = true;
          e.currentTarget.setPointerCapture(e.pointerId);
          pick(e.clientX);
        }}
        onPointerMove={(e) => dragging.current && pick(e.clientX)}
        onPointerUp={() => (dragging.current = false)}
        onPointerCancel={() => (dragging.current = false)}
        onKeyDown={(e) => {
          const d = e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : 0;
          if (d) {
            e.preventDefault();
            step(d);
          } else if (e.key === "Home" || e.key === "End") {
            e.preventDefault();
            onChange(EFFORTS[e.key === "Home" ? 0 : last]);
          }
        }}
        className="group relative mt-2.5 cursor-pointer touch-none outline-none select-none"
        style={{ height: THUMB }}
      >
        <div className="absolute inset-x-0 top-1/2 -translate-y-1/2 overflow-hidden rounded-full bg-[#e5e5ea]" style={{ height: TRACK }}>
          <div className="absolute inset-y-0 left-0 transition-[width,background-color] duration-200 ease-out" style={{ width: at(index), backgroundColor: value === "max" ? MAX_COLOR : BLUE }} />
        </div>
        {EFFORTS.map((e, i) => (
          <span
            key={e}
            aria-hidden
            className={clsx("absolute top-1/2 size-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full", i < index ? "bg-white/70" : "bg-[#b4b6bb]")}
            style={{ left: at(i) }}
          />
        ))}
        <span
          aria-hidden
          className="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white transition-[left] duration-150 ease-out group-focus-visible:ring-2 group-focus-visible:ring-ink/20"
          style={{ left: at(index), width: THUMB, height: THUMB, boxShadow: "0 1px 3px rgba(0,0,0,0.22), 0 0 0 0.5px rgba(0,0,0,0.06)" }}
        />
      </div>
    </div>
  );
}

function Submenu({ title, stacked, side = "left", width = 256, children }: { title?: string; stacked: boolean; side?: "left" | "right"; width?: number; children: React.ReactNode }) {
  const dx = side === "right" ? -6 : 6;
  return (
    <motion.div
      layout
      initial={stacked ? { opacity: 0, scale: 0.97, y: -4 } : { opacity: 0, scale: 0.97, x: dx }}
      animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
      exit={stacked ? { opacity: 0, scale: 0.97, y: -4 } : { opacity: 0, scale: 0.97, x: dx }}
      transition={{ duration: 0.16, ease: EASE, layout: { duration: 0.2, ease: EASE } }}
      style={stacked ? undefined : { width }}
      className={clsx(
        "popover-material absolute z-10 overflow-hidden rounded-popover p-1.5",
        stacked ? "top-full right-0 left-0 mt-1.5 w-auto origin-top" : side === "right" ? "top-0 left-full ml-1.5 origin-left" : "top-0 right-full mr-1.5 origin-right",
      )}
    >
      {title && <p className="px-2.5 pt-1 pb-1 text-caption font-medium text-ink-muted">{title}</p>}
      {children}
    </motion.div>
  );
}

function Option({ onClick, selected, disabled, icon, label, hint, badge, warn }: {
  onClick: () => void; selected: boolean; disabled?: boolean; icon?: React.ReactNode; label: string; hint?: string; badge?: string; warn?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={clsx("flex w-full items-center gap-2.5 rounded-row px-2.5 py-2 text-left transition-colors", disabled ? "cursor-not-allowed opacity-40" : "hover:bg-surface-raised")}
    >
      {icon}
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5">
          <span className="block text-footnote text-ink">{label}</span>
          {badge && (
            <span className={clsx("rounded-full px-1.5 py-px text-[11px] font-medium tabular-nums", warn ? "bg-partial/10 text-partial" : "bg-surface-raised text-ink-muted")}>{badge}</span>
          )}
        </span>
        {hint && <span className={clsx("mt-0.5 block text-caption leading-snug", warn ? "text-partial" : "text-ink-muted")}>{hint}</span>}
      </span>
      {selected && <Check size={14} className="shrink-0 text-ink" />}
    </button>
  );
}

export function Toggle({ on }: { on: boolean }) {
  return (
    <span className="relative h-[18px] w-8 shrink-0 rounded-full transition-colors duration-150" style={{ backgroundColor: on ? "var(--corro-toggle)" : "#d6d8db" }}>
      <motion.span
        layout
        transition={{ type: "spring", stiffness: 500, damping: 32 }}
        className="absolute top-0.5 size-[14px] rounded-full bg-white shadow-[0_1px_2px_rgba(0,0,0,0.25)]"
        style={{ left: on ? "calc(100% - 16px)" : 2 }}
      />
    </span>
  );
}

function ToggleRow({ label, icon, on, onChange }: { label: string; icon?: React.ReactNode; on: boolean; onChange: (v: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      onClick={() => onChange(!on)}
      className="flex w-full items-center gap-2 rounded-row px-2.5 py-2 text-left transition-colors hover:bg-surface-raised"
    >
      {icon}
      <span className="flex-1 text-footnote text-ink">{label}</span>
      <Toggle on={on} />
    </button>
  );
}
