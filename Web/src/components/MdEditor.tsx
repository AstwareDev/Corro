"use client";
import clsx from "clsx";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { continueList, indentList, toggleWrap, type Edit } from "@/lib/mdEdit";
import { liveHtml } from "@/lib/mdLive";

function textOf(el: HTMLElement): string {
  let s = "";
  const walk = (n: Node) => {
    n.childNodes.forEach((c) => {
      if (c.nodeType === 3) s += (c as Text).data;
      else if ((c as HTMLElement).tagName === "BR") {
        if (!(c as HTMLElement).hasAttribute("data-end")) s += "\n";
      } else walk(c);
    });
  };
  walk(el);
  return s;
}

function caretOf(el: HTMLElement): [number, number] | null {
  const sel = window.getSelection();
  if (!sel || !sel.rangeCount || !sel.anchorNode || !sel.focusNode || !el.contains(sel.anchorNode) || !el.contains(sel.focusNode)) return null;
  const at = (node: Node, off: number) => {
    const r = document.createRange();
    r.selectNodeContents(el);
    r.setEnd(node, off);
    return r.toString().length;
  };
  const a = at(sel.anchorNode, sel.anchorOffset), b = at(sel.focusNode, sel.focusOffset);
  return [Math.min(a, b), Math.max(a, b)];
}

function setCaret(el: HTMLElement, text: string, s: number, e: number) {
  const lines = text.split("\n");
  const pos = (off: number): [Node, number] => {
    let i = 0, acc = 0;
    while (i < lines.length - 1 && off > acc + lines[i].length) acc += lines[i++].length + 1;
    const col = off - acc;
    const ln = el.querySelectorAll(":scope > .ln")[i];
    if (!ln) return [el, el.childNodes.length];
    const w = document.createTreeWalker(ln, NodeFilter.SHOW_TEXT);
    let a = 0, n: Node | null;
    while ((n = w.nextNode())) {
      const d = (n as Text).data;
      const eff = d.endsWith("\n") ? d.length - 1 : d.length;
      if (col <= a + eff) return [n, col - a];
      a += eff;
    }
    return [ln, ln.childNodes.length];
  };
  const [sn, so] = pos(s), [en, eo] = pos(e);
  const r = document.createRange();
  r.setStart(sn, so);
  r.setEnd(en, eo);
  const sel = window.getSelection();
  sel?.removeAllRanges();
  sel?.addRange(r);
}

interface Snap { t: string; s: number; e: number }

