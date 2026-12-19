export type MascotMode = "idle" | "follow" | "working" | "success" | "confused" | "sleep" | "wave" | "drag" | "teleport";
export interface MascotInstance {
  mode: MascotMode;
  setMode(m: MascotMode): void;
  setChip(label: string | null): void;
  poke(): void;
  destroy(): void;
}
declare global {
  interface Window {
    Corro?: { create(el: HTMLElement, opts?: { mode?: MascotMode; interactive?: boolean; chip?: string | null }): MascotInstance };
  }
}
