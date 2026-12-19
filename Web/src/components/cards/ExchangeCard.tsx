/* eslint-disable @typescript-eslint/no-explicit-any */
import { amd, num } from "@/lib/format";
import type { T } from "@/lib/i18n";
import { Disclosure, Footnote, Group, Hero, Row, Widget } from "./kit";
import { Logo, providerLogo } from "./Logo";

const RATE_FMT = (n: number) => num(n, n % 1 === 0 ? 0 : 2);

export function ExchangeCard({ r, t }: { r: any; t: T }) {
  const c = t.card;
  const sell = r.action === "sell";
  const w = r.with_trip;
  const ranked: any[] = w?.ranking?.slice(0, 4) ?? [];
  const plain: any[] = (r.best ?? []).slice(0, 4);
  const vs = r.vs_central_bank;
  const top = ranked[0] ?? plain[0];
  const amount: number | null = r.amount ?? null;

  const lead = (x: any) => <Logo name={x.name} src={providerLogo(x.provider)} size={44} />;
  const openText = (x: any) => (x.open_now === true ? <span className="font-semibold text-[#1a7f37]">{c.open}</span> : x.open_now === false ? <span className="font-semibold text-[#c0392b]">{c.closed}</span> : null);

  const hero = ranked.length
    ? { label: sell ? c.net : c.youPay, value: amd(ranked[0].net_amd), sub: amount ? `${amount.toLocaleString("en-US")} ${r.currency} · ${RATE_FMT(ranked[0].rate_amd)} ֏` : undefined }
    : amount && r.total_amd_at_best
      ? { label: sell ? c.net : c.youPay, value: amd(r.total_amd_at_best), sub: `${amount.toLocaleString("en-US")} ${r.currency} · ${RATE_FMT(top?.rate_amd)} ֏` }
      : { label: c.bestRate, value: top ? `${RATE_FMT(top.rate_amd)} ֏` : "–", sub: `1 ${r.currency}` };

  return (
    <Widget
      title={sell ? `${r.currency} → AMD` : `AMD → ${r.currency}`}
      subtitle={vs ? `${c.vsCentral} ${num(vs.central, 2)} (${vs.pct > 0 ? "+" : ""}${num(vs.pct, 2)}%)` : undefined}
    >
      <Hero label={hero.label} value={hero.value} sub={hero.sub} aside={w?.net_saving_vs_nearest_amd ? <span className="num text-[14px] font-semibold text-[#1a7f37]">+{amd(w.net_saving_vs_nearest_amd)}</span> : undefined} />

      <div className="mt-3">
        <Group flat>
          {ranked.length
            ? ranked.map((x, i) => (
                <Row
                  key={`${x.provider}-${i}`}
                  leadWidth={44}
                  lead={lead(x)}
                  title={x.name}
                  wrap
                  sub={<>{[x.address, `${num(x.km_one_way)} km`].filter(Boolean).join(" · ")}{x.open_now == null ? null : <> · {openText(x)}</>}</>}
                  trailing={amd(x.net_amd)}
                  trailingSub={`${RATE_FMT(x.rate_amd)} ֏`}
                />
              ))
            : plain.map((x, i) => (
                <Row
                  key={`${x.provider ?? x.name}-${i}`}
                  leadWidth={44}
                  lead={lead(x)}
                  title={x.name}
                  trailing={`${RATE_FMT(x.rate_amd)} ֏`}
                  trailingSub={amount ? amd(amount * x.rate_amd) : undefined}
                />
              ))}
        </Group>
      </div>

      {w?.assumptions ? <Disclosure label={c.assumptions}>{Array.isArray(w.assumptions) ? w.assumptions.join(" · ") : w.assumptions}</Disclosure> : null}
      {r.location_note ? <Footnote>{r.location_note}</Footnote> : null}
    </Widget>
  );
}
