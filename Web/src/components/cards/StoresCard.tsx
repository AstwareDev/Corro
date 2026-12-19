/* eslint-disable @typescript-eslint/no-explicit-any */
import { num } from "@/lib/format";
import type { T } from "@/lib/i18n";
import { Disclosure, Widget } from "./kit";
import { Logo, storeLogo } from "./Logo";

export function StoresCard({ r, t }: { r: any; t: T }) {
  const c = t.card;
  const list: any[] = [...(r.nearest ?? [])].sort((a, b) => a.km_one_way - b.km_one_way);
  const max = Math.max(0.1, ...list.map((n) => n.km_one_way));
  return (
    <Widget title={c.nearest} subtitle={r.origin}>
      <ul className="space-y-3.5">
        {list.map((n) => (
          <li key={n.store} className="flex items-start gap-3">
            <Logo name={n.store} src={storeLogo(n.store)} size={32} />
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline justify-between gap-3">
                <span className="truncate text-[15px] leading-5 font-semibold text-ink">{n.store}</span>
                <span className="num shrink-0 text-[15px] leading-5 font-semibold text-ink">
                  {num(n.km_one_way)} km<span className="font-normal text-muted"> · ~{Math.round(n.minutes_by_car_one_way)} min</span>
                </span>
              </div>
              <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-[#eceef2]">
                <i className="block h-full rounded-full bg-[#34c759]" style={{ width: `${Math.max(8, (n.km_one_way / max) * 100)}%` }} />
              </div>
              <p className="mt-1 text-[13px] leading-[18px] text-muted [overflow-wrap:anywhere]">{n.address ?? "–"}{n.hours ? ` · ${n.hours}` : ""}</p>
            </div>
          </li>
        ))}
      </ul>
      {r.assumptions ? <Disclosure label={c.assumptions}>{Array.isArray(r.assumptions) ? r.assumptions.join(" · ") : r.assumptions}</Disclosure> : null}
    </Widget>
  );
}
