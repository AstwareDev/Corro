import type { Lang } from "./i18n";

export interface Privacy { time: boolean; location: boolean }
export interface ChatContext { tz?: string; lang?: Lang; location?: { lat: number; lon: number; acc?: number } }
export type LocStatus = "unknown" | "ok" | "blocked" | "unsupported";

const FRESH_MS = 10 * 60_000;
const WAIT_MS = 2500;

let last: { lat: number; lon: number; acc?: number; at: number } | null = null;
let status: LocStatus = "unknown";
export const locStatus = () => status;

const round3 = (n: number) => Math.round(n * 1000) / 1000;

function ask(): Promise<boolean> {
  return new Promise((resolve) => {
    if (typeof navigator === "undefined" || !navigator.geolocation) {
      status = "unsupported";
      return resolve(false);
    }
    navigator.geolocation.getCurrentPosition(
      (p) => {
        last = { lat: round3(p.coords.latitude), lon: round3(p.coords.longitude), acc: Math.round(p.coords.accuracy), at: Date.now() };
        status = "ok";
        resolve(true);
      },
      (e) => {
        if (e.code === e.PERMISSION_DENIED) status = "blocked";
        resolve(false);
      },
      { enableHighAccuracy: false, timeout: 8000, maximumAge: FRESH_MS },
    );
  });
}

export const requestLocation = () => ask().then(() => status);

async function currentLocation(): Promise<ChatContext["location"]> {
  if (last && Date.now() - last.at < FRESH_MS) return { lat: last.lat, lon: last.lon, acc: last.acc };
  try {
    const perm = await navigator.permissions?.query({ name: "geolocation" as PermissionName });
    if (perm?.state === "denied") {
      status = "blocked";
      return undefined;
    }
  } catch {
  }
  await Promise.race([ask(), new Promise((r) => setTimeout(r, WAIT_MS))]);
  return last ? { lat: last.lat, lon: last.lon, acc: last.acc } : undefined;
}

export async function buildContext(p: Privacy, lang: Lang): Promise<ChatContext | undefined> {
  const out: ChatContext = {};
  try {
    if (p.time) {
      out.tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
      out.lang = lang;
    }
    if (p.location) {
      const l = await currentLocation();
      if (l) out.location = l;
    }
  } catch {
  }
  return out.tz || out.location ? out : undefined;
}

export function describeContext(p: Privacy, lang: Lang, none: string, noPos: string): string {
  const bits: string[] = [];
  if (p.time) {
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
    const now = new Intl.DateTimeFormat(lang === "hy" ? "hy-AM" : lang === "ru" ? "ru-RU" : "en-GB", { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", timeZone: tz }).format(new Date());
    bits.push(now, tz, lang.toUpperCase());
  }
  if (p.location) bits.push(last ? `≈ ${last.lat.toFixed(3)}, ${last.lon.toFixed(3)}` : noPos);
  return bits.length ? bits.join(" · ") : none;
}
