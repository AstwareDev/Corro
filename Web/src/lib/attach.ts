export const MAX_PHOTOS = 3;
const TYPES = ["image/jpeg", "image/png", "image/webp", "image/heic", "image/heif"];

export interface Photo { id: string; full: string; thumb: string }

export const isPhoto = (f: File) => TYPES.includes(f.type) || /\.(jpe?g|png|webp|heic|heif)$/i.test(f.name);

function load(file: File): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => { URL.revokeObjectURL(url); resolve(img); };
    img.onerror = () => { URL.revokeObjectURL(url); reject(new Error("unreadable image")); };
    img.src = url;
  });
}

function encode(img: HTMLImageElement, side: number, quality: number): string {
  const k = Math.min(1, side / Math.max(img.naturalWidth, img.naturalHeight));
  const w = Math.max(1, Math.round(img.naturalWidth * k)), h = Math.max(1, Math.round(img.naturalHeight * k));
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d")!;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, w, h);
  g.drawImage(img, 0, 0, w, h);
  return c.toDataURL("image/jpeg", quality);
}

export async function toPhoto(file: File): Promise<Photo> {
  const img = await load(file);
  return { id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`, full: encode(img, 1600, 0.82), thumb: encode(img, 320, 0.7) };
}

const full = new Map<string, string[]>();
export const rememberFull = (messageId: string, urls: string[]) => void full.set(messageId, urls);
export const fullFor = (messageId: string): string[] | undefined => full.get(messageId);
