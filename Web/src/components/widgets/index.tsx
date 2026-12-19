import type { CartLine, ToolRun } from "@/lib/api";
import type { Lang, T } from "@/lib/i18n";
import { ToolCard } from "../cards";
import { CityCartButton } from "../CityActions";
import { AirQualityWidget } from "./AirQualityWidget";
import { FoodFactsWidget } from "./FoodFactsWidget";
import { CartWidget, CityProductsWidget } from "./CityWidgets";
import { ShoppingListWidget } from "./ShoppingListWidget";
import { TaxiWidget } from "./TaxiWidget";

const usable = (r: ToolRun) => r.state === "done" && r.result && !r.result.error && r.result.ok !== false;

export function WidgetStack({ tools, t, lang }: { tools: ToolRun[]; t: T; lang: Lang }) {
  const order: { widget: string; sources: string[] }[] = [];
  for (const r of tools) {
    if (r.name !== "show_widget" || r.state !== "done" || !r.result?.ok) continue;
    const w = r.result.widget as string;
    const i = order.findIndex((x) => x.widget === w);
    if (i >= 0) order.splice(i, 1);
    order.push({ widget: w, sources: r.result.sources ?? [] });
  }
  return (
    <>
      {order.map(({ widget, sources }) => {
        const src = [...tools].reverse().find((r) => sources.includes(r.name) && usable(r));
        if (!src) return null;
        if (widget === "taxi_ride") return <TaxiWidget key={widget} r={src.result} t={t} />;
        if (widget === "food") return <FoodFactsWidget key={widget} r={src.result} t={t} />;
        if (widget === "air_quality") return <AirQualityWidget key={widget} r={src.result} t={t} lang={lang} />;
        if (widget === "cart") return <CartWidget key={widget} r={src.result} t={t} lang={lang} />;
        if (widget === "city_products") return <CityProductsWidget key={widget} r={src.result} t={t} lang={lang} />;
        if (widget === "shopping_list") {
          const lines = ((src.result.cheapest_split?.buy ?? []) as { cart_add?: CartLine }[]).flatMap((b) => (b.cart_add ? [b.cart_add] : []));
          return <ShoppingListWidget key={widget} r={src.result} t={t} lang={lang} footer={<CityCartButton lines={lines} lang={lang} />} />;
        }
        return <ToolCard key={widget} run={src} t={t} lang={lang} />;
      })}
    </>
  );
}
