/* eslint-disable @typescript-eslint/no-explicit-any */
import type { ToolRun } from "@/lib/api";
import type { Lang, T } from "@/lib/i18n";
import { BasketCard } from "./BasketCard";
import { BrandsCard } from "./BrandsCard";
import { CompanyCard } from "./CompanyCard";
import { ExchangeCard } from "./ExchangeCard";
import { DetailsCard, ProductsCard } from "./ProductsCard";
import { StoresCard } from "./StoresCard";
import { WebCard } from "./WebCard";
import { Card } from "./ui";

export function ToolCard({ run, t, lang }: { run: ToolRun; t: T; lang: Lang }) {
  const r = run.result;
  if (run.state !== "done" || !r) return null;
  if (r.error && !r.found) {
    return (
      <Card title={t.steps[run.name] ?? run.name}>
        <p className="text-[13px] text-muted">{r.error}{r.hint ? ` ${r.hint}` : ""}</p>
      </Card>
    );
  }
  switch (run.name) {
    case "compare_basket":
      return <BasketCard r={r} t={t} lang={lang} />;
    case "browse_category":
    case "brand_reputation":
      return run.name === "browse_category" ? <BrandsCard r={r} t={t} lang={lang} /> : null;
    case "find_product":
      return <ProductsCard r={r} t={t} lang={lang} />;
    case "product_details":
      return <DetailsCard r={r} t={t} />;
    case "best_exchange_rate":
      return <ExchangeCard r={r} t={t} />;
    case "company_lookup":
      return <CompanyCard r={r} t={t} lang={lang} />;
    case "nearest_stores":
      return <StoresCard r={r} t={t} />;
    case "web_search":
    case "web_extract":
    case "web_crawl":
    case "web_map":
    case "web_research":
      return <WebCard name={run.name} r={r} t={t} />;
    default:
      return null;
  }
}
