"use client";
import type { LucideIcon } from "lucide-react";
import { useState } from "react";
import { cx } from "@/lib/format";
import PROVIDERS from "@/lib/providerLogos.json";
import { TINT, type Tint } from "./kit";

const STORES: [RegExp, string][] = [
  [/\bsas\b/i, "/logos/sas-tile.png"],
  [/yerevan\s*city|երևան\s*սիթի/i, "/logos/yerevan-city.png"],
  [/parma|պարմա/i, "/logos/parma.png"],
];

const BANK_FILES: Record<string, string> = {
  "acba-bank": "acba-bank.ico", ameriabank: "ameriabank.png", unibank: "unibank.ico", "converse-bank": "converse-bank.png", artsakhbank: "artsakhbank.png",
  araratbank: "araratbank.png", "fast-bank": "fast-bank.ico", inecobank: "inecobank.png", "id-bank": "id-bank.png", "mellat-bank": "mellat-bank.png",
  "amio-bank": "amio-bank.png", ardshinbank: "ardshinbank.png", evocabank: "evocabank.png", armswissbank: "armswissbank.png", armeconombank: "armeconombank.png",
  "byblos-bank-armenia": "byblos-bank-armenia.png", "vtb-bank-armenia": "vtb-bank-armenia.png",
};

export const storeLogo = (name?: string) => STORES.find(([re]) => re.test(name ?? ""))?.[1];
export const bankLogo = (slug?: string) => (slug && BANK_FILES[slug] ? `/logos/banks/${BANK_FILES[slug]}` : undefined);
export const providerLogo = (slug?: string) => {
  const f = slug ? (PROVIDERS as Record<string, string>)[slug] : undefined;
  return f ? `/logos/providers/${f}` : bankLogo(slug);
};

function initials(name: string) {
  const words = name.replace(/[«»"'()]/g, " ").trim().split(/\s+/).filter(Boolean);
  const pick = words.length > 1 ? words[0][0] + words[1][0] : (words[0] ?? "?").slice(0, 2);
  return pick.toUpperCase();
}

const RING = "shadow-[inset_0_0_0_0.5px_rgba(0,0,0,0.12)]";

export function Logo({ name, domain, src, glyph, tint = "gray", size = 28, className }: {
  name: string; domain?: string; src?: string; glyph?: LucideIcon; tint?: Tint; size?: number; className?: string;
}) {
  const urls = src ? [src] : domain ? [`https://www.google.com/s2/favicons?domain=${encodeURIComponent(domain)}&sz=128`, `https://icons.duckduckgo.com/ip3/${encodeURIComponent(domain)}.ico`] : [];
  const [stage, setStage] = useState(0);
  const url = urls[stage];
  const radius = Math.round(size * 0.27);
  const box = { width: size, height: size, borderRadius: radius };
  const miss = () => setStage((n) => n + 1);

  if (url) {
    const cover = src?.endsWith("-tile.png");
    return (
      <span style={box} className={cx("relative inline-flex shrink-0 items-center justify-center overflow-hidden bg-white", RING, className)}>
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img
          key={url}
          src={url}
          alt=""
          width={size}
          height={size}
          loading="lazy"
          decoding="async"
          referrerPolicy="no-referrer"
          onError={miss}
          onLoad={(e) => !src && stage === 0 && e.currentTarget.naturalWidth <= 16 && miss()}
          className={cover ? "size-full object-cover" : "size-[68%] object-contain"}
        />
        <span aria-hidden className={cx("pointer-events-none absolute inset-0", RING)} style={{ borderRadius: radius }} />
      </span>
    );
  }
  if (glyph) {
    const Glyph = glyph;
    const t = TINT[tint];
    return (
      <span aria-hidden style={{ ...box, background: t.soft, color: t.ink }} className={cx("inline-flex shrink-0 items-center justify-center", className)}>
        <Glyph size={Math.round(size * 0.5)} strokeWidth={1.8} />
      </span>
    );
  }
  return (
    <span
      aria-hidden
      style={{ ...box, fontSize: Math.round(size * 0.4), background: "linear-gradient(180deg,#f4f5f7,#e9ebef)", color: "#555b68" }}
      className={cx("inline-flex shrink-0 items-center justify-center font-semibold leading-none tracking-tight", RING, className)}
    >
      {initials(name)}
    </span>
  );
}
