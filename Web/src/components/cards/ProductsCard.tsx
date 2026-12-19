/* eslint-disable @typescript-eslint/no-explicit-any */
import { amd, dateShort } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { Footnote, Group, Hero, Row, Widget } from "./kit";
import { Logo, storeLogo } from "./Logo";

const flagColor = (f: string) => (f.startsWith("high") && !f.includes("fibre") ? "text-[#b3261e]" : f.startsWith("low") || f.includes("fibre") ? "text-[#1a7f37]" : "text-muted");

const NUTRI: Record<string, [string, string]> = { A: ["#038141", "#fff"], B: ["#85bb2f", "#fff"], C: ["#fecb02", "#3a2f00"], D: ["#ee8100", "#fff"], E: ["#e63e11", "#fff"] };

function NutriScore({ grade }: { grade: string }) {
  const [bg, fg] = NUTRI[grade] ?? ["#9aa0ad", "#fff"];
  return (
    <span className="inline-flex items-center gap-1.5 text-[13px] font-medium text-ink" aria-label={`Nutri-Score ${grade}`}>
      <span style={{ background: bg, color: fg }} className="flex size-[22px] items-center justify-center rounded-md text-[12px] font-bold">{grade}</span>
      Nutri-Score
    </span>
  );
}

export function DetailsList({ details, t }: { details: any[]; t: T }) {
  return (
    <ul>
      {details.map((d) => {
        const n = d.nutrition_per_100g;
        const facts = n
          ? [n.kcal != null && `${Math.round(n.kcal)} kcal`, n.fat_g != null && `fat ${n.fat_g} g`, n.carbs_g != null && `carbs ${n.carbs_g} g`, n.sugars_g != null && `sugars ${n.sugars_g} g`, n.protein_g != null && `protein ${n.protein_g} g`, n.salt_g != null && `salt ${n.salt_g} g`].filter(Boolean)
          : [];
        return (
          <li key={d.ref} className="border-b border-black/[0.08] py-3 last:border-0">
            <div className="flex items-baseline justify-between gap-3">
              <span className="min-w-0 text-[15px] leading-5 font-medium text-ink [overflow-wrap:anywhere]">{d.product}</span>
              {d.price_amd ? <span className="num shrink-0 text-[15px] font-semibold text-ink">{amd(d.price_amd)}</span> : null}
            </div>
            {d.error && !d.description ? <p className="mt-1 text-[13px] text-[#b3261e]">{d.error}</p> : null}
            {d.nutriscore || d.nova_group || (d.health_flags ?? []).length ? (
              <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1">
                {d.nutriscore ? <NutriScore grade={d.nutriscore} /> : null}
                {d.nova_group ? <span className={`text-[13px] font-medium ${d.nova_group >= 4 ? "text-[#8f4f00]" : "text-muted"}`}>NOVA {d.nova_group}</span> : null}
                {(d.health_flags ?? []).map((f: string) => <span key={f} className={`text-[13px] font-medium ${flagColor(f)}`}>{f}</span>)}
              </div>
            ) : null}
            {facts.length ? <p className="num mt-1.5 text-[13px] leading-[18px] text-muted">{facts.join(" · ")}</p> : d.label_data === "none" ? <p className="mt-1.5 text-[13px] text-muted">{t.card.labelNone}</p> : null}
            {d.ingredients ? <p className="mt-1 line-clamp-2 text-[13px] leading-[18px] text-muted">{d.ingredients}</p> : null}
          </li>
        );
      })}
    </ul>
  );
}

export function ProductsCard({ r, t, lang }: { r: any; t: T; lang: Lang }) {
  const c = t.card;
  const rows: any[] = r.cheapest_per_store ?? [];
  const byUnit = rows.length > 0 && rows.every((p) => p.unit_price_amd && p.per);
  const sorted = [...rows].sort((a, b) => (byUnit ? a.unit_price_amd - b.unit_price_amd : a.price_amd - b.price_amd));
  const first = sorted[0];
  const unit = byUnit ? first.per : null;
  const title = r.query ? r.query.charAt(0).toUpperCase() + r.query.slice(1) : c.product;
  return (
    <Widget title={title} subtitle={`${unit ? `${c.comparedPer} ${unit}` : c.cheapestPerStore}${r.prices_as_of ? ` · ${t.asOf} ${dateShort(r.prices_as_of, lang)}` : ""}`}>
      {first ? (
        <Hero
          label={unit ? `${c.cheapestPer} ${unit}` : c.lowest}
          value={byUnit ? `${amd(first.unit_price_amd)}/${unit}` : amd(first.price_amd)}
          sub={first.store}
        />
      ) : null}

      <div className={first ? "mt-3" : ""}>
        <Group flat>
          {sorted.map((p) => (
            <Row
              key={p.ref}
              wrap
              leadWidth={36}
              lead={<Logo name={p.store} src={storeLogo(p.store)} size={36} />}
              title={p.product}
              sub={`${p.store} · ${amd(p.price_amd)}`}
              trailing={byUnit ? amd(p.unit_price_amd) : amd(p.price_amd)}
              trailingSub={byUnit ? `${c.per} ${p.per}` : p.unit_price_amd ? `${amd(p.unit_price_amd)}/${p.per}` : undefined}
            />
          ))}
        </Group>
      </div>

      {r.same_product_in_several_stores?.[0] ? (
        <Footnote>{c.sameProduct}: {r.same_product_in_several_stores[0].prices.map((p: any) => `${p.store} ${amd(p.price_amd)}`).join(" · ")}</Footnote>
      ) : null}

      {r.details?.length ? (
        <div className="mt-4">
          <p className="mb-1 text-[13px] font-semibold text-muted">{c.details}</p>
          <DetailsList details={r.details} t={t} />
        </div>
      ) : null}
      {r.error ? <Footnote>{r.error}</Footnote> : null}
    </Widget>
  );
}

export function DetailsCard({ r, t }: { r: any; t: T }) {
  return (
    <Widget title={t.card.details}>
      <DetailsList details={r.details ?? []} t={t} />
    </Widget>
  );
}
