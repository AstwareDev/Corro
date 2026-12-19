"use client";
import { Check, ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { CAL_TRIPS } from "@/lib/calibration-trips";

const KEY = "corro.cal.done";

export default function Calibrate() {
  const [done, setDone] = useState<number[]>([]);
  useEffect(() => {
    try {
      setDone(JSON.parse(localStorage.getItem(KEY) ?? "[]"));
    } catch {
    }
  }, []);
  const toggle = (n: number) =>
    setDone((d) => {
      const next = d.includes(n) ? d.filter((x) => x !== n) : [...d, n];
      try {
        localStorage.setItem(KEY, JSON.stringify(next));
      } catch {}
      return next;
    });

  return (
    <main className="h-full overflow-y-auto bg-surface px-4 pt-6 pb-16 text-ink">
      <div className="mx-auto max-w-[520px]">
        <h1 className="text-[22px] font-semibold tracking-tight">Taxi price test</h1>
        <p className="mt-1 text-[14px] text-ink-muted">{done.length} of {CAL_TRIPS.length} done</p>
        <ol className="mt-4 space-y-1.5 rounded-2xl bg-soft p-4 text-[13.5px] leading-relaxed text-ink-muted">
          <li><b className="text-ink">1.</b> Tap a trip below. Yandex Go opens with the route already filled in.</li>
          <li><b className="text-ink">2.</b> Wait until the list of classes with prices shows. Don&apos;t order anything.</li>
          <li><b className="text-ink">3.</b> Take a screenshot with <b className="text-ink">all classes visible</b> and the phone clock at the top.</li>
          <li><b className="text-ink">4.</b> Send the screenshots to Claude, in order. Tick the trip here.</li>
        </ol>
        <p className="mt-3 text-[12.5px] text-ink-muted">Do trips 2, 5 and 8 again at another time of day (morning, evening, after rain) if you can: prices move with demand.</p>

        <ul className="mt-5 space-y-3">
          {CAL_TRIPS.map((t) => {
            const ok = done.includes(t.n);
            return (
              <li key={t.n} className={`rounded-2xl border p-4 ${ok ? "border-border bg-soft/60" : "border-border bg-surface"}`}>
                <div className="flex items-start gap-3">
                  <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-ink text-[13px] font-semibold text-surface">{t.n}</span>
                  <div className="min-w-0 flex-1">
                    <p className="text-[15px] font-medium leading-snug">{t.from.name} <span className="text-ink-faint">→</span> {t.to.name}</p>
                    <p className="mt-0.5 text-[12.5px] text-ink-muted">{t.why}</p>
                  </div>
                  <button type="button" onClick={() => toggle(t.n)} aria-pressed={ok} aria-label={`Trip ${t.n} done`} className={`flex size-7 shrink-0 items-center justify-center rounded-md border ${ok ? "border-ink bg-ink text-surface" : "border-border-strong"}`}>
                    {ok ? <Check size={15} strokeWidth={3} /> : null}
                  </button>
                </div>
                <a href={t.link} className="mt-3 flex h-11 w-full items-center justify-center gap-2 rounded-xl bg-[#FFD60A] text-[14.5px] font-semibold text-black active:brightness-95">
                  Open in Yandex Go
                  <ExternalLink size={15} />
                </a>
              </li>
            );
          })}
        </ul>
      </div>
    </main>
  );
}
