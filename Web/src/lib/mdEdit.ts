export interface Edit { from: number; to: number; text: string; selStart: number; selEnd: number }

const ITEM = /^(\s*)([-*•+]|\d+[.)])\s+(.*)$/;

export function toggleWrap(value: string, s: number, e: number, mark: string): Edit {
  while (s < e && /\s/.test(value[s])) s++;
  while (e > s && /\s/.test(value[e - 1])) e--;
  const n = mark.length;
  const sel = value.slice(s, e);
  const char = mark[0];
  const outside = value.slice(s - n, s) === mark && value.slice(e, e + n) === mark && !(n === 1 && (value[s - 2] === char || value[e + 1] === char));
  if (outside) return { from: s - n, to: e + n, text: sel, selStart: s - n, selEnd: e - n };
  if (sel.length > 2 * n && sel.startsWith(mark) && sel.endsWith(mark)) return { from: s, to: e, text: sel.slice(n, -n), selStart: s, selEnd: e - 2 * n };
  return { from: s, to: e, text: mark + sel + mark, selStart: s + n, selEnd: e + n };
}

function lineAt(value: string, pos: number) {
  const start = value.lastIndexOf("\n", pos - 1) + 1;
  const nl = value.indexOf("\n", pos);
  const end = nl === -1 ? value.length : nl;
  return { start, end, line: value.slice(start, end) };
}

export function continueList(value: string, s: number, e: number): Edit | null {
  const { start, end, line } = lineAt(value, s);
  const m = ITEM.exec(line);
  if (!m) return null;
  const prefix = m[1].length + m[2].length + 1;
  if (s - start < prefix) return null;
  if (!m[3].trim()) return { from: start, to: end, text: "", selStart: start, selEnd: start };
  const num = /^(\d+)([.)])$/.exec(m[2]);
  const marker = num ? `${parseInt(num[1], 10) + 1}${num[2]}` : m[2];
  const text = `\n${m[1]}${marker} `;
  return { from: s, to: e, text, selStart: s + text.length, selEnd: s + text.length };
}

export function indentList(value: string, s: number, e: number, out: boolean): Edit | null {
  const { start, line } = lineAt(value, s);
  if (!ITEM.test(line)) return null;
  if (!out) return { from: start, to: start, text: "  ", selStart: s + 2, selEnd: e + 2 };
  const k = Math.min(2, /^ */.exec(line)![0].length);
  return k ? { from: start, to: start + k, text: "", selStart: Math.max(start, s - k), selEnd: Math.max(start, e - k) } : null;
}
