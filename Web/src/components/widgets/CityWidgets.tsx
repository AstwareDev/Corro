"use client";
/* eslint-disable @typescript-eslint/no-explicit-any */
import { ShoppingCart, Store } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { API, apiFetch } from "@/lib/api";
import { amd } from "@/lib/format";
import type { Lang, T } from "@/lib/i18n";
import { CITY, type CityCopy } from "@/lib/pluginWidgets";

const SITE = "https://yerevan-city.am";
const CART_URL = `${SITE}/shop/basket`;

interface CityCard {
  id: number;
  name?: string | null;
  photo?: string | null;
  description?: string;
  brand?: string | null;
  category?: string | null;
  url?: string;
}

const cardCache = new Map<number, CityCard>();
const noCard = new Set<number>();
const SHOP_API = "https://apishopv2.yerevan-city.am/api/Product/GetPublic/";

const trustedPhoto = (u: unknown) => (typeof u === "string" && /^https:\/\/(media|crmmediaapi)\.yerevan-city\.am\//.test(u) ? u : null);

const plainText = (s: unknown, max = 140) => {
  const t = typeof s === "string" ? s.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim() : "";
  if (t.length <= max) return t;
  const cut = t.slice(0, max);
  const at = cut.lastIndexOf(" ");
  return `${(at > max / 2 ? cut.slice(0, at) : cut).replace(/[,;:.\- ]+$/, "")}…`;
};

function cardFromShop(d: any): CityCard | null {
  const id = Number(d?.id);
  if (!Number.isFinite(id)) return null;
  return { id, name: d.name || null, photo: trustedPhoto(d.photo), description: plainText(d.description), brand: d.brandName || null, category: d.category || null, url: `${SITE}/shop/product-details/${id}` };
}

async function loadCards(ids: number[]) {
  try {
    const r = await apiFetch(`${API}/api/city/products?ids=${ids.join(",")}`);
    if (r.ok) {
      const d: { products?: CityCard[] } = await r.json();
      for (const p of d.products ?? []) cardCache.set(p.id, p);
      for (const id of ids) if (!cardCache.has(id)) noCard.add(id);
      return;
    }
  } catch {
  }
  await Promise.all(
    ids.map(async (id) => {
      try {
        const r = await fetch(`${SHOP_API}${id}`);
        const card = r.ok ? cardFromShop((await r.json())?.data) : null;
        if (card) cardCache.set(id, card);
        else if (r.ok) noCard.add(id);
      } catch {
      }
    }),
  );
}

function useCityCards(ids: number[]) {
  const key = ids.join(",");
  const [done, setDone] = useState("");
  useEffect(() => {
    const need = key ? key.split(",").map(Number).filter((id) => !cardCache.has(id) && !noCard.has(id)) : [];
    if (!need.length) return;
    let live = true;
    void loadCards(need).finally(() => {
      if (live) setDone(key);
    });
    return () => {
      live = false;
    };
  }, [key]);
  return {
    card: (id: number) => cardCache.get(id) ?? null,
    pending: (id: number) => done !== key && !cardCache.has(id) && !noCard.has(id),
  };
}

const productName = (p: any, lang: Lang) =>
  (lang === "hy" ? p.nameArm || p.nameRu || p.nameEn : lang === "ru" ? p.nameRu || p.nameEn || p.nameArm : p.nameEn || p.nameRu || p.nameArm) ?? "";

const shortDesc = (card: CityCard | null) => (card ? card.description || [card.brand, card.category].filter(Boolean).join(" · ") : "");

function Thumb({ src, pending, dim }: { src?: string | null; pending?: boolean; dim?: boolean }) {
  const [bad, setBad] = useState(false);
  return (
    <span className={`flex size-[68px] shrink-0 items-center justify-center overflow-hidden rounded-[16px] border border-border bg-white ${dim ? "opacity-50 grayscale" : ""}`}>
      {src && !bad ? (
        // eslint-disable-next-line @next/next/no-img-element
        <img src={src} alt="" loading="lazy" draggable={false} onError={() => setBad(true)} className="size-full object-contain p-1.5" />
      ) : pending ? (
        <span className="size-full animate-pulse bg-soft" />
      ) : (
        <Store size={20} className="text-faint" />
      )}
    </span>
  );
}

function Shell({ title, meta, children }: { title: string; meta?: string; children: ReactNode }) {
  return (
    <section className="overflow-hidden rounded-[22px] border border-border bg-white shadow-[0_1px_2px_rgba(13,13,18,0.04),0_8px_24px_-12px_rgba(13,13,18,0.12)]">
      <div className="h-1 bg-[#df0026]" />
      <div className="px-4 pt-4 pb-4 sm:px-5">
        <header className="flex items-center gap-3">
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src="/logos/yerevan-city.png" alt="Yerevan City" draggable={false} className="h-9 w-auto shrink-0" />
          <div className="min-w-0 flex-1">
            <h3 className="truncate text-[16px] leading-tight font-semibold text-ink">{title}</h3>
            {meta ? <p className="mt-0.5 truncate text-[12.5px] text-muted">{meta}</p> : null}
          </div>
        </header>
        {children}
      </div>
    </section>
  );
}

function Line({ photo, pending, dim, name, desc, meta, price, href }: { photo?: string | null; pending?: boolean; dim?: boolean; name: string; desc?: string; meta?: ReactNode; price: ReactNode; href?: string }) {
  const title = <span className={`line-clamp-2 break-words text-[14.5px] leading-snug font-semibold text-ink ${dim ? "opacity-60" : ""}`}>{name}</span>;
  return (
    <li className="flex items-center gap-3.5 py-3">
      <Thumb src={photo} pending={pending} dim={dim} />
      <div className="min-w-0 flex-1">
        {href ? (
          <a href={href} target="_blank" rel="noopener noreferrer" className="block hover:underline">
            {title}
          </a>
        ) : (
          title
        )}
        {desc ? <p className="mt-0.5 line-clamp-1 text-[12.5px] text-muted">{desc}</p> : pending ? <span className="mt-1.5 block h-3 w-24 animate-pulse rounded bg-soft" /> : null}
        {meta ? <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12.5px] text-muted">{meta}</div> : null}
      </div>
      <div className="shrink-0 text-right">{price}</div>
    </li>
  );
}

const qty = (it: any, c: CityCopy) => {
  if (it.isKilogram && it.weight) return it.weight >= 1000 ? `${Math.round(it.weight) / 1000} ${c.kg}` : `${Math.round(it.weight)} ${c.g}`;
  return it.count != null ? `× ${it.count}` : "";
};

function GoToCart({ c }: { c: CityCopy }) {
  return (
    <>
      <a
        href={CART_URL}
        target="_blank"
        rel="noopener noreferrer"
        className="mt-4 flex h-12 w-full items-center justify-center gap-2 rounded-[16px] bg-[#df0026] text-[15px] font-semibold text-white transition-[background-color,transform] duration-150 hover:bg-[#c1001f] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#df0026] active:scale-[0.99]"
      >
        <ShoppingCart size={18} />
        {c.goToCart}
      </a>
      <p className="mt-2.5 text-center text-[11.5px] leading-relaxed text-faint">{c.checkout}</p>
    </>
  );
}

export function CartWidget({ r, lang }: { r: any; t: T; lang: Lang }) {
  const c = CITY[lang];
  const d = r?.data;
  const added = r?.tool === "add_to_cart";
  const items: any[] = d && typeof d === "object" ? (added ? (d.addedItem ? [d.addedItem] : []) : (d.items ?? [])) : [];
  const ids = items.map((it) => Number(it.id)).filter((n) => Number.isFinite(n) && n > 0);
  const cards = useCityCards(ids);
  if (!d || typeof d !== "object") return null;
  const street = d.address ? [d.address.street, d.address.city].filter(Boolean).join(", ") : "";
  const total = Number(d.totalPrice);
  const fee = d.deliveryFee != null ? Number(d.deliveryFee) : null;
  return (
    <Shell title={added ? c.added : c.cartTitle} meta={!added && items.length ? `${items.length} ${c.items.toLowerCase()}` : undefined}>
      {items.length === 0 ? (
        <p className="py-5 text-center text-[13.5px] text-muted">{c.empty}</p>
      ) : (
        <ul className="mt-2 divide-y divide-line">
          {items.map((it, i) => {
            const id = Number(it.id);
            const card = cards.card(id);
            const pending = cards.pending(id);
            const q = qty(it, c);
            const each = !it.isKilogram && it.count > 1 && it.price != null ? `${amd(Math.round(it.price / it.count))} ${c.each}` : "";
            return (
              <Line
                key={it.id ?? i}
                photo={card?.photo}
                pending={pending}
                dim={!!it.isMissing}
                name={it.name ?? card?.name ?? `#${it.id}`}
                desc={shortDesc(card)}
                href={card?.url}
                meta={
                  <>
                    {q ? <span className="num font-medium text-ink">{q}</span> : null}
                    {each ? <span className="num">{each}</span> : null}
                    {it.isMissing ? (
                      <span className="font-medium text-[#b3261e]">
                        {c.notInStock}
                        {it.availableCount || it.availableWeight ? ` · ${it.availableCount || `${it.availableWeight} ${c.g}`} ${c.onlyLeft}` : ""}
                      </span>
                    ) : null}
                  </>
                }
                price={it.price != null ? <span className="num text-[15px] font-semibold text-ink">{amd(it.price)}</span> : null}
              />
            );
          })}
        </ul>
      )}

      {Number.isFinite(total) && d.totalPrice != null ? (
        <dl className="mt-1 space-y-1.5 border-t border-line pt-3 text-[13.5px]">
          <div className="flex justify-between">
            <dt className="text-muted">{c.cartTotal}</dt>
            <dd className="num text-ink">{amd(total)}</dd>
          </div>
          {fee != null ? (
            <div className="flex justify-between">
              <dt className="text-muted">{c.delivery}</dt>
              <dd className="num text-ink">{fee === 0 ? "0" : amd(fee)}</dd>
            </div>
          ) : null}
          {street ? (
            <div className="flex justify-between gap-4">
              <dt className="shrink-0 text-muted">{c.deliveryTo}</dt>
              <dd className="min-w-0 truncate text-right text-ink">{street}</dd>
            </div>
          ) : null}
          <div className="flex items-baseline justify-between border-t border-line pt-2.5">
            <dt className="text-[14px] font-semibold text-ink">{fee != null ? c.grandTotal : c.cartTotal}</dt>
            <dd className="num text-[19px] font-semibold text-ink">{amd(total + (fee ?? 0))}</dd>
          </div>
        </dl>
      ) : null}

      <GoToCart c={c} />
    </Shell>
  );
}

export function CityProductsWidget({ r, lang }: { r: any; t: T; lang: Lang }) {
  const c = CITY[lang];
  const d = r?.data;
  const list: any[] = Array.isArray(d?.products) ? d.products.slice(0, 8) : [];
  const cards = useCityCards(list.map((p) => Number(p.id)).filter((n) => Number.isFinite(n) && n > 0));
  if (!list.length) return null;
  return (
    <Shell title={c.productsTitle} meta={d.itemCount != null ? `${d.itemCount} ${c.results}` : undefined}>
      <ul className="mt-2 divide-y divide-line">
        {list.map((p) => {
          const id = Number(p.id);
          const card = cards.card(id);
          return (
            <Line
              key={p.id}
              photo={p.photo || card?.photo}
              pending={!p.photo && cards.pending(id)}
              name={productName(p, lang)}
              desc={shortDesc(card)}
              href={card?.url ?? `${SITE}/shop/product-details/${p.id}`}
              meta={
                <>
                  {p.isKilogram ? <span>{c.perKg}</span> : null}
                  {p.discountPercent ? <span className="num font-semibold text-[#df0026]">−{Math.round(p.discountPercent)}%</span> : null}
                </>
              }
              price={<span className="num text-[15px] font-semibold text-ink">{amd(p.price)}</span>}
            />
          );
        })}
      </ul>
      <p className="mt-2 text-[11.5px] leading-relaxed text-faint">{c.source}</p>
    </Shell>
  );
}