export function MdEditor({ value, onChange, onSubmit, onFiles, placeholder, label, autoFocus, className, ghost }: {
  value: string; onChange: (v: string) => void; onSubmit: () => void; onFiles?: (files: File[]) => void; placeholder: string; label: string; autoFocus?: boolean; className?: string; ghost?: string[];
}) {
  const el = useRef<HTMLDivElement>(null);
  const ghostKey = ghost?.join("\n") ?? "";
  const [pick, setPick] = useState({ key: "", i: 0 });
  const shown = ghost?.length && !value ? ghost[(pick.key === ghostKey ? pick.i : 0) % ghost.length] : "";
  const shownRef = useRef("");
  useEffect(() => {
    shownRef.current = shown;
  });
  const cur = useRef("");
  const composing = useRef(false);
  const hist = useRef<{ list: Snap[]; i: number; at: number; typing: boolean }>({ list: [{ t: "", s: 0, e: 0 }], i: 0, at: 0, typing: false });
  const onChangeRef = useRef(onChange);
  useEffect(() => {
    onChangeRef.current = onChange;
  });

  const markActive = () => {
    const node = el.current;
    if (!node) return;
    const c = document.activeElement === node ? caretOf(node) : null;
    let from = -1, to = -1;
    if (c) {
      const idx = (off: number) => cur.current.slice(0, off).split("\n").length - 1;
      from = idx(c[0]);
      to = idx(c[1]);
    }
    node.querySelectorAll(":scope > .ln").forEach((l, i) => (i >= from && i <= to ? l.setAttribute("data-on", "") : l.removeAttribute("data-on")));
  };

  const paint = (text: string, caret: [number, number] | null) => {
    const node = el.current!;
    const html = liveHtml(text);
    if (node.innerHTML !== html) node.innerHTML = html;
    cur.current = text;
    if (caret) setCaret(node, text, caret[0], caret[1]);
    markActive();
  };

  const record = (t: string, caret: [number, number], coalesce: boolean) => {
    const h = hist.current, now = Date.now();
    const snap = { t, s: caret[0], e: caret[1] };
    if (coalesce && h.typing && h.i > 0 && now - h.at < 700) h.list[h.i] = snap;
    else {
      h.list = h.list.slice(0, h.i + 1);
      h.list.push(snap);
      if (h.list.length > 200) h.list.shift();
      h.i = h.list.length - 1;
    }
    h.at = now;
    h.typing = coalesce;
  };

  const commit = (text: string, caret: [number, number], coalesce: boolean) => {
    record(text, caret, coalesce);
    paint(text, caret);
    onChangeRef.current(text);
  };

  const sync = () => {
    const node = el.current!;
    const text = textOf(node);
    if (text === cur.current) return;
    commit(text, caretOf(node) ?? [text.length, text.length], true);
  };

  const apply = (x: Edit) => {
    const t = cur.current.slice(0, x.from) + x.text + cur.current.slice(x.to);
    commit(t, [x.selStart, x.selEnd], false);
  };

  const travel = (d: -1 | 1) => {
    const h = hist.current, j = h.i + d;
    if (j < 0 || j >= h.list.length) return;
    h.i = j;
    h.at = 0;
    h.typing = false;
    const s = h.list[j];
    paint(s.t, [s.s, s.e]);
    onChangeRef.current(s.t);
  };

  const accept = () => {
    const text = shownRef.current;
    if (!text) return;
    el.current?.focus();
    commit(text, [text.length, text.length], false);
  };

  const cycle = (d: 1 | -1) => {
    const n = ghost?.length ?? 0;
    if (n > 1) setPick((p) => ({ key: ghostKey, i: ((p.key === ghostKey ? p.i : 0) + d + n) % n }));
  };

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || e.shiftKey || e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
      const a = document.activeElement;
      if ((a && a !== document.body) || !shownRef.current) return;
      e.preventDefault();
      accept();
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useLayoutEffect(() => {
    if (value === cur.current) return;
    paint(value, null);
    hist.current = { list: [{ t: value, s: value.length, e: value.length }], i: 0, at: 0, typing: false };
    if (document.activeElement === el.current && value) setCaret(el.current!, value, value.length, value.length);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  useEffect(() => {
    const node = el.current!;
    if (autoFocus) node.focus();
    const on = () => markActive();
    document.addEventListener("selectionchange", on);
    return () => document.removeEventListener("selectionchange", on);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div
      ref={el}
      role="textbox"
      aria-multiline="true"
      aria-label={label}
      data-placeholder={shown || placeholder}
      data-ghost={shown ? "" : undefined}
      aria-keyshortcuts={shown ? "Tab" : undefined}
      contentEditable="plaintext-only"
      suppressContentEditableWarning
      spellCheck
      className={clsx("md-edit", className)}
      onInput={() => !composing.current && sync()}
      onCompositionStart={() => (composing.current = true)}
      onCompositionEnd={() => {
        composing.current = false;
        sync();
      }}
      onBlur={markActive}
      onBeforeInput={(e) => {
        const t = (e.nativeEvent as InputEvent).inputType;
        if (t === "historyUndo" || t === "historyRedo") {
          e.preventDefault();
          travel(t === "historyUndo" ? -1 : 1);
        } else if (t === "insertFromDrop") e.preventDefault();
      }}
      onPaste={(e) => {
        e.preventDefault();
        const files = [...e.clipboardData.files];
        if (files.length && onFiles) onFiles(files);
        const text = e.clipboardData.getData("text/plain").replace(/\r\n?/g, "\n");
        const c = caretOf(e.currentTarget) ?? [cur.current.length, cur.current.length];
        if (text) apply({ from: c[0], to: c[1], text, selStart: c[0] + text.length, selEnd: c[0] + text.length });
      }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        const [s, en] = caretOf(e.currentTarget) ?? [cur.current.length, cur.current.length];
        const value = cur.current;
        const mod = (e.ctrlKey || e.metaKey) && !e.altKey;
        let x: Edit | null = null;
        if (shownRef.current && !value && !mod && !e.altKey) {
          if (e.key === "Tab" && !e.shiftKey) {
            e.preventDefault();
            accept();
            return;
          }
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            cycle(e.key === "ArrowDown" ? 1 : -1);
            return;
          }
        }
        if (e.key === "Enter" && !e.shiftKey) {
          e.preventDefault();
          onSubmit();
          return;
        }
        if (e.key === "Enter") x = continueList(value, s, en) ?? { from: s, to: en, text: "\n", selStart: s + 1, selEnd: s + 1 };
        else if (e.key === "Tab" && !mod && !e.altKey) x = indentList(value, s, en, e.shiftKey);
        else if (mod && e.key.toLowerCase() === "z") {
          e.preventDefault();
          travel(e.shiftKey ? 1 : -1);
          return;
        } else if (mod && e.key.toLowerCase() === "y") {
          e.preventDefault();
          travel(1);
          return;
        } else if (mod && !e.shiftKey) {
          const mark = e.key === "b" ? "**" : e.key === "i" ? "*" : e.key === "e" ? "`" : null;
          if (mark) x = toggleWrap(value, s, en, mark);
        }
        if (x) {
          e.preventDefault();
          apply(x);
        }
      }}
    />
  );
}
