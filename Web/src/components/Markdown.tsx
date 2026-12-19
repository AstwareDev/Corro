"use client";
import { memo, useEffect, useRef, type ReactNode } from "react";

interface Ctx {
  n: number;
  seen: number;
  fresh: boolean;
}

const Word = memo(function Word({ text, delay, fresh }: { text: string; delay: number; fresh: boolean }) {
  const anim = useRef<number | null | undefined>(undefined);
  if (anim.current === undefined) anim.current = fresh ? delay : null;
  return anim.current === null ? (
    <span>{text}</span>
  ) : (
    <span className="corro-w" style={{ animationDelay: `${anim.current}ms` }}>
      {text}
    </span>
  );
}, (a, b) => a.text === b.text);

const STAGGER = 32;
const MAX_DELAY = 700;

function words(text: string, ctx: Ctx, key: string): ReactNode[] {
  return text.split(/(\s+)/).map((tok, i) => {
    if (!tok || /^\s+$/.test(tok)) return tok;
    const idx = ctx.n++;
    const fresh = ctx.fresh && idx >= ctx.seen;
    return <Word key={`${key}.${i}`} text={tok} fresh={fresh} delay={Math.min(MAX_DELAY, Math.max(0, idx - ctx.seen) * STAGGER)} />;
  });
}

const INLINE =
  /(`[^`\n]+`)|(\*\*\*[^*\n]+?\*\*\*)|(\*\*[^\n]+?\*\*)|(\*[^*\s][^*\n]*?\*(?![*\w]))|(~~[^\n]+?~~)|(\[[^\]\n]+\]\(https?:\/\/[^)\s]+\))|(https?:\/\/[^\s<)\]]+[^\s<).,;:!?\]])/g;

function inline(s: string, ctx: Ctx, key: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  let m: RegExpExecArray | null;
  const re = new RegExp(INLINE.source, "g");
  while ((m = re.exec(s))) {
    if (m.index > last) out.push(...words(s.slice(last, m.index), ctx, `${key}t${last}`));
    const tok = m[0];
    const k = `${key}m${m.index}`;
    if (m[1]) out.push(<code key={k}>{words(tok.slice(1, -1), ctx, k)}</code>);
    else if (m[2]) out.push(<strong key={k}><em>{inline(tok.slice(3, -3), ctx, k)}</em></strong>);
    else if (m[3]) out.push(<strong key={k}>{inline(tok.slice(2, -2), ctx, k)}</strong>);
    else if (m[4]) out.push(<em key={k}>{inline(tok.slice(1, -1), ctx, k)}</em>);
    else if (m[5]) out.push(<del key={k}>{inline(tok.slice(2, -2), ctx, k)}</del>);
    else if (m[6]) {
      const mm = /^\[([^\]]+)\]\((.+)\)$/.exec(tok)!;
      out.push(
        <a key={k} href={mm[2]} target="_blank" rel="noopener noreferrer">
          {inline(mm[1], ctx, k)}
        </a>,
      );
    } else
      out.push(
        <a key={k} href={tok} target="_blank" rel="noopener noreferrer">
          {words(tok.replace(/^https?:\/\/(www\.)?/, ""), ctx, k)}
        </a>,
      );
    last = m.index + tok.length;
  }
  if (last < s.length) out.push(...words(s.slice(last), ctx, `${key}t${last}`));
  return out;
}

function lines(s: string, ctx: Ctx, key: string): ReactNode[] {
  return s.split("\n").flatMap((l, i) => (i ? [<br key={`${key}b${i}`} />, ...inline(l, ctx, `${key}l${i}`)] : inline(l, ctx, `${key}l${i}`)));
}

const FENCE = /^\s*```\s*([\w+-]*)\s*$/;
const HEADING = /^(#{1,6})\s+(.*?)\s*#*\s*$/;
const RULE = /^\s*([-*_])(?:\s*\1){2,}\s*$/;
const QUOTE = /^\s*>\s?(.*)$/;
const ITEM = /^(\s*)([-*•+]|\d+[.)])\s+(.*)$/;
const TABLE_SEP = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;

interface ListItem { text: string; children: List | null }
interface List { ordered: boolean; start: number; items: ListItem[] }

type Block =
  | { t: "p"; text: string }
  | { t: "h"; level: number; text: string }
  | { t: "code"; lang: string; text: string }
  | { t: "quote"; text: string }
  | { t: "rule" }
  | { t: "list"; list: List }
  | { t: "table"; head: string[]; align: ("left" | "center" | "right" | undefined)[]; rows: string[][] };

const cells = (l: string) => l.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

function parseList(src: string[], from: number): { list: List; next: number } {
  const first = ITEM.exec(src[from])!;
  const base = first[1].length;
  const list: List = { ordered: /\d/.test(first[2]), start: parseInt(first[2]) || 1, items: [] };
  let i = from;
  while (i < src.length) {
    const m = ITEM.exec(src[i]);
    if (m) {
      const ind = m[1].length;
      if (ind < base) break;
      if (ind <= base + 1 && /\d/.test(m[2]) !== list.ordered) break;
      if (ind > base + 1 && list.items.length) {
        const sub = parseList(src, i);
        list.items[list.items.length - 1].children = sub.list;
        i = sub.next;
        continue;
      }
      list.items.push({ text: m[3], children: null });
      i++;
    } else if (src[i].trim() && /^\s{2,}\S/.test(src[i]) && list.items.length) {
      list.items[list.items.length - 1].text += "\n" + src[i].trim();
      i++;
    } else break;
  }
  return { list, next: i };
}

