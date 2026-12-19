(() => {
'use strict';
const NS = 'http://www.w3.org/2000/svg';
let UID = 0;

const CSS = `
.corro{--c-body-a:#FFFFFF;--c-body-b:#E3E3DE;--c-limb:#F4F4F1;--c-foot:#E9E9E5;--c-lid:#EEEEEB;--c-out:#121A1D;
--c-sclera:#121A1D;--c-pupil:#26343A;--c-hi:#fff;--c-face:#121A1D;--c-rim:#fff;--c-fx:#121A1D;--c-fxp:#FAFAF7;
--c-shadow:rgba(18,26,29,.15);display:block;position:relative;-webkit-tap-highlight-color:transparent;outline:none;user-select:none;-webkit-user-select:none}
[data-theme="dark"] .corro,.corro[data-theme="dark"]{--c-out:#050809;--c-fx:#FAFAF7;--c-fxp:#121A1D;--c-shadow:rgba(0,0,0,.55)}
.corro svg{display:block;width:100%;height:auto;overflow:visible}
.corro.is-interactive{cursor:pointer}
.corro:focus-visible svg{outline:2px solid currentColor;outline-offset:6px;border-radius:12px}
.c-limb{stroke:var(--c-limb);fill:none;stroke-linecap:round}
.c-out{stroke:var(--c-out);fill:none;stroke-linecap:round;stroke-linejoin:round}
.c-foot{fill:var(--c-foot);stroke:var(--c-out);stroke-width:4.5}.c-lid{fill:var(--c-lid)}.c-sclera{fill:var(--c-sclera)}
.c-pupil{fill:var(--c-pupil)}.c-hi{fill:var(--c-hi)}
.c-face{fill:var(--c-face);stroke:var(--c-face);stroke-linejoin:round;stroke-linecap:round}
.c-faceS{fill:none;stroke:var(--c-face);stroke-linecap:round;stroke-linejoin:round}
.c-faceF{fill:var(--c-face)}
.c-rim{fill:none;stroke:var(--c-rim);stroke-linecap:round}
.c-shadow{fill:var(--c-shadow)}
.c-fxf{fill:var(--c-fx)}.c-fxs{fill:none;stroke:var(--c-fx);stroke-linecap:round;stroke-linejoin:round}
.c-fxp{fill:var(--c-fxp)}.c-fxt{fill:var(--c-fx)}.c-fxpt{fill:var(--c-fxp)}
.c-bub{fill:#fff;stroke:#121A1D}.c-bubt{fill:#121A1D}
.c-badge{fill:var(--c-fxp);stroke:var(--c-fx)}
.c-pg{fill:none;stroke-linecap:round}
.c-txt{font-family:"Segoe UI","Noto Sans Armenian","Helvetica Neue",Arial,sans-serif;font-weight:800;text-anchor:middle}
`;

const MARK = 'M85.61 1.79H93.51V137.46L104.26 92.49L111.95 94.32L101.2 139.25L172.08 0L179.12 3.58L108.23 142.86L123.58 124.87L129.59 130L95.9 169.49L95.05 168.77L94.18 170.47L89.56 168.12L84.94 170.47L84.07 168.77L83.22 169.49L49.53 130L55.54 124.87L70.89 142.86L0 3.58L7.04 0L77.91 139.25L67.17 94.32L74.85 92.49L85.61 137.46Z';
const SPARK = 'M0-1Q.16-.16 1 0Q.16.16 0 1Q-.16.16-1 0Q-.16-.16 0-1Z';

const TP_CYCLE = 4.8, TP_POP = 0.74;
const POP_Y = 215, POP_TOP = 62, POP_BOT = 334;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const rand = (a, b) => a + Math.random() * (b - a);
const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const easeOutBack = t => { t = clamp(t, 0, 1) - 1; return 1 + 2.7 * t * t * t + 1.7 * t * t; };
const mk = (tag, attrs, parent) => {
  const e = document.createElementNS(NS, tag);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(e);
  return e;
};

class Spring {
  constructor(v, k = 220, d = 22) { this.v = v; this.t = v; this.vel = 0; this.k = k; this.d = d; }
  step(dt) { if (!isFinite(this.t)) this.t = 0; if (!isFinite(this.v) || !isFinite(this.vel)) { this.v = this.t; this.vel = 0; }
    this.vel += (this.k * (this.t - this.v) - this.d * this.vel) * dt; this.v += this.vel * dt; }
}

const ACTS = {
  hop: {
    dur: 1.25,
    start(c) { c.hop(610); c.after(110, () => c.burst(200 + c.p.x.v, 66 - c.jy, 7, 64)); },
    tick(c, s) {
      const P = c.p, air = s > 0.1 && s < 0.88;
      P.happy.t = air ? 1 : 0; P.mo.t = air ? 24 : 6; P.mc.t = air ? 12 : 10; P.mw.t = air ? 22 : 17;
      P.cheek.t = 1; P.armL.t = P.armR.t = air ? 158 : 55; P.lx.t = 0; P.ly.t = 0;
      if (!c.act.landed && s > 0.2 && c.jy === 0) { c.act.landed = true; c.burst(200 + P.x.v, 330, 4, 70, true); }
    },
  },
  startle: {
    dur: 1.6,
    start(c) { c.hop(430); c.glyph('!', 262, 46); },
    tick(c, s) {
      const P = c.p;
      if (s < 0.8) {
        P.eyeS.t = 1.2; P.pup.t = 0.55; P.mo.t = 28; P.mw.t = 9; P.mc.t = -8;
        P.armL.t = P.armR.t = 132; P.lx.t = 0; P.ly.t = 0; P.rot.t = Math.sin(s * 40) * 3 * (1 - s);
      } else {
        P.lx.t = 0.75; P.ly.t = 0.4; P.cheek.t = 1; P.mc.t = 10; P.mw.t = 13; P.armL.t = P.armR.t = 42;
        P.top.t = s > 0.95 && s < 1.07 ? 1 : 0;
      }
    },
  },
  giggle: {
    dur: 1.5,
    start(c) { c.after(60, () => c.burst(200, 120, 3, 80)); c.after(520, () => c.burst(200, 120, 3, 80)); },
    tick(c, s) {
      const P = c.p; if (s > 1.15) return;
      const env = 1 - s / 1.15, w = s * 30;
      c.drive('rot', 8 * env * Math.sin(w));
      c.drive('armL', 112 + 38 * env * Math.sin(w * 0.8));
      c.drive('armR', 112 + 38 * env * Math.sin(w * 0.8 + Math.PI));
      c.drive('sy', 1 + 0.05 * env * Math.sin(w * 1.1));
      P.happy.t = 1; P.mo.t = 20; P.mc.t = 12; P.mw.t = 20; P.cheek.t = 1; P.lx.t = 0; P.ly.t = 0;
    },
  },
  curious: {
    dur: 0.9,
    start(c) { c.hop(300); },
    tick(c, s) { c.p.eyeS.t = 1.1; c.p.pup.t = 1.15; c.p.mc.t = 9; c.p.mw.t = 15; c.p.lx.t = 0; c.p.ly.t = -0.1; },
  },
  yawn: {
    dur: 2.6,
    tick(c, s) {
      const P = c.p, k = Math.pow(Math.max(0, Math.sin(Math.PI * Math.min(s, 2.6) / 2.6)), 0.6);
      P.top.t = 0.8 * k; P.mo.t = 34 * k; P.mw.t = 13 + 3 * k; P.mc.t = 2; P.armL.t = P.armR.t = 30 + 70 * k;
      P.sy.t = 1 + 0.05 * k; P.ly.t = -0.2 * k; P.lx.t = 0; P.cheek.t = 0.4;
    },
  },
  celebrate: {
    dur: 3.7,
    start(c) { c.coinAcc = 0; },
    tick(c, s, dt) {
      const P = c.p, a = c.act;
      for (const h of [0.1, 1.2, 2.3]) if (!a['h' + h] && s >= h) {
        a['h' + h] = true; c.hop(h === 0.1 ? 640 : 560);
        c.after(110, () => c.burst(200 + P.x.v, 66 - c.jy, 8, 70));
        if (h === 0.1 && c.chipLabel) { const label = c.chipLabel; c.after(150, () => c.chip(label, 292, 48)); }
      }
      const air = c.jy > 3 || (s % 1.1) < 0.12;
      P.happy.t = 1; P.cheek.t = 1; P.mo.t = 26; P.mc.t = 12; P.mw.t = 24; P.lx.t = 0; P.ly.t = 0;
      c.drive('armL', 130 + 24 * Math.sin(s * 15)); c.drive('armR', 130 + 24 * Math.sin(s * 15 + 2));
      if (s > 0.25 && s < 2.9) {
        c.coinAcc += dt;
        while (c.coinAcc > 0.11) { c.coinAcc -= 0.11; c.rain(); }
      }
      if (!air) P.rot.t = Math.sin(s * 5) * 2.5;
    },
  },
};

class Corro {
  constructor(host, opts = {}) {
    this.host = host;
    this.opts = Object.assign({ mode: 'idle', interactive: true, theme: null, onAct: null }, opts);
    this.chipLabel = 'chip' in opts ? opts.chip : '−1,200 ֏';
    this.id = ++UID;
    this.t = 0; this.modeT = 0; this.timers = []; this.parts = [];
    this.calm = window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.visible = true; this.hover = false; this.pressed = false;
    this.act = null; this.actName = null; this.variant = -1; this.shadowK = 1; this.fx = null;
    this.jy = 0; this.jv = 0; this.blinkOn = false; this.glowV = 0;
    this.g = { x: 0, y: 0, rot: 0, next: 1 }; this.orbA = 0; this.coinAcc = 0;
    this.rectAt = -9; this.rect = null;
    const S = (v, k = 220, d = 22) => new Spring(v, k, d);
    this.p = {
      x: S(0, 140, 16), rot: S(0, 170, 13), sx: S(1, 320, 12), sy: S(1, 320, 12),
      lx: S(0, 170, 17), ly: S(0, 170, 17),
      top: S(0, 900, 55), bot: S(0, 320, 26), tilt: S(0, 200, 18),
      happy: S(0, 300, 26), pup: S(1, 300, 20), eyeS: S(1, 300, 17), asym: S(0, 200, 18),
      mc: S(6, 260, 22), mo: S(0, 300, 22), mw: S(14, 260, 22), cheek: S(0.12, 120, 16),
      armL: S(30, 260, 13), armR: S(30, 260, 13), glow: S(0.35, 80, 14), orbit: S(0, 110, 9), bub: S(0, 260, 15),
      kick: S(0, 200, 14), pop: S(1, 420, 14),
    };
    this.build();
    if (this.opts.theme) this.setTheme(this.opts.theme);
    this.setMode(this.opts.mode);
    this.scheduleBlink();
    this.bind();
    Corro.all.add(this);
  }

  build() {
    const id = this.id, host = this.host;
    host.classList.add('corro');
    if (this.opts.interactive) {
      host.classList.add('is-interactive');
      host.tabIndex = 0; host.setAttribute('role', 'button');
      host.setAttribute('aria-label', 'Corro mascot. Activate to poke.');
    }
    const svg = this.svg = mk('svg', { viewBox: '0 -60 400 460', 'aria-hidden': 'true', focusable: 'false' }, host);
    const defs = mk('defs', {}, svg);
    const grad = mk('linearGradient', { id: `cg${id}`, gradientUnits: 'userSpaceOnUse', x1: 200, y1: 63, x2: 200, y2: 330 }, defs);
    mk('stop', { offset: 0, style: 'stop-color:var(--c-body-a)' }, grad);
    mk('stop', { offset: 1, style: 'stop-color:var(--c-body-b)' }, grad);
    this.back = mk('g', {}, svg);
    this.shadow = mk('ellipse', { cx: 0, cy: 0, rx: 98, ry: 9, class: 'c-shadow' }, svg);
    this.popG = mk('g', {}, svg);
    const rig = this.rig = mk('g', {}, this.popG);

    const arm = (sx, x) => {
      const w = mk('g', { transform: `translate(${x} 246) scale(${sx} 1)` }, rig);
      const g = mk('g', {}, w);
      mk('line', { x1: 0, y1: 0, x2: -6, y2: 40, class: 'c-out', 'stroke-width': 31 }, g);
      mk('line', { x1: 0, y1: 0, x2: -6, y2: 40, class: 'c-limb', 'stroke-width': 22 }, g);
      return g;
    };
    this.armLg = arm(1, 112); this.armRg = arm(-1, 288);
    this.footL = mk('ellipse', { cx: 152, cy: 321, rx: 24, ry: 12.5, class: 'c-foot' }, rig);
    this.footR = mk('ellipse', { cx: 248, cy: 321, rx: 24, ry: 12.5, class: 'c-foot' }, rig);

    mk('polygon', { points: '200,86 96,296 304,296', class: 'c-out', 'stroke-width': 53, 'stroke-linejoin': 'round' }, rig);
    mk('polygon', { points: '200,86 96,296 304,296', fill: `url(#cg${id})`, stroke: `url(#cg${id})`, 'stroke-width': 44, 'stroke-linejoin': 'round' }, rig);
    
    const face = this.face = mk('g', {}, rig);
    this.eyes = [0, 1].map(i => {
      const g = mk('g', {}, face);
      const eye = mk('rect', { x: -13, y: -28, width: 26, height: 56, rx: 13, class: 'c-sclera' }, g);
      const arc = mk('path', { d: 'M-15 7 Q0 -17 15 7', class: 'c-faceS', 'stroke-width': 8, opacity: 0 }, g);
      const closed = mk('path', { d: 'M-14 0 Q0 9 14 0', class: 'c-faceS', 'stroke-width': 7, opacity: 0 }, g);
      return { g, eye, arc, closed, cx: 200 + (i ? 34 : -34), cy: 216 };
    });
    this.mouth = mk('path', { class: 'c-face', 'stroke-width': 4.5 }, face);

    this.front = mk('g', {}, svg);
    this.popLine = mk('rect', { x: 200, y: POP_Y, width: 0, height: 0, class: 'c-fxf', opacity: 0 }, this.front);
    this.coins = [0, 1, 2].map(i => this.badge(i));
    this.coins.forEach(b => this.back.appendChild(b.el));
    this.bubble = mk('g', { opacity: 0 }, this.front);
    mk('path', { d: 'M236 6 H342 Q352 6 352 16 V44 Q352 54 342 54 H266 L240 80 L252 54 H246 Q236 54 236 44 V16 Q236 6 246 6 Z', class: 'c-bub', 'stroke-width': 3.5, 'stroke-linejoin': 'round' }, this.bubble);
    this.bubbleTxt = mk('text', { x: 294, y: 40, 'font-size': 30, class: 'c-txt c-bubt' }, this.bubble);
    this.bubbleTxt.textContent = 'Hi!';

  }

  badge(kind) {
    const el = mk('g', {});
    mk('circle', { r: 19, class: 'c-badge', 'stroke-width': 3.5 }, el);
    const ic = mk('g', { class: 'c-fxs', 'stroke-width': 2.8 }, el);
    if (kind === 0) { mk('path', { d: 'M-10 -8 H2 L10 0 L2 8 H-10 Z' }, ic); mk('circle', { cx: -4, cy: 0, r: 1.6, class: 'c-fxf' }, ic); }
    else if (kind === 1) { mk('circle', { r: 9.5 }, ic); mk('path', { d: 'M-3.6 -2.4 H3.6 M-3.6 2.6 H3.6' }, ic); }
    else { mk('path', { d: 'M0 -10.5 L9 -6.5 V1 C9 6.5 4.5 9.5 0 11.5 C-4.5 9.5 -9 6.5 -9 1 V-6.5 Z' }, ic); mk('path', { d: 'M-4 0.5 L-1 3.5 L4.2 -2.5' }, ic); }
    return { el, side: 'back', kind };
  }

  bind() {
    const h = this.host;
    if (this.opts.interactive) {
      h.addEventListener('pointerdown', () => { this.pressed = true; });
      window.addEventListener('pointerup', () => { if (this.pressed) { this.pressed = false; if (this.hover) this.poke(); } });
      h.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); this.poke(); } });
    }
    h.addEventListener('pointerenter', () => { this.hover = true; });
    h.addEventListener('pointerleave', () => { this.hover = false; this.pressed = false; });
    if ('IntersectionObserver' in window) {
      this.io = new IntersectionObserver(es => { this.visible = es[es.length - 1].isIntersecting; }, { rootMargin: '80px' });
      this.io.observe(h);
    }
  }
  destroy() { Corro.all.delete(this); if (this.io) this.io.disconnect(); this.host.innerHTML = ''; }
  setChip(label) { this.chipLabel = label || null; }
  setTheme(t) { if (t) this.host.setAttribute('data-theme', t); else this.host.removeAttribute('data-theme'); }
  after(ms, fn) { this.timers.push({ at: this.t + ms / 1000, fn }); }
  drive(name, v) { const s = this.p[name]; s.v = v; s.vel = 0; s.t = v; }
  setMode(m) {
    this.mode = m; this.modeT = 0; this.cyc = -1; this.acc = 0; this.g.next = 0.6;
    this.nextYawn = rand(11, 20); this.nextCurious = rand(8, 16);
    this.actName = null; this.act = null;
    if (m === 'sleep') this.acc = 1.2;
    this.fx = null;
    if (m === 'teleport') {
      this.jy = 0; this.jv = 0; this.tpPopped = false; this.drive('pop', 0); this.shadowK = 0.15;
      this.visible = true; this.render();
    }
  }
  play(name, onEnd) {
    const def = ACTS[name]; if (!def) return;
    if (this.calm && (name === 'hop' || name === 'celebrate' || name === 'curious')) { }
    this.act = { name, t: 0, dur: def.dur, onEnd }; this.actName = name;
    if (def.start) def.start(this);
    if (this.opts.onAct) this.opts.onAct(name);
  }
  poke() {
    if (this.mode === 'drag') return;
    if (this.mode === 'sleep') { this.play('startle', () => this.setMode('idle')); return; }
    const order = ['hop', 'startle', 'giggle'];
    this.variant = (this.variant + 1) % order.length;
    this.play(order[this.variant]);
  }
  hop(v0) {
    const P = this.p; P.sy.v = 0.78; P.sx.v = 1.16;
    this.after(110, () => { this.jv = v0; P.sy.v = 1.2; P.sx.v = 0.86; });
  }
  scheduleBlink() {
    this.after(rand(2200, 5400), () => {
      this.blinkOn = true; this.after(120, () => { this.blinkOn = false; });
      if (Math.random() < 0.22) this.after(300, () => { this.blinkOn = true; this.after(110, () => { this.blinkOn = false; }); });
      this.scheduleBlink();
    });
  }
  center() {
    if (!this.rect || this.t - this.rectAt > 0.25) { this.rect = this.svg.getBoundingClientRect(); this.rectAt = this.t; }
    const r = this.rect;
    return { x: r.left + r.width * 0.5, y: r.top + r.height * (272 / 460), R: Math.max(r.width, 80) };
  }

  addPart(el, o, layer) {
    (layer || this.front).appendChild(el);
    this.parts.push(Object.assign({ el, x: 0, y: 0, vx: 0, vy: 0, g: 0, age: 0, max: 1, s: 1, rot: 0, vr: 0, grow: 0, drag: 0, fade: 0.3 }, o));
  }
  spark(x, y, size, vx, vy, life) {
    return;
    const el = mk('path', { d: SPARK, class: 'c-fxf' });
    this.addPart(el, { x, y, vx, vy, max: life, s: size, vr: rand(-80, 80), drag: 2.2 });
  }
  burst(x, y, n, speed, low) {
    return;
    for (let i = 0; i < n; i++) {
      const a = low ? -Math.PI * rand(0.1, 0.9) : (i / n) * Math.PI * 2 + rand(-0.3, 0.3);
      const sp = speed * rand(0.6, 1.1);
      this.spark(x, y, rand(6, 13), Math.cos(a) * sp * (low ? 1.4 : 1), Math.sin(a) * sp, rand(0.55, 0.9));
    }
  }
  glyph(ch, x, y, o = {}) {
    const el = mk('text', { 'font-size': o.size || 44, class: 'c-txt c-fxt' });
    el.textContent = ch;
    this.addPart(el, Object.assign({ x, y, vy: -10, max: o.life || 1.2, rot: o.rot || 8 }, o));
  }
  chip(label, x, y) {
    const el = mk('g', {});
    mk('rect', { x: -66, y: -20, width: 132, height: 40, rx: 20, class: 'c-fxf' }, el);
    const t = mk('text', { y: 8, 'font-size': 22, class: 'c-txt c-fxpt' }, el); t.textContent = label;
    this.addPart(el, { x, y, vy: -26, max: 2.1, fade: 0.25 });
  }
  rain() {
    const el = mk('g', {});
    const b = this.badge(Math.random() < 0.6 ? 1 : 0); el.appendChild(b.el);
    this.addPart(el, { x: rand(40, 360), y: -50, vy: rand(60, 140), g: 520, vr: rand(-200, 200), s: rand(0.45, 0.65), max: 1.9, fade: 0.2 });
  }
  updateParts(dt) {
    for (let i = this.parts.length - 1; i >= 0; i--) {
      const p = this.parts[i]; p.age += dt;
      if (p.age >= p.max) { p.el.remove(); this.parts.splice(i, 1); continue; }
      p.vy += p.g * dt; if (p.drag) { const f = Math.max(0, 1 - p.drag * dt); p.vx *= f; p.vy *= f; }
      p.x += p.vx * dt; p.y += p.vy * dt; p.rot += p.vr * dt;
      const k = p.age / p.max, pop = easeOutBack(p.age / 0.2);
      const out = k > 1 - p.fade ? (1 - k) / p.fade : 1;
      const sc = p.s * pop * out * (1 + p.grow * k);
      p.el.setAttribute('transform', `translate(${p.x.toFixed(1)} ${p.y.toFixed(1)}) rotate(${p.rot.toFixed(1)}) scale(${Math.max(sc, 0.001).toFixed(3)})`);
    }
  }

  base() {
    const P = this.p, br = Math.sin(this.t * 1.85), air = this.jy > 1;
    P.x.t = 0; P.rot.t = 0;
    P.sy.t = air ? 1 + Math.min(Math.abs(this.jv) / 3400, 0.1) : 1 + 0.014 * br;
    P.sx.t = air ? 1 / P.sy.t : 1 - 0.009 * br;
    P.lx.t = 0; P.ly.t = 0; P.top.t = 0; P.bot.t = 0; P.tilt.t = 0; P.happy.t = 0;
    P.pup.t = 1; P.eyeS.t = 1; P.asym.t = 0; P.mc.t = 6; P.mo.t = 0; P.mw.t = 14; P.cheek.t = 0.12;
    P.armL.t = 30 + 3 * Math.sin(this.t * 1.85 + 0.6); P.armR.t = 30 + 3 * Math.sin(this.t * 1.85 + 2);
    P.glow.t = 0.35; P.orbit.t = 0; P.bub.t = 0; P.kick.t = 0; P.pop.t = 1;
    this.glowV = null; this.shadowK = 1; this.fx = null;
  }

  wander() {
    const g = this.g, P = this.p;
    if (this.t > g.next) {
      const r = Math.random(); g.next = this.t + rand(1.1, 3.0);
      if (r < 0.52) { g.x = rand(-0.9, 0.9); g.y = rand(-0.4, 0.35); g.rot = g.x * 3; }
      else if (r < 0.75) { g.x = 0; g.y = 0; g.rot = 0; }
      else { g.x = rand(-0.25, 0.25); g.y = rand(-0.1, 0.2); g.rot = rand(-5, 5); }
    }
    P.lx.t = g.x; P.ly.t = g.y; P.rot.t = g.rot + 1.1 * Math.sin(this.t * 0.9); P.x.t = g.x * 3;
    if (this.hover) { P.cheek.t = 0.55; P.mc.t = 10; P.mo.t = 6; P.mw.t = 17; }
  }

  idleExtras() {
    if (this.act || this.calm) return;
    if (this.modeT > this.nextYawn) { this.nextYawn = this.modeT + rand(14, 24); this.play('yawn'); }
    else if (this.modeT > this.nextCurious) { this.nextCurious = this.modeT + rand(10, 18); this.play('curious'); }
  }

  tickMode(dt) {
    const P = this.p, t = this.t, m = this.mode;
    if (m === 'idle') { this.wander(); this.idleExtras(); }

    else if (m === 'follow') {
      const cur = Corro.cursor;
      if (performance.now() / 1000 - cur.t < 4) {
        const c = this.center(), dx = cur.x - c.x, dy = cur.y - c.y, R = c.R;
        const lx = Math.tanh(dx / (R * 0.8)), ly = Math.tanh(dy / (R * 0.8)) * 0.95;
        const near = smooth(0.95, 0.2, Math.hypot(dx, dy) / R);
        P.lx.t = lx; P.ly.t = ly; P.rot.t = lx * 5.5; P.x.t = lx * 8;
        if (ly < -0.35) { P.sy.t += 0.012; P.tilt.t = 0; }
        P.eyeS.t = 1 + 0.07 * near; P.cheek.t = 0.12 + 0.45 * near;
        P.mc.t = 6 + 5 * near; P.mo.t = 7 * near; P.mw.t = 14 + 3 * near;
        P.armL.t += 22 * near; P.armR.t += 22 * near;
        if (this.hover) { P.pup.t = 1.12; P.mo.t = 9; P.cheek.t = 0.65; }
      } else { this.wander(); this.idleExtras(); }
    }

    else if (m === 'working') {
      this.orbA += 2.3 * dt;
      P.orbit.t = 1; P.tilt.t = 10; P.top.t = 0.3; P.bot.t = 0.12; P.mw.t = 7; P.mo.t = 4; P.mc.t = 0; P.cheek.t = 0.05;
      P.armL.t = 62 + 22 * Math.sin(t * 11); P.armR.t = 62 + 22 * Math.sin(t * 11 + Math.PI);
      P.sy.t += 0.012 * Math.sin(t * 9); P.rot.t = 1.6 * Math.sin(t * 2.3);
      this.glowV = 0.55 + 0.45 * Math.sin(t * 5.2);
      let wx = 0, ws = 0;
      for (let i = 0; i < 3; i++) { const a = this.orbA + i * 2.0944, z = Math.sin(a), w = Math.exp(4 * z); wx += Math.cos(a) * w; ws += w; }
      P.lx.t = clamp(wx / ws * 0.9, -1, 1); P.ly.t = -0.35;
    }

    else if (m === 'success') {
      const cyc = Math.floor(this.modeT / 5.2);
      if (cyc !== this.cyc) { this.cyc = cyc; this.play('celebrate'); }
      P.mc.t = 11; P.mw.t = 19; P.mo.t = 8; P.cheek.t = 0.7; P.armL.t = P.armR.t = 62; P.happy.t = 0.0;
      if (this.modeT % 5.2 > 3.8) P.happy.t = 1;
    }

    else if (m === 'confused') {
      P.tilt.t = -13; P.asym.t = 0.14; P.rot.t = -7 + 2 * Math.sin(t * 1.4); P.x.t = -4;
      P.lx.t = 0.75 * Math.sin(t * 1.1); P.ly.t = -0.15 + 0.15 * Math.sin(t * 2.2); P.mw.t = 11; P.mc.t = -4; P.mo.t = 0;
      P.armR.t = 150 + 6 * Math.sin(t * 2.6); P.armL.t = 28; P.top.t = 0.12; P.bot.t = 0.08;
      this.acc += dt; if (this.acc > 2.4) { this.acc = 0; this.glyph('?', 236 + rand(-6, 6), 40, { rot: 12, vy: -14, max: 2.2, vr: 8, size: 46 }); }
      if (this.modeT < 0.05) this.glyph('?', 236, 40, { rot: 12, vy: -14, max: 2.2, size: 46 });
    }

    else if (m === 'sleep') {
      const b = Math.sin(t * 1.5);
      P.top.t = 1; P.rot.t = 6 + 0.8 * b; P.x.t = 6; P.sy.t = 0.945 + 0.028 * b; P.sx.t = 1.025 - 0.014 * b;
      P.mw.t = 7; P.mc.t = 3; P.mo.t = 3.5 + 3 * Math.max(0, b); P.cheek.t = 0.4; P.armL.t = P.armR.t = 14; P.glow.t = 0.1;
      this.acc += dt; if (this.acc > 1.9) { this.acc = 0; this.glyph('Z', 256, 70, { vx: 16, vy: -26, max: 2.8, rot: -8, vr: 4, size: 30, grow: 0.7 }); }
    }

    else if (m === 'drag') {
      const sw = Math.sin(t * 3.2);
      P.sy.t = 1.03; P.sx.t = 0.985; P.eyeS.t = 1.12; P.lx.t = 0; P.ly.t = -0.55; P.tilt.t = 12; P.top.t = 0.08;
      P.armL.t = 46 + 9 * sw; P.armR.t = 46 - 9 * sw;
      P.rot.t = 4 * sw; P.kick.t = 1; P.cheek.t = 0;
    }

    else if (m === 'teleport') {
      const T = this.modeT % TP_CYCLE, cyc = Math.floor(this.modeT / TP_CYCLE);
      if (cyc !== this.cyc) { this.cyc = cyc; this.tpPopped = false; }
      if (!this.tpPopped) {
        P.pop.t = 0; this.jy = 0; this.jv = 0; P.happy.t = 1; P.armL.t = P.armR.t = 120;
        const out = cyc > 0 ? smooth(0.08, 0.4, T) : 1;
        this.drive('pop', cyc > 0 ? 1 - smooth(0, 0.18, T) : 0);
        this.shadowK = 0.15 + 0.85 * smooth(0.45, TP_POP, T) * out;
        if (cyc > 0 && T < 0.4) this.fx = T > 0.14 ? { w: 12 * (1 - smooth(0.2, 0.4, T)), top: POP_TOP, bot: POP_BOT } : null;
        else {
          const d = 26 * easeOutBack(clamp((T - 0.42) / 0.16, 0, 1)), k = easeOutBack(clamp((T - 0.56) / 0.15, 0, 1));
          const w = d + (12 - d) * clamp(k, 0, 1);
          this.fx = T > 0.42 ? { w, top: POP_Y - (POP_Y - POP_TOP) * k - d / 2, bot: POP_Y + (POP_BOT - POP_Y) * k + d / 2 } : null;
        }
        if (T >= TP_POP) {
          this.tpPopped = true; this.popAt = T; this.fx = null;
          P.pop.v = 0.06; P.pop.vel = 0; P.pop.t = 1;
          P.armL.v = P.armR.v = 170;
        }
      } else {
        if (T - this.popAt < 0.4) {
          P.happy.t = 1; P.armL.t = P.armR.t = 150; P.cheek.t = 0.6;
        } else if (T > 1.15 && T < 2.5) {
          P.happy.t = 1; P.cheek.t = 0.7; P.armR.t = 148 + 30 * Math.sin((T - 1.15) * 10); P.rot.t = -3;
        } else { this.wander(); }
      }
    }

    else if (m === 'wave') {
      const T = this.modeT % 4.8, cyc = Math.floor(this.modeT / 4.8);
      if (cyc !== this.cyc) {
        this.cyc = cyc; this.bubbleTxt.textContent = 'Hi!';
        if (!this.calm) this.hop(300);
      }
      P.mc.t = 10; P.mw.t = 17; P.mo.t = T < 2.8 ? 9 : 4; P.cheek.t = 0.6;
      if (T < 2.9) {
        P.armR.t = 148 + 30 * Math.sin(T * 10); P.bub.t = 1; P.rot.t = -3; P.lx.t = 0.1; P.ly.t = 0;
        P.eyeS.t = 1.04;
      } else { P.lx.t = Math.sin(t) * 0.3; }
    }
  }

  blinkLayer() {
    if (this.mode === 'sleep') return;
    if (this.blinkOn && this.p.happy.t < 0.5) this.p.top.t = Math.max(this.p.top.t, 1);
  }

  update(dt) {
    this.t += dt; this.modeT += dt;
    for (let i = this.timers.length - 1; i >= 0; i--) if (this.timers[i].at <= this.t) { const f = this.timers[i].fn; this.timers.splice(i, 1); f(); }
    const P = this.p;
    this.base();
    this.tickMode(dt);
    if (this.pressed) { P.sy.t = 0.88; P.sx.t = 1.07; P.top.t = Math.max(P.top.t, 0.35); }
    if (this.act) {
      const a = this.act; a.t += dt;
      ACTS[a.name].tick(this, a.t, dt);
      if (a.t >= a.dur) { this.act = null; this.actName = null; if (a.onEnd) a.onEnd(); }
    }
    this.blinkLayer();

    if (this.jy > 0 || this.jv > 0) {
      this.jv -= 2600 * dt; this.jy += this.jv * dt;
      if (this.jy <= 0 && this.jv <= 0) { this.jy = 0; if (this.jv < -150) { P.sy.v = 0.8; P.sx.v = 1.15; } this.jv = 0; }
    }
    const n = Math.max(1, Math.ceil(dt / (1 / 180))), h = dt / n;
    for (let i = 0; i < n; i++) for (const k in P) P[k].step(h);

    this.updateParts(dt);
    this.render();
  }

  renderPop() {
    const ps = Math.max(this.p.pop.v, 0), fx = this.fx, f = x => x.toFixed(2);
    this.popG.setAttribute('display', ps < 0.01 ? 'none' : '');
    if (ps < 0.999 || ps > 1.001) {
      const px = 200 + this.p.x.v, py = POP_BOT - this.jy, sy = 1 + 0.14 * (1 - Math.min(ps, 1.25));
      this.popG.setAttribute('transform', `translate(${f(px)} ${f(py)}) scale(${f(Math.max(ps, 0.001))} ${f(sy)}) translate(${f(-px)} ${f(-py)})`);
    } else this.popG.removeAttribute('transform');
    if (!fx || fx.w < 0.5) { this.popLine.setAttribute('opacity', 0); return; }
    const x = 200 + this.p.x.v - fx.w / 2;
    this.popLine.setAttribute('x', f(x)); this.popLine.setAttribute('y', f(fx.top));
    this.popLine.setAttribute('width', f(fx.w)); this.popLine.setAttribute('height', f(Math.max(fx.bot - fx.top, fx.w)));
    this.popLine.setAttribute('rx', f(fx.w / 2)); this.popLine.setAttribute('opacity', 1);
  }

  render() {
    const P = this.p, v = k => P[k].v, f = x => x.toFixed(2);
    const x = v('x'), lx = v('lx'), ly = v('ly');
    this.rig.setAttribute('transform', `translate(${f(200 + x)} ${f(330 - this.jy)}) rotate(${f(v('rot'))}) scale(${f(v('sx'))} ${f(v('sy'))}) translate(-200 -330)`);
    const sh = clamp(1 - this.jy / 260, 0.55, 1);
    this.shadow.setAttribute('transform', `translate(${f(200 + x * 0.6)} 336) scale(${f(sh)} ${f(sh)})`);
    this.shadow.setAttribute('opacity', f(sh * sh * this.shadowK * (1 - clamp(v('kick'), 0, 1))));
    const kick = v('kick'), kw = this.t * 3.2;
    this.footL.setAttribute('transform', `translate(${f(kick * 3 * Math.sin(kw - 0.6))} ${f(kick * (11 + 3 * Math.sin(kw)))})`);
    this.footR.setAttribute('transform', `translate(${f(kick * 3 * Math.sin(kw - 0.6))} ${f(kick * (11 + 3 * Math.sin(kw - 0.5)))})`);
    this.renderPop();
    this.armLg.setAttribute('transform', `rotate(${f(v('armL'))})`);
    this.armRg.setAttribute('transform', `rotate(${f(v('armR'))})`);
    this.face.setAttribute('transform', `translate(${f(lx * 5)} ${f(ly * 3)})`);

    const happy = clamp(v('happy'), 0, 1), top = clamp(v('top'), 0, 1), bot = clamp(v('bot'), 0, 1);
    this.eyes.forEach((e, i) => {
      const s = v('eyeS') + (i ? v('asym') : 0), sgn = i ? -1 : 1;
      e.g.setAttribute('transform', `translate(${f(e.cx + lx * 8)} ${f(e.cy + ly * 6)}) rotate(${f(sgn * (7 - v('tilt') * 1.2))}) scale(${f(s)})`);
      const yt = -28 + top * 56, yb = 28 - bot * 56, h = Math.max(yb - yt, 2);
      e.eye.setAttribute('y', f(yt)); e.eye.setAttribute('height', f(h)); e.eye.setAttribute('rx', f(Math.min(13, h / 2)));
      e.eye.setAttribute('opacity', f((1 - happy) * (1 - smooth(0.78, 0.96, top))));
      const cr = `rotate(${f(-sgn * (7 - v('tilt') * 1.2) * 0.8)})`; e.arc.setAttribute('transform', cr); e.closed.setAttribute('transform', cr);
      e.arc.setAttribute('opacity', f(happy));
      e.closed.setAttribute('opacity', f(smooth(0.78, 0.96, top) * (1 - happy)));
    });
    const w = Math.max(v('mw'), 2), c = v('mc'), o = Math.max(0, v('mo'));
    const by = c * 2 / 3 + o * 1.33;
    this.mouth.setAttribute('transform', `translate(${f(200 + lx * 4)} ${f(268 + ly * 2)})`);
    this.mouth.setAttribute('opacity', 0);
    this.mouth.setAttribute('d', `M${f(-w)} 0Q0 ${f(c)} ${f(w)} 0C${f(w * 0.75)} ${f(by)} ${f(-w * 0.75)} ${f(by)} ${f(-w)} 0Z`);

    const orb = v('orbit');
    this.coins.forEach((b, i) => {
      if (orb < 0.02) { if (b.el.parentNode) b.el.setAttribute('opacity', 0); return; }
      const a = this.orbA + i * 2.0944, z = Math.sin(a);
      const cx = 200 + x + Math.cos(a) * 128 * orb, cy = 150 - this.jy + z * 30 * orb;
      const side = z > 0 ? 'front' : 'back';
      if (side !== b.side) { (side === 'front' ? this.front : this.back).appendChild(b.el); b.side = side; }
      const sc = (0.78 + 0.28 * z) * clamp(orb, 0, 1.15);
      b.el.setAttribute('transform', `translate(${f(cx)} ${f(cy)}) scale(${f(sc)})`);
      b.el.setAttribute('opacity', f(clamp(orb, 0, 1) * (0.7 + 0.3 * z)));
    });
    const bs = clamp(v('bub'), 0, 1.15);
    this.bubble.setAttribute('opacity', bs > 0.02 ? 1 : 0);
    this.bubble.setAttribute('transform', `translate(240 80) scale(${f(Math.max(bs, 0.001))}) translate(-240 -80)`);
  }
}

Corro.all = new Set();
Corro.cursor = { x: 0, y: 0, t: -99 };
Corro.create = (host, opts) => new Corro(host, opts);

const style = document.createElement('style'); style.textContent = CSS; document.head.appendChild(style);
window.addEventListener('pointermove', e => { Corro.cursor.x = e.clientX; Corro.cursor.y = e.clientY; Corro.cursor.t = performance.now() / 1000; }, { passive: true });

let last = 0;
const frame = ts => {
  const dt = Math.min(0.05, (ts - last) / 1000 || 0); last = ts;
  if (dt > 0) for (const c of Corro.all) if (c.visible) c.update(dt);
  requestAnimationFrame(frame);
};
requestAnimationFrame(frame);

window.Corro = Corro;
})();
