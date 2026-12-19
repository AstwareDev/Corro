"use client";
import { useEffect, useState, useSyncExternalStore } from "react";
import { API, apiFetch, health } from "./api";

export type SpeechPhase = "idle" | "loading" | "playing" | "error";
interface Snapshot { id: string | null; phase: SpeechPhase }

const MAX_CLIPS = 10;
const clips = new Map<string, string>();
const listeners = new Set<() => void>();
let snap: Snapshot = { id: null, phase: "idle" };
let audio: HTMLAudioElement | null = null;
let controller: AbortController | null = null;
let errorTimer: ReturnType<typeof setTimeout> | undefined;

function publish(next: Snapshot) {
  snap = next;
  listeners.forEach((l) => l());
}

function release() {
  controller?.abort();
  controller = null;
  if (audio) {
    audio.onended = null;
    audio.onerror = null;
    audio.pause();
    audio.removeAttribute("src");
    audio = null;
  }
}

function stop() {
  clearTimeout(errorTimer);
  release();
  publish({ id: null, phase: "idle" });
}

function fail(id: string) {
  release();
  publish({ id, phase: "error" });
  clearTimeout(errorTimer);
  errorTimer = setTimeout(() => {
    if (snap.id === id && snap.phase === "error") publish({ id: null, phase: "idle" });
  }, 3000);
}

function keep(key: string, url: string) {
  clips.set(key, url);
  while (clips.size > MAX_CLIPS) {
    const [oldKey, oldUrl] = clips.entries().next().value as [string, string];
    clips.delete(oldKey);
    if (!audio || audio.src !== oldUrl) URL.revokeObjectURL(oldUrl);
  }
}

export async function toggleSpeech(id: string, text: string, lang: string) {
  if (snap.id === id && (snap.phase === "loading" || snap.phase === "playing")) {
    stop();
    return;
  }
  stop();
  const ctl = new AbortController();
  controller = ctl;
  publish({ id, phase: "loading" });
  try {
    const key = `${lang}|${text}`;
    let url = clips.get(key);
    if (!url) {
      const r = await apiFetch(`${API}/api/tts`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ text, lang }), signal: ctl.signal });
      if (!r.ok) throw new Error(`voice ${r.status}`);
      url = URL.createObjectURL(await r.blob());
      keep(key, url);
    }
    if (ctl.signal.aborted) return;
    const a = new Audio(url);
    audio = a;
    a.onended = () => {
      if (audio === a) stop();
    };
    a.onerror = () => {
      if (audio === a) fail(id);
    };
    await a.play();
    if (audio === a && !ctl.signal.aborted) publish({ id, phase: "playing" });
  } catch {
    if (!ctl.signal.aborted) fail(id);
  }
}

export function stopSpeech(id: string) {
  if (snap.id === id) stop();
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => {
    listeners.delete(cb);
  };
}

export function useSpeech(id: string): SpeechPhase {
  return useSyncExternalStore(subscribe, () => (snap.id === id ? snap.phase : "idle"), () => "idle" as SpeechPhase);
}

let available: Promise<boolean> | null = null;

export function useVoiceAvailable(): boolean {
  const [ok, setOk] = useState(false);
  useEffect(() => {
    let live = true;
    available ??= health().then((h) => h?.voice === true);
    void available.then((v) => {
      if (live) setOk(v);
    });
    return () => {
      live = false;
    };
  }, []);
  return ok;
}
