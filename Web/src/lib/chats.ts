import type { ChatMessage, StreamEvent, ToolRun } from "./api";
import { fullFor } from "./attach";
import { uid } from "./format";

export interface Chat {
  id: string;
  title: string;
  updatedAt: number;
  messages: ChatMessage[];
}

const KEY = "corro.chats.v1";

export function loadChats(): Chat[] {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "[]") as Chat[];
    return raw.map((c) => ({ ...c, messages: c.messages.map((m) => (m.pending ? { ...m, pending: false, error: m.error ?? "Interrupted" } : m)) }));
  } catch {
    return [];
  }
}

export function saveChats(chats: Chat[]): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(chats.slice(0, 60)));
  } catch {
  }
}

export const newChat = (): Chat => ({ id: uid(), title: "", updatedAt: Date.now(), messages: [] });

export const titleFrom = (text: string): string => {
  const t = text.replace(/\s+/g, " ").trim();
  return t.length > 48 ? t.slice(0, 47).trimEnd() + "…" : t;
};

export const toApi = (messages: ChatMessage[]) => {
  const ok = messages.filter((m) => !m.pending && !m.error && m.content.trim());
  return ok.map((m, i) => {
    const imgs = m.role === "user" && i === ok.length - 1 ? (fullFor(m.id) ?? m.images) : undefined;
    return { role: m.role, content: m.content, ...(imgs?.length ? { images: imgs } : {}) };
  });
};

export function askedOf(m: ChatMessage | undefined): { question: string; options: string[] } | null {
  if (!m || m.role !== "assistant" || m.pending || m.error) return null;
  const r = (m.tools ?? []).find((x) => x.name === "ask_user" && x.state === "done" && x.result?.ok && x.result.question);
  return r ? { question: String(r.result.question), options: Array.isArray(r.result.options) ? r.result.options.map(String) : [] } : null;
}

export function applyEvent(m: ChatMessage, e: StreamEvent): ChatMessage {
  const tools = m.tools ?? [];
  const patch = (id: string, f: (t: ToolRun) => ToolRun) => tools.map((t) => (t.id === id ? f(t) : t));
  switch (e.type) {
    case "thinking":
      return { ...m, thinking: (m.thinking ?? "") + e.text };
    case "text":
      return { ...m, content: m.content + e.text, notice: undefined };
    case "replace":
      return { ...m, content: e.text, notice: undefined };
    case "tool_start":
      return { ...m, notice: undefined, tools: [...tools, { id: e.id, name: e.name, argsRaw: "", state: "running" }] };
    case "tool_args":
      return { ...m, tools: patch(e.id, (t) => ({ ...t, argsRaw: t.argsRaw + e.delta })) };
    case "tool_result": {
      const known = tools.some((t) => t.id === e.id);
      const run: ToolRun = { id: e.id, name: e.name, argsRaw: "", args: e.args, result: e.result, ms: e.ms, state: "done" };
      return { ...m, tools: known ? patch(e.id, (t) => ({ ...t, ...run, argsRaw: t.argsRaw })) : [...tools, run] };
    }
    case "notice":
      return { ...m, notice: e.message };
    case "done":
      return { ...m, content: e.reply || m.content, ms: e.ms, pending: false, notice: undefined };
    case "error":
      return { ...m, error: e.message, pending: false, notice: undefined };
    default:
      return m;
  }
}
