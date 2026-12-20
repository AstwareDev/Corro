export const API = (process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:4000").replace(/\/+$/, "");

export function apiFetch(url: string, init: RequestInit = {}): Promise<Response> {
  const headers = new Headers(init.headers);
  if (!/^https?:\/\/(localhost|127\.0\.0\.1)(:|\/|$)/.test(API)) headers.set("ngrok-skip-browser-warning", "1");
  return fetch(url, { ...init, headers });
}

import type { ChatContext } from "./context";

export type Role = "user" | "assistant";

export type Speed = "standard" | "ultrafast";
export type Effort = "off" | "low" | "high" | "max";
export interface RunOpts { speed: Speed; effort: Effort; research: boolean }

export interface ToolRun {
  id: string;
  name: string;
  argsRaw: string;
  args?: Record<string, unknown>;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  result?: any;
  ms?: number;
  state: "running" | "done";
}

export interface ChatMessage {
  id: string;
  role: Role;
  content: string;
  images?: string[];
  thinking?: string;
  tools?: ToolRun[];
  notice?: string;
  error?: string;
  ms?: number;
  pending?: boolean;
}

export type StreamEvent =
  | { type: "step"; n: number }
  | { type: "thinking"; text: string }
  | { type: "text"; text: string }
  | { type: "replace"; text: string }
  | { type: "tool_start"; id: string; name: string }
  | { type: "tool_args"; id: string; delta: string }
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  | { type: "tool_result"; id: string; name: string; args: Record<string, unknown>; result: any; ms: number }
  | { type: "notice"; message: string }
  | { type: "done"; reply: string; steps: number; ms: number }
  | { type: "error"; message: string };

export async function streamChat(
  messages: { role: Role; content: string; images?: string[] }[],
  opts: RunOpts & { signal: AbortSignal; context?: ChatContext; plugins?: string[] },
  onEvent: (e: StreamEvent) => void,
): Promise<void> {
  const res = await apiFetch(`${API}/api/chat/stream`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ messages, speed: opts.speed, effort: opts.effort, research: opts.research, ...(opts.plugins?.length ? { plugins: opts.plugins } : {}), ...(opts.context ? { context: opts.context } : {}) }),
    signal: opts.signal,
  });
  if (!res.ok || !res.body) {
    const body = await res.text().catch(() => "");
    throw new Error(body || `Server answered HTTP ${res.status}`);
  }
  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buf = "";
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    buf += decoder.decode(value, { stream: true });
    let i: number;
    while ((i = buf.indexOf("\n\n")) >= 0) {
      const frame = buf.slice(0, i);
      buf = buf.slice(i + 2);
      const data = frame.split("\n").filter((l) => l.startsWith("data:")).map((l) => l.slice(5).trim()).join("");
      if (!data) continue;
      try {
        onEvent(JSON.parse(data) as StreamEvent);
      } catch {
      }
    }
  }
}

export async function fetchSuggestions(messages: { role: Role; content: string }[], lang: string, signal: AbortSignal): Promise<string[]> {
  try {
    const r = await apiFetch(`${API}/api/suggest`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ messages, lang }), signal });
    if (!r.ok) return [];
    const j = (await r.json()) as { suggestions?: unknown };
    return Array.isArray(j.suggestions) ? j.suggestions.filter((s): s is string => typeof s === "string" && !!s.trim()).slice(0, 3) : [];
  } catch {
    return [];
  }
}

export async function reportTaxiPrice(q: { class: string; km: number; km_out: number; minutes: number; base_amd: number; price_amd: number; traffic?: string }): Promise<boolean> {
  try {
    const r = await apiFetch(`${API}/api/taxi/quote`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(q) });
    return r.ok;
  } catch {
    return false;
  }
}

export async function health(): Promise<{ ok: boolean; products?: number; speeds?: Speed[]; voice?: boolean } | null> {
  try {
    const r = await apiFetch(`${API}/api/health`, { cache: "no-store" });
    return r.ok ? await r.json() : null;
  } catch {
    return null;
  }
}

export type PluginStatus = "off" | "connecting" | "connected" | "error";
export interface PluginInfo { id: string; status: PluginStatus; tools: { name: string; description: string }[]; error?: string }

export async function pluginsList(): Promise<PluginInfo[] | null> {
  try {
    const r = await apiFetch(`${API}/api/plugins`, { cache: "no-store" });
    return r.ok ? ((await r.json()) as { plugins: PluginInfo[] }).plugins : null;
  } catch {
    return null;
  }
}

export async function pluginAction(id: string, action: "connect" | "disconnect"): Promise<PluginInfo | null> {
  try {
    const r = await apiFetch(`${API}/api/plugins/${encodeURIComponent(id)}/${action}`, { method: "POST" });
    return r.ok ? ((await r.json()) as PluginInfo) : null;
  } catch {
    return null;
  }
}

export interface CartLine { productId: number; count?: number; grams?: number }
export interface FillResult {
  ok: boolean; needs_login?: boolean; error?: string;
  added: CartLine[]; missing: { productId: number; availableCount?: number; availableWeight?: number }[]; failed: { productId: number; error: string }[];
  cart?: { totalPrice?: number; deliveryFee?: number; items?: { id: number; name?: string; price?: number; count?: number; weight?: number; isKilogram?: boolean }[]; address?: { street?: string; city?: string } | null };
}

async function cityCall<T>(path: string, body?: unknown): Promise<{ ok: true; data: T } | { ok: false; error: string; unreachable?: boolean }> {
  try {
    const r = await apiFetch(`${API}/api/plugins/yerevan-city/${path}`, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    return r.ok ? { ok: true, data: j as T } : { ok: false, error: String((j as { error?: string }).error ?? `HTTP ${r.status}`) };
  } catch {
    return { ok: false, error: "unreachable", unreachable: true };
  }
}
export const cityStatus = () => cityCall<{ connected: boolean; signedIn: boolean; error?: string }>("session");
export const cityLogin = (phone: string) => cityCall<{ ok: boolean; error?: string }>("login", { phone });
export const cityConfirm = (phone: string, code: string) => cityCall<{ ok: boolean; error?: string }>("login/confirm", { phone, code });
export const cityFillCart = (items: CartLine[]) => cityCall<FillResult>("cart", { items });
