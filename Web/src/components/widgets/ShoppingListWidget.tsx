"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { Check } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";
import { amd, dateShort } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { Footnote, Group, Hero, Row, Widget } from "../cards/kit";
import { Logo, storeLogo } from "../cards/Logo";

const cap = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1) : s);

export function ShoppingListWidget({ r, t, lang, footer }: { r: any; t: T; lang: Lang; footer?: ReactNode }) {
  const c = t.card;
  const split = r.cheapest_split;
  const buy: any[] = useMemo(() => split?.buy ?? [], [split]);
  const [done, setDone] = useState<Set<number>>(new Set());
  const groups = useMemo(() => {
    const m = new Map<string, { i: number; b: any }[]>();
    buy.forEach((b, i) => m.set(b.store, [...(m.get(b.store) ?? []), { i, b }]));
    return [...m.entries()];
  }, [buy]);
  if (!buy.length) return null;
  const saving = r.saving_vs_best_single_store_amd ?? 0;
  const toggle = (i: number) => setDone((s) => { const n = new Set(s); if (n.has(i)) n.delete(i); else n.add(i); return n; });

  return (
    <Widget
      title={c.shoppingList}
      subtitle={[done.size ? `${done.size}/${buy.length} ${c.done}` : "", r.prices_as_of ? `${t.asOf} ${dateShort(r.prices_as_of, lang)}` : ""].filter(Boolean).join(" · ")}
      footer={footer}
    >
      <Hero
        label={c.listTotal}
        value={amd(split.total_amd)}
        aside={
          <span className="block text-right text-[13px] leading-[18px]">
            {saving > 0 ? <span className="block font-semibold text-[#1a7f37]">{c.saving} {amd(saving)}</span> : null}
            {split.extra_trip_cost_amd ? <span className="num block text-muted">+{amd(split.extra_trip_cost_amd)} {c.trip2}</span> : null}
          </span>
        }
      />

      <div className="mt-4 space-y-4">
        {groups.map(([store, rows]) => (
          <div key={store}>
            <div className="mb-1.5 flex items-center gap-2 px-1">
              <Logo name={store} src={storeLogo(store)} size={22} />
              <span className="min-w-0 flex-1 truncate text-[14px] font-semibold text-ink">{store}</span>
              <span className="num text-[14px] text-muted">{amd(rows.reduce((s, x) => s + x.b.cost_amd, 0))}</span>
            </div>
            <Group>
              {rows.map(({ i, b }) => {
                const on = done.has(i);
                return (
                  <Row
                    key={i}
                    inset
                    leadWidth={24}
                    chevron={false}
                    wrap
                    onClick={() => toggle(i)}
                    lead={
                      <span
                        role="checkbox"
                        aria-checked={on}
                        className={`flex size-6 items-center justify-center rounded-full transition-[background-color,box-shadow] duration-200 ${on ? "bg-[#22b04a] text-white" : "bg-white shadow-[inset_0_0_0_1.5px_#9ea3af]"}`}
                      >
                        {on ? <Check size={14} strokeWidth={3.2} /> : null}
                      </span>
                    }
                    title={<span className={on ? "text-muted line-through decoration-[1px]" : ""}>{cap(b.item)}</span>}
                    sub={<span className={on ? "opacity-60" : ""}>{b.product}{b.packs ? ` × ${b.packs}` : ""}</span>}
                    trailing={<span className={on ? "text-muted" : ""}>{amd(b.cost_amd)}</span>}
                  />
                );
              })}
            </Group>
          </div>
        ))}
      </div>

      {r.not_found?.length ? <p className="mt-3 text-[13px] leading-[18px] text-[#b3261e]">{c.notFound}: {r.not_found.join(", ")}</p> : null}
      {r.location_note ? <Footnote>{r.location_note}</Footnote> : null}
    </Widget>
  );
}
