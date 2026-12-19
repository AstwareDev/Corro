"use client";
import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { MascotInstance, MascotMode } from "@/mascot/corro-mascot";

export type MascotEvent = { kind: "success" | "error" | "answer"; chip?: string | null; at: number } | null;

const SLEEP_AFTER = 60_000;
const POS_KEY = "corro.mascot.x";
const G = 2600;
const EDGE = 4;
const FOOT = 393 / 460;

let sharedFrac: number | null = null;
let fracLoaded = false;
function loadFrac() {
  if (!fracLoaded) {
    fracLoaded = true;
    const v = Number.parseFloat(localStorage.getItem(POS_KEY) ?? "");
    sharedFrac = Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : null;
  }
  return sharedFrac;
}

type Engine = MascotInstance & { pressed: boolean; play(name: string): void; p: Record<string, { v: number }> };

export function Mascot({ busy, event, greet, asking, size = 76, className }: { busy: boolean; event: MascotEvent; greet?: boolean; asking?: boolean; size?: number; className?: string }) {
  const root = useRef<HTMLDivElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const inst = useRef<Engine | null>(null);
  const resting = useRef<MascotMode>("follow");
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const raf = useRef(0);
  const voidTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const free = useRef(false);
  const [chip, setChip] = useState<{ label: string; at: number } | null>(null);
  const [held, setHeld] = useState(false);
  const busyRef = useRef(busy);
  busyRef.current = busy;
  const askingRef = useRef(!!asking);
  askingRef.current = !!asking;

  const H = size * 1.15;
  const feet = H * FOOT;

  const set = (m: MascotMode) => {
    const c = inst.current;
    if (!c || c.mode === m) return;
    if (free.current && m !== "drag") return;
    c.setMode(m);
  };
  const settle = () => set(busyRef.current ? "working" : resting.current);
  const transient = (m: MascotMode, ms: number) => {
    if (timer.current) clearTimeout(timer.current);
    set(m);
    timer.current = setTimeout(settle, ms);
  };

  const placeRest = () => {
    const el = root.current;
    if (!el) return;
    const frac = loadFrac();
    el.style.top = "";
    el.style.bottom = `calc(100% - ${(H - feet).toFixed(1)}px)`;
    el.style.left = frac == null ? "" : `calc((100% - ${size + EDGE * 2}px) * ${frac.toFixed(4)} + ${EDGE}px)`;
    el.style.right = frac == null ? "24px" : "";
    el.style.transform = "";
  };
  const placeFree = (x: number, y: number, rot: number) => {
    const el = root.current;
    if (!el) return;
    el.style.bottom = "";
    el.style.right = "";
    el.style.left = `${x.toFixed(1)}px`;
    el.style.top = `${y.toFixed(1)}px`;
    el.style.transform = `rotate(${rot.toFixed(1)}deg)`;
  };
  useLayoutEffect(() => {
    if (!free.current) placeRest();
  });

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    const el = root.current;
    const bar = el?.parentElement;
    if (!el || !bar) return;
    cancelAnimationFrame(raf.current);
    const start = { x: e.clientX, y: e.clientY };
    const box = el.getBoundingClientRect();
    const grab = { x: e.clientX - box.left, y: e.clientY - box.top };
    let dragging = false;
    let x = 0, y = 0, rot = 0;
    const trail: { x: number; y: number; t: number }[] = [];

    const move = (ev: PointerEvent) => {
      if (!dragging) {
        if (Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 5) return;
        dragging = true;
        free.current = true;
        setHeld(true);
        const c = inst.current;
        if (c) {
          c.pressed = false;
          if (timer.current) clearTimeout(timer.current);
          set("drag");
        }
      }
      const b = bar.getBoundingClientRect();
      x = ev.clientX - grab.x - b.left;
      y = ev.clientY - grab.y - b.top;
      const now = performance.now();
      trail.push({ x: ev.clientX, y: ev.clientY, t: now });
      while (trail.length > 2 && now - trail[0].t > 90) trail.shift();
      const vx = trail.length > 1 ? ((ev.clientX - trail[0].x) / Math.max(now - trail[0].t, 1)) * 1000 : 0;
      rot += (Math.max(-28, Math.min(28, -vx * 0.03)) - rot) * 0.25;
      placeFree(x, y, rot);
    };

    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      if (!dragging) return;
      setHeld(false);
      const now = performance.now();
      const fresh = trail.filter((p) => now - p.t <= 100);
      const a = fresh[0], z = fresh.at(-1);
      const dt = a && z ? Math.max(z.t - a.t, 16) / 1000 : 1;
      let vx = a && z ? ((z.x - a.x) / dt) * 0.7 : 0;
      let vy = a && z ? ((z.y - a.y) / dt) * 0.7 : 0;
      vx = Math.max(-1600, Math.min(1600, vx));
      vy = Math.max(-1300, Math.min(1600, vy));
      fall(bar, x, y, vx, vy, rot);
    };

    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  };

  const saveFrac = (x: number, bar: HTMLElement) => {
    const hi = bar.clientWidth - size - EDGE;
    const cx = Math.min(hi, Math.max(EDGE, x));
    const frac = hi > EDGE ? (cx - EDGE) / (hi - EDGE) : 0.5;
    sharedFrac = frac;
    try { localStorage.setItem(POS_KEY, frac.toFixed(4)); } catch {}
  };

  const teleportBack = (bar: HTMLElement, x: number) => {
    const el = root.current;
    if (el) el.style.visibility = "hidden";
    voidTimer.current = setTimeout(() => {
      voidTimer.current = null;
      saveFrac(x, bar);
      free.current = false;
      placeRest();
      if (el) el.style.visibility = "";
      transient("teleport", 2500);
    }, 700);
  };

  const fall = (bar: HTMLElement, x: number, y: number, vx: number, vy: number, rot: number) => {
    const land = -feet;
    const hi = () => bar.clientWidth - size - EDGE;
    const overBar = () => x + size / 2 >= 0 && x + size / 2 <= bar.clientWidth;
    if (y > land && overBar() && y + feet <= bar.clientHeight) vy = Math.min(vy, -Math.sqrt(2 * G * (y - land + 40)));
    let bounces = 0;
    let last = performance.now();

    const tick = (dt: number): boolean => {
      const prevY = y;
      vy += G * dt;
      vx *= Math.max(0, 1 - 0.9 * dt);
      x += vx * dt;
      y += vy * dt;
      const b = bar.getBoundingClientRect();
      const left = -b.left, right = window.innerWidth - b.left - size, ceil = -b.top;
      if (x < left) { x = left; vx = Math.abs(vx) * 0.5; }
      if (x > right) { x = right; vx = -Math.abs(vx) * 0.5; }
      if (y < ceil && vy < 0) { y = ceil; vy = -vy * 0.3; }
      rot += (vx * 0.012 - rot) * Math.min(1, dt * 8);
      const reached = vy > 0 && y >= land && prevY < land;
      if (reached && overBar()) {
        y = land;
        const c = inst.current;
        if (c) { c.p.sy.v = 0.72; c.p.sx.v = 1.22; }
        if (vy > 380 && bounces < 3) {
          vy = -vy * 0.34;
          vx *= 0.6;
          bounces++;
        } else {
          x = Math.min(hi(), Math.max(EDGE, x));
          saveFrac(x, bar);
          free.current = false;
          placeRest();
          if (busyRef.current) settle();
          else transient("idle", 1200);
          return true;
        }
      }
      if (y > window.innerHeight - b.top + 40) {
        teleportBack(bar, x);
        return true;
      }
      return false;
    };
    const step = (now: number) => {
      let left = Math.min(0.25, (now - last) / 1000);
      last = now;
      while (left > 0) {
        const h = Math.min(1 / 120, left);
        left -= h;
        if (tick(h)) return;
      }
      placeFree(x, y, rot);
      raf.current = requestAnimationFrame(step);
    };
    raf.current = requestAnimationFrame(step);
  };

  useEffect(() => {
    let dead = false;
    import("@/mascot/corro-mascot.js").then(() => {
      if (dead || !host.current || !window.Corro) return;
      const first: MascotMode = busyRef.current ? "working" : askingRef.current ? "confused" : greet ? "wave" : "follow";
      if (askingRef.current) resting.current = "confused";
      inst.current = window.Corro.create(host.current, { mode: first, chip: null }) as Engine;
      if (first === "wave") transient("wave", 3200);
    });
    return () => {
      dead = true;
      cancelAnimationFrame(raf.current);
      if (timer.current) clearTimeout(timer.current);
      if (voidTimer.current) clearTimeout(voidTimer.current);
      inst.current?.destroy();
      inst.current = null;
      host.current?.classList.remove("corro", "is-interactive");
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    resting.current = asking ? "confused" : "follow";
    if (timer.current) clearTimeout(timer.current);
    const m = inst.current?.mode;
    if (asking && !busyRef.current) set("confused");
    else if (!asking && m === "confused" && !busyRef.current) set("follow");
  }, [asking]);

  useEffect(() => {
    if (busy) {
      if (timer.current) clearTimeout(timer.current);
      set("working");
    } else if (inst.current?.mode === "working") set(resting.current);
  }, [busy]);

  useEffect(() => {
    const c = inst.current;
    if (!event || !c) return;
    if (event.kind === "success") {
      c.setChip(null);
      if (event.chip) {
        const at = event.at;
        setChip({ label: event.chip, at });
        setTimeout(() => setChip((x) => (x?.at === at ? null : x)), 3200);
      }
      transient("success", 3800);
    } else if (event.kind === "error") transient("confused", 4500);
  }, [event]);

  useEffect(() => {
    let last = Date.now();
    const wake = () => {
      last = Date.now();
      if (inst.current?.mode === "sleep") set(resting.current);
    };
    const id = setInterval(() => {
      if (!busyRef.current && Date.now() - last > SLEEP_AFTER && inst.current?.mode === resting.current) set("sleep");
    }, 5000);
    window.addEventListener("pointermove", wake, { passive: true });
    window.addEventListener("keydown", wake);
    return () => {
      clearInterval(id);
      window.removeEventListener("pointermove", wake);
      window.removeEventListener("keydown", wake);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div
      ref={root}
      onPointerDown={onPointerDown}
      style={{ width: size, position: "absolute", touchAction: "none", cursor: held ? "grabbing" : "grab" }}
      className={className}
    >
      <div ref={host} />
      <AnimatePresence>
        {chip && (
          <motion.span
            key={chip.at}
            initial={{ opacity: 0, y: 8, scale: 0.8 }}
            animate={{ opacity: 1, y: -6, scale: 1 }}
            exit={{ opacity: 0, y: -18 }}
            transition={{ type: "spring", stiffness: 420, damping: 22 }}
            className="pointer-events-none absolute -top-3 left-1/2 -translate-x-1/2 rounded-full bg-ink px-2.5 py-1 text-footnote font-semibold whitespace-nowrap text-surface tabular-nums shadow-md"
          >
            {chip.label}
          </motion.span>
        )}
      </AnimatePresence>
    </div>
  );
}
