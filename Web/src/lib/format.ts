export const DRAM = "֏";

export const amd = (n: number | null | undefined): string =>
  n == null || Number.isNaN(n) ? "–" : `${Math.round(n).toLocaleString("en-US")} ${DRAM}`;

export const num = (n: number | null | undefined, digits = 1): string =>
  n == null ? "–" : (Math.round(n * 10 ** digits) / 10 ** digits).toLocaleString("en-US");

export function dateShort(iso: string | null | undefined, locale = "en"): string {
  if (!iso) return "–";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso.slice(0, 10) : d.toLocaleDateString(locale === "hy" ? "hy-AM" : locale === "ru" ? "ru-RU" : "en-GB", { day: "numeric", month: "short", year: "numeric" });
}

export const cx = (...a: (string | false | null | undefined)[]): string => a.filter(Boolean).join(" ");

export const uid = (): string => Math.random().toString(36).slice(2, 10) + Date.now().toString(36).slice(-4);
