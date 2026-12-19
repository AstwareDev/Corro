"use client";
import { Check, ExternalLink, Loader2, ShoppingCart } from "lucide-react";
import { useCallback, useState } from "react";
import { cityConfirm, cityFillCart, cityLogin, type CartLine, type FillResult } from "@/lib/api";
import { amd } from "@/lib/format";
import type { Lang } from "@/lib/i18n";
import { CITY_ACTION } from "@/lib/pluginWidgets";
import { useConnectedPlugins } from "./PluginsContext";

const input = "h-9 min-w-0 flex-1 rounded-row border border-border-strong bg-surface px-3 text-[13px] text-ink outline-none placeholder:text-ink-muted focus:border-ink";
const primary = "inline-flex h-9 shrink-0 items-center justify-center gap-1.5 rounded-full bg-ink px-4 text-[13px] font-medium text-surface transition-opacity hover:opacity-85 disabled:opacity-50";

export function CitySignIn({ lang, onDone }: { lang: Lang; onDone: () => void }) {
  const c = CITY_ACTION[lang];
  const [step, setStep] = useState<"phone" | "code">("phone");
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  const send = async () => {
    setBusy(true);
    setErr("");
    const r = await cityLogin(phone);
    setBusy(false);
    if (!r.ok) return setErr(r.unreachable ? c.unreachable : r.error);
    if (!r.data.ok) return setErr(r.data.error ?? "");
    setStep("code");
  };
  const confirm = async () => {
    setBusy(true);
    setErr("");
    const r = await cityConfirm(phone, code);
    setBusy(false);
    if (!r.ok) return setErr(r.unreachable ? c.unreachable : r.error);
    if (!r.data.ok) return setErr(r.data.error ?? "");
    onDone();
  };

  return (
    <div className="rounded-[14px] bg-surface-raised p-3.5">
      <p className="text-footnote font-medium text-ink">{c.signInTitle}</p>
      <p className="mt-0.5 text-caption leading-snug text-ink-muted">{c.signInHint}</p>
      {step === "phone" ? (
        <form className="mt-2.5 flex gap-2" onSubmit={(e) => { e.preventDefault(); if (phone.trim() && !busy) void send(); }}>
          <input value={phone} onChange={(e) => setPhone(e.target.value)} placeholder={c.phonePh} inputMode="tel" autoComplete="tel" aria-label={c.phonePh} className={input} />
          <button type="submit" disabled={busy || !phone.trim()} className={primary}>{busy ? <Loader2 size={14} className="animate-spin" /> : null}{busy ? c.sending : c.sendCode}</button>
        </form>
      ) : (
        <form className="mt-2.5" onSubmit={(e) => { e.preventDefault(); if (code.trim() && !busy) void confirm(); }}>
          <p className="mb-2 text-caption text-ink-muted">{c.codeSent} {phone} · <button type="button" onClick={() => { setStep("phone"); setCode(""); setErr(""); }} className="underline underline-offset-2 hover:text-ink">{c.back}</button></p>
          <div className="flex gap-2">
            <input value={code} onChange={(e) => setCode(e.target.value)} placeholder={c.codePh} inputMode="numeric" autoComplete="one-time-code" autoFocus aria-label={c.codePh} className={input} />
            <button type="submit" disabled={busy || !code.trim()} className={primary}>{busy ? <Loader2 size={14} className="animate-spin" /> : null}{busy ? c.confirming : c.confirm}</button>
          </div>
        </form>
      )}
      {err ? <p className="mt-2 text-caption break-words text-bad">{err}</p> : null}
    </div>
  );
}

export function CityCartButton({ lines, lang }: { lines: CartLine[]; lang: Lang }) {
  const connected = useConnectedPlugins().includes("yerevan-city");
  const c = CITY_ACTION[lang];
  const [state, setState] = useState<"idle" | "working" | "login">("idle");
  const [res, setRes] = useState<FillResult | null>(null);
  const [err, setErr] = useState("");

  const fill = useCallback(async () => {
    setState("working");
    setErr("");
    const r = await cityFillCart(lines);
    if (!r.ok) {
      setState("idle");
      setErr(r.unreachable ? c.unreachable : r.error === "Connect the Yerevan City plugin first." ? c.needPlugin : r.error);
      return;
    }
    if (r.data.needs_login) {
      setState("login");
      return;
    }
    setRes(r.data);
    setErr(r.data.ok ? "" : r.data.error ?? "");
    setState("idle");
  }, [lines, c]);

  if (!connected || !lines.length) return null;

  return (
    <div className="mt-3 space-y-2.5 border-t border-line pt-3">
      {state === "login" ? (
        <CitySignIn lang={lang} onDone={() => void fill()} />
      ) : res?.ok ? (
        <div className="rounded-[12px] bg-good-bg px-3.5 py-3 text-[13px]">
          <p className="flex items-center gap-1.5 font-medium text-good"><Check size={14} strokeWidth={3} />{res.added.length} {c.addedN}</p>
          {res.missing.length ? <p className="mt-1 text-warn">{res.missing.length} {c.missingN}</p> : null}
          {res.failed.length ? <p className="mt-1 text-bad">{res.failed.length} {c.failedN}</p> : null}
          {res.cart?.totalPrice != null ? (
            <p className="num mt-1.5 text-ink">{c.cartNow}: {amd(res.cart.totalPrice)}{res.cart.deliveryFee != null ? ` + ${amd(res.cart.deliveryFee)}` : ""}</p>
          ) : null}
          <a href="https://yerevan-city.am" target="_blank" rel="noopener noreferrer" className="mt-2 inline-flex items-center gap-1 text-footnote text-ink underline-offset-2 hover:underline">{c.openCart}<ExternalLink size={11} /></a>
        </div>
      ) : (
        <button type="button" onClick={() => void fill()} disabled={state === "working"} className={primary}>
          {state === "working" ? <Loader2 size={14} className="animate-spin" /> : <ShoppingCart size={14} />}
          {state === "working" ? c.adding : `${c.addToCart} (${lines.length})`}
        </button>
      )}
      {err ? <p className="text-caption break-words text-bad">{err}</p> : null}
    </div>
  );
}
