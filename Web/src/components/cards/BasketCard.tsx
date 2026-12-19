/* eslint-disable @typescript-eslint/no-explicit-any */
import { amd, dateShort, num } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { Disclosure, Footnote, Line, Widget } from "./kit";
import { Logo, storeLogo } from "./Logo";

const cap = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1) : s);

export function BasketCard({ r, t, lang }: { r: any; t: T; lang: Lang }) {
  const c = t.card;
  const totals: any[] = r.single_store_totals_amd ?? [];
  const cost = (s: any) => s.grand_total_amd ?? s.total;
  const max = Math.max(1, ...totals.map(cost));
  const best = r.best_single_store;
  const split = r.cheapest_split;
  const saving = r.saving_vs_best_single_store_amd ?? 0;
  const trip = r.trip;

  return (
    <Widget
      title={c.basket}
      subtitle={r.prices_as_of ? `${t.asOf} ${dateShort(r.prices_as_of, lang)}` : undefined}
      trailing={
        saving > 0 ? (
          <span className="block text-right">
            <span className="block text-[12px] leading-4 text-muted">{c.saving}</span>
            <span className="num block text-[20px] leading-6 font-semibold tracking-[-0.01em] text-[#1a7f37]">−{amd(saving)}</span>
          </span>
        ) : undefined
      }
    >
      <ul className="space-y-3.5">
        {totals.map((s, i) => (
          <li key={s.store} className="flex items-start gap-3">
            <Logo name={s.store} src={storeLogo(s.store)} size={32} />
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline justify-between gap-3">
                <span className="truncate text-[15px] leading-5 font-semibold text-ink">{s.store}</span>
                <span className="num text-[15px] leading-5 font-semibold text-ink">{amd(cost(s))}</span>
              </div>
              <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-[#eceef2]">
                <i className={`block h-full rounded-full ${i === 0 ? "bg-[#34c759]" : "bg-[#b9bec9]"}`} style={{ width: `${(cost(s) / max) * 100}%` }} />
              </div>
              {s.trip_cost_amd ? <p className="num mt-1 text-[13px] leading-[18px] text-muted">+{amd(s.trip_cost_amd)} {c.trip2}</p> : null}
            </div>
          </li>
        ))}
      </ul>
      {!saving && best ? <p className="mt-3 text-[13px] leading-[18px] text-muted">{best.store}: {c.noSaving}</p> : null}

      {split?.buy?.length ? (
        <div className="mt-5 border-t border-black/[0.08] pt-1">
          <p className="pt-3 pb-1 text-[13px] font-semibold text-muted">{c.buy}</p>
          {split.buy.map((b: any, i: number) => (
            <div key={i} className="flex items-center gap-2.5 border-b border-black/[0.08] py-2.5">
              <Logo name={b.store} src={storeLogo(b.store)} size={22} />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[15px] leading-5 text-ink">{cap(b.item)}</span>
                <span className="block truncate text-[13px] leading-[18px] text-muted">{b.product}{b.packs ? ` × ${b.packs}` : ""}</span>
              </span>
              <span className="num text-[15px] font-medium text-ink">{amd(b.cost_amd)}</span>
            </div>
          ))}
          <Line label={`${c.listTotal} · ${split.stores.join(" + ")}`} strong>{amd(split.total_amd)}</Line>
        </div>
      ) : null}

      {r.stores_missing_items?.length ? (
        <div className="mt-3 space-y-0.5 text-[13px] leading-[18px] text-[#8f4f00]">
          {r.stores_missing_items.map((s: any) => <p key={s.store}>{s.store}: {c.missing} {s.missing.join(", ")}</p>)}
        </div>
      ) : null}
      {r.not_found?.length ? <p className="mt-3 text-[13px] leading-[18px] text-[#b3261e]">{c.notFound}: {r.not_found.join(", ")}</p> : null}

      {trip ? (
        <Disclosure label={`${c.trip} · ${c.assumptions}`}>
          <ul className="mb-1.5 space-y-0.5">
            {trip.nearest?.map((n: any) => (
              <li key={n.store}>
                <span className="font-medium text-ink">{n.store}</span>: {n.address ?? "–"}, {num(n.km_one_way)} km{n.hours ? `, ${n.hours}` : ""}
              </li>
            ))}
          </ul>
          {trip.best_single ? <div>{trip.best_single.stores?.join(" + ")}: {num(trip.best_single.km)} km, {amd(trip.best_single.cost)}, ~{Math.round(trip.best_single.minutes)} min</div> : null}
          {trip.split ? <div>{trip.split.order?.join(" → ")}: {num(trip.split.km)} km, {amd(trip.split.cost)}, ~{Math.round(trip.split.minutes)} min</div> : null}
          <p className="mt-1.5">{Array.isArray(trip.assumptions) ? trip.assumptions.join(" · ") : trip.assumptions}</p>
        </Disclosure>
      ) : null}
      {r.location_note ? <Footnote>{r.location_note}</Footnote> : null}
    </Widget>
  );
}