function parse(text: string): Block[] {
  const src = text.replace(/\r\n?/g, "\n").split("\n");
  const blocks: Block[] = [];
  let para: string[] = [];
  const flushPara = () => {
    if (para.length) blocks.push({ t: "p", text: para.join("\n") });
    para = [];
  };
  for (let i = 0; i < src.length; ) {
    const line = src[i];
    let m: RegExpExecArray | null;
    if ((m = FENCE.exec(line))) {
      flushPara();
      const body: string[] = [];
      i++;
      while (i < src.length && !FENCE.test(src[i])) body.push(src[i++]);
      i++;
      blocks.push({ t: "code", lang: m[1], text: body.join("\n") });
    } else if (!line.trim()) {
      flushPara();
      i++;
    } else if ((m = HEADING.exec(line))) {
      flushPara();
      blocks.push({ t: "h", level: m[1].length, text: m[2] });
      i++;
    } else if (RULE.test(line) && !ITEM.test(line)) {
      flushPara();
      blocks.push({ t: "rule" });
      i++;
    } else if (QUOTE.test(line)) {
      flushPara();
      const q: string[] = [];
      while (i < src.length && QUOTE.test(src[i])) q.push(QUOTE.exec(src[i++])![1]);
      blocks.push({ t: "quote", text: q.join("\n") });
    } else if (line.includes("|") && i + 1 < src.length && TABLE_SEP.test(src[i + 1]) && src[i + 1].includes("-")) {
      flushPara();
      const head = cells(line);
      const align = cells(src[i + 1]).map((c) => (c.startsWith(":") && c.endsWith(":") ? "center" : c.endsWith(":") ? "right" : c.startsWith(":") ? "left" : undefined));
      i += 2;
      const rows: string[][] = [];
      while (i < src.length && src[i].trim() && src[i].includes("|")) rows.push(cells(src[i++]));
      blocks.push({ t: "table", head, align, rows });
    } else if (ITEM.test(line)) {
      flushPara();
      const { list, next } = parseList(src, i);
      blocks.push({ t: "list", list });
      i = next;
    } else {
      para.push(line.trim());
      i++;
    }
  }
  flushPara();
  return blocks;
}

function renderList(l: List, ctx: Ctx, key: string): ReactNode {
  const items = l.items.map((it, i) => (
    <li key={i}>
      {lines(it.text, ctx, `${key}.${i}`)}
      {it.children ? renderList(it.children, ctx, `${key}.${i}c`) : null}
    </li>
  ));
  return l.ordered ? (
    <ol key={key} start={l.start !== 1 ? l.start : undefined}>
      {items}
    </ol>
  ) : (
    <ul key={key}>{items}</ul>
  );
}

function renderBlock(b: Block, ctx: Ctx, i: number): ReactNode {
  const key = `b${i}`;
  switch (b.t) {
    case "p":
      return <p key={key}>{lines(b.text, ctx, key)}</p>;
    case "h": {
      const Tag = (`h${Math.min(4, b.level + 1)}` as "h2" | "h3" | "h4");
      return <Tag key={key}>{inline(b.text, ctx, key)}</Tag>;
    }
    case "code":
      return (
        <pre key={key}>
          {b.lang ? <span className="corro-lang">{b.lang}</span> : null}
          <code>{b.text}</code>
        </pre>
      );
    case "quote":
      return <blockquote key={key}>{lines(b.text, ctx, key)}</blockquote>;
    case "rule":
      return <hr key={key} />;
    case "list":
      return renderList(b.list, ctx, key);
    case "table":
      return (
        <div key={key} className="corro-table scroll-thin">
          <table>
            <thead>
              <tr>
                {b.head.map((c, j) => (
                  <th key={j} style={{ textAlign: b.align[j] }}>
                    {inline(c, ctx, `${key}h${j}`)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {b.rows.map((r, ri) => (
                <tr key={ri}>
                  {b.head.map((_, j) => (
                    <td key={j} style={{ textAlign: b.align[j] }}>
                      {inline(r[j] ?? "", ctx, `${key}r${ri}c${j}`)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
  }
}

const holdBack = (s: string) => (/\s$/.test(s) ? s : s.replace(/\S+$/, ""));

const BlockView = memo(
  function BlockView({ b, i, seen, fresh, report }: { b: Block; sig: string; i: number; seen: number; fresh: boolean; report: (i: number, n: number) => void }) {
    const ctx: Ctx = { n: 0, seen, fresh };
    const node = renderBlock(b, ctx, i);
    const total = ctx.n;
    useEffect(() => report(i, total));
    return node;
  },
  (a, b) => a.sig === b.sig && a.seen === b.seen && a.fresh === b.fresh && a.i === b.i,
);

export function Markdown({ text, streaming = false, animate = false, onInk = false }: { text: string; streaming?: boolean; animate?: boolean; onInk?: boolean }) {
  const seen = useRef<number[]>([]);
  const everLive = useRef(false);
  if (animate) everLive.current = true;
  const report = useRef((i: number, n: number) => {
    seen.current[i] = n;
  }).current;

  const blocks = parse(streaming ? holdBack(text) : text);
  return (
    <div className={onInk ? "prose-corro prose-on-ink" : "prose-corro"}>
      {blocks.map((b, i) => (
        <BlockView key={i} b={b} sig={JSON.stringify(b)} i={i} seen={seen.current[i] ?? 0} fresh={everLive.current} report={report} />
      ))}
    </div>
  );
}
