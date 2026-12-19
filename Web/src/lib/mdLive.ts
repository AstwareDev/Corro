const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const mk = (s: string) => `<span class="mk">${esc(s)}</span>`;

const INLINE =
  /(`[^`\n]+`)|(\*\*\*[^*\n]+?\*\*\*)|(\*\*[^\n]+?\*\*)|(\*[^*\s][^*\n]*?\*(?![*\w]))|(~~[^\n]+?~~)|(\[[^\]\n]+\]\(https?:\/\/[^)\s]+\))|(https?:\/\/[^\s<)\]]+[^\s<).,;:!?\]])/g;

function inline(s: string): string {
  let out = "";
  let last = 0;
  const re = new RegExp(INLINE.source, "g");
  let m: RegExpExecArray | null;
  while ((m = re.exec(s))) {
    out += esc(s.slice(last, m.index));
    const t = m[0];
    if (m[1]) out += `${mk("`")}<code class="c">${esc(t.slice(1, -1))}</code>${mk("`")}`;
    else if (m[2]) out += `${mk("***")}<span class="b i">${inline(t.slice(3, -3))}</span>${mk("***")}`;
    else if (m[3]) out += `${mk("**")}<span class="b">${inline(t.slice(2, -2))}</span>${mk("**")}`;
    else if (m[4]) out += `${mk("*")}<span class="i">${inline(t.slice(1, -1))}</span>${mk("*")}`;
    else if (m[5]) out += `${mk("~~")}<span class="s">${inline(t.slice(2, -2))}</span>${mk("~~")}`;
    else if (m[6]) {
      const mm = /^\[([^\]]+)\]\((.+)\)$/.exec(t)!;
      out += `${mk("[")}<span class="lk">${inline(mm[1])}</span>${mk(`](${mm[2]})`)}`;
    } else out += `<span class="lk">${esc(t)}</span>`;
    last = m.index + t.length;
  }
  return out + esc(s.slice(last));
}

const FENCE = /^\s*```/;
const HEADING = /^(#{1,6})(\s+)(.*)$/;
const QUOTE = /^(\s*>\s?)(.*)$/;
const ITEM = /^(\s*)([-*•+]|\d+[.)])(\s+)(.*)$/;
const RULE = /^\s*([-*_])(?:\s*\1){2,}\s*$/;

function line(l: string, st: { fence: boolean }): string {
  if (FENCE.test(l)) {
    st.fence = !st.fence;
    return `<span class="fence">${esc(l)}</span>`;
  }
  if (st.fence) return `<span class="cd">${esc(l)}</span>`;
  let m: RegExpExecArray | null;
  if ((m = HEADING.exec(l))) return `${mk(m[1] + m[2])}<span class="h h${Math.min(3, m[1].length)}">${inline(m[3])}</span>`;
  if (RULE.test(l)) return `<span class="fence">${esc(l)}</span>`;
  if ((m = ITEM.exec(l))) {
    const ul = /[-*•+]/.test(m[2]);
    return `${esc(m[1])}<span class="${ul ? "li-ul" : "li-ol"}">${esc(m[2])}</span>${esc(m[3])}${inline(m[4])}`;
  }
  if ((m = QUOTE.exec(l))) return `${mk(m[1])}<span class="q">${inline(m[2])}</span>`;
  return inline(l);
}

export function liveHtml(text: string): string {
  if (!text) return "";
  const st = { fence: false };
  const ls = text.split("\n");
  const body = ls.map((l, i) => `<span class="ln">${line(l, st)}${i < ls.length - 1 ? "\n" : ""}</span>`).join("");
  return ls[ls.length - 1] === "" ? `${body}<br data-end>` : body;
}
