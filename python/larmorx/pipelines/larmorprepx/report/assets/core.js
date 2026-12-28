/* SPDX-License-Identifier: Apache-2.0
 * larmorprepx's report: what every part of the page shares. The data lie in this file: the page asks no computer for anything
 * (its own Content-Security-Policy forbids it). Plain JavaScript, no library.
 *
 * LX.state is what the reader has chosen, one for the whole page: the place in the head (mm, the T1w's space), the functional run
 * and the volume. A part that shows one of them listens to it with LX.on. */
'use strict';
const LX = { doc: JSON.parse(document.getElementById('doc').textContent), state: { place: null, run: 0, volume: 0 }, checks: [] };

/* ---------------------------------------------------------------- elements and events */
LX.el = (tag, attrs, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'text') e.textContent = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat()) if (kid !== null && kid !== undefined) e.append(kid);
  return e;
};
/* An SVG element: the page's first drawing knows their namespace. */
LX.svg = (tag, attrs, ...kids) => {
  const e = document.createElementNS(document.querySelector('svg').namespaceURI, tag);
  for (const [k, v] of Object.entries(attrs || {})) if (v !== null && v !== undefined) e.setAttribute(k, v);
  for (const kid of kids.flat()) if (kid !== null && kid !== undefined) e.append(kid);
  return e;
};
{
  const listeners = {};
  LX.on = (what, f) => { (listeners[what] = listeners[what] || []).push(f); };
  LX.tell = (what, value, by) => { for (const f of listeners[what] || []) f(value, by); };
  LX.set = (what, value, by) => { LX.state[what] = value; LX.tell(what, value, by); };
}
/* Drawing: once a frame however often it is asked for, and only what is on the screen (the rest when it comes there). */
LX.painter = (box, paint) => {
  let asked = false, seen = false, late = true;
  const run = () => { asked = false; if (!seen) { late = true; return; } late = false; paint(); };
  const ask = () => { if (!asked) { asked = true; requestAnimationFrame(run); } };
  new IntersectionObserver((e) => { seen = e[e.length - 1].isIntersecting; if (seen && late) ask(); }, { rootMargin: '300px' }).observe(box);
  new ResizeObserver(ask).observe(box);
  LX.on('theme', ask);
  return ask;
};
LX.calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
LX.css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/* A row of buttons of which one is chosen. items: [id, words, title]. */
LX.choice = (label, items, now, pick) => {
  const row = LX.el('div', { class: 'choice', role: 'group', 'aria-label': label });
  const mark = (id) => { for (const b of row.children) b.setAttribute('aria-pressed', String(b.dataset.id === String(id))); };
  for (const [id, words, title] of items) row.append(LX.el('button', { type: 'button', 'data-id': id, title, onclick: () => { mark(id); pick(id); } }, words));
  mark(now);
  row.mark = mark;
  return row;
};
LX.tick = (words, on, change, key) => {
  const box = LX.el('input', { type: 'checkbox', onchange: () => change(box.checked) });
  box.checked = on;
  return LX.el('label', { class: 'tick' }, box, key ? LX.el('i', { class: 'line', style: `--c:${key.colour}`, 'data-dash': key.dash ? 1 : null, 'aria-hidden': 'true' }) : null, LX.el('span', {}, words));
};
LX.field = (words, control) => LX.el('div', { class: 'field' }, LX.el('span', { class: 'field-name' }, words), control);
/* A value with as many decimals as its step has. */
LX.fixed = (v, step) => v === null || !Number.isFinite(v) ? 'no value' : v.toFixed(Math.max(0, Math.min(4, Math.ceil(-Math.log10(step) - 1e-9))));
LX.short = (v, n = 3) => { if (v === null || v === undefined || !Number.isFinite(v)) return 'no value'; if (v === 0) return '0'; const a = Math.abs(v); return a >= 1000 ? Math.round(v).toLocaleString('en') : v.toFixed(Math.max(0, n - 1 - Math.floor(Math.log10(a)))); };
LX.clock = (s) => { const t = Math.max(0, Math.round(s)); return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, '0')}`; };

/* ---------------------------------------------------------------- the data */
{
  const made = new Map();
  const bytes = (text) => {
    if (Uint8Array.fromBase64) return Uint8Array.fromBase64(text);
    const s = atob(text), out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return out;
  };
  const inflate = async (name) => {
    const holder = document.getElementById(`b-${name}`);
    if (!holder) throw new Error(`the page has no data named ${name}`);
    const packed = bytes(holder.textContent);
    holder.remove();   // (read once: the text would stay in memory beside the numbers)
    const stream = new Blob([packed]).stream().pipeThrough(new DecompressionStream('deflate'));
    return new Response(stream).arrayBuffer();
  };
  /* Whole numbers from their byte planes and zigzag code. */
  const whole = (buffer) => {
    const raw = new Uint8Array(buffer), k = raw[0], n = (raw.length - 1) / k, out = new Int32Array(n);
    for (let p = 0; p < k; p++) { const at = 1 + p * n, by = 8 * p; for (let i = 0; i < n; i++) out[i] |= raw[at + i] << by; }
    for (let i = 0; i < n; i++) { const v = out[i]; out[i] = (v >>> 1) ^ -(v & 1); }
    return out;
  };
  const read = async (spec) => {
    const buffer = await inflate(spec.blob);
    if (spec.type === 'i1') return new Int8Array(buffer);
    if (spec.type === 'f8') {
      const raw = new Uint8Array(buffer), n = raw.length / 8, out = new Uint8Array(raw.length);
      for (let p = 0; p < 8; p++) for (let i = 0; i < n; i++) out[8 * i + p] = raw[p * n + i];
      return new Float64Array(out.buffer);
    }
    const v = whole(buffer);
    if (spec.type === 'along') for (let i = 1; i < v.length; i++) v[i] += v[i - 1];
    if (spec.type === 'volume') {   // each voxel is told from the mean of the three before it
      const [nx, ny, nz] = spec.shape, xy = nx * ny;
      for (let z = 0, i = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++, i++) {
        v[i] += Math.floor(((x ? v[i - 1] : 0) + (y ? v[i - nx] : 0) + (z ? v[i - xy] : 0)) / 3);
      }
    }
    return v;
  };
  /* The numbers of a part of the data, made once. */
  LX.data = (spec) => { if (!made.has(spec.blob)) made.set(spec.blob, read(spec)); return made.get(spec.blob); };
}
/* Rows of a table whose columns were written one after the other, each as differences. */
LX.sums = (v, rows) => { const n = v.length / rows, out = new Int32Array(v.length); for (let r = 0; r < rows; r++) { let t = 0; for (let i = r * n; i < (r + 1) * n; i++) out[i] = t += v[i]; } return out; };

/* ---------------------------------------------------------------- matrices (three rows of four: a turn and a shift) */
LX.apply = (m, p) => m.map((r) => r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + (r[3] || 0));
LX.times = (a, b) => a.map((r) => [0, 1, 2, 3].map((c) => r[0] * b[0][c] + r[1] * b[1][c] + r[2] * b[2][c] + (c === 3 ? r[3] : 0)));
LX.inverse = (m) => {
  const [a, b, c] = m[0], [d, e, f] = m[1], [g, h, i] = m[2];
  const A = e * i - f * h, B = f * g - d * i, C = d * h - e * g, det = a * A + b * B + c * C;
  const r = [[A, c * h - b * i, b * f - c * e], [B, a * i - c * g, c * d - a * f], [C, b * g - a * h, a * e - b * d]].map((x) => x.map((v) => v / det));
  return r.map((x) => [...x, -(x[0] * m[0][3] + x[1] * m[1][3] + x[2] * m[2][3])]);
};
LX.same = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]];

/* ---------------------------------------------------------------- images */
{
  const made = new Map();
  /* An image of the page: its numbers, its box, and the way from millimetres to its voxels. */
  LX.image = (name) => {
    if (!made.has(name)) {
      const spec = LX.doc.images[name];
      if (!spec) return Promise.reject(new Error(`no image ${name}`));
      made.set(name, LX.data(spec).then((v) => {
        const data = spec.kind === 'picture' || (spec.kind === 'labels' && !(spec.table && spec.table.length > 254)) ? Uint8Array.from(v) : Int16Array.from(v);
        return { ...spec, id: name, data, inv: LX.inverse(spec.affine) };
      }));
    }
    return made.get(name);
  };
}
/* The image's value at a point of its own space (the nearest voxel's), in its unit. */
LX.at = (im, p) => {
  const [x, y, z] = LX.apply(im.inv, p).map(Math.round), [nx, ny, nz] = im.shape;
  return x < 0 || y < 0 || z < 0 || x >= nx || y >= ny || z >= nz ? 0 : im.data[x + nx * (y + ny * z)] * (im.kind === 'labels' ? 1 : im.step);
};
/* A cut through an image: w x h numbers, the first at ``from`` (mm), the others along ``right`` and ``down`` (mm a step). ``way``: from
 * the cut's space to the image's (null: the same). Between voxels: the weighted mean of the eight around (smooth), or the nearest. */
LX.cut = (im, way, from, right, down, w, h, smooth, out) => {
  const m = way ? LX.times(im.inv, way) : im.inv, turn = (v) => [0, 1, 2].map((r) => m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2]);
  const o = LX.apply(m, from), u = turn(right), v = turn(down), [nx, ny, nz] = im.shape, d = im.data, xy = nx * ny;
  out = out && out.length === w * h ? out.fill(0) : new Float32Array(w * h);
  for (let j = 0, k = 0; j < h; j++) {
    let x = o[0] + j * v[0], y = o[1] + j * v[1], z = o[2] + j * v[2];
    for (let i = 0; i < w; i++, k++, x += u[0], y += u[1], z += u[2]) {
      if (!smooth) {
        const a = Math.round(x), b = Math.round(y), c = Math.round(z);
        if (a >= 0 && b >= 0 && c >= 0 && a < nx && b < ny && c < nz) out[k] = d[a + nx * b + xy * c];
        continue;
      }
      const a = Math.floor(x), b = Math.floor(y), c = Math.floor(z);
      if (a < -1 || b < -1 || c < -1 || a >= nx || b >= ny || c >= nz) continue;
      const fx = x - a, fy = y - b, fz = z - c, q = a + nx * b + xy * c;
      const x0 = a >= 0, x1 = a + 1 < nx, y0 = b >= 0, y1 = b + 1 < ny, z0 = c >= 0, z1 = c + 1 < nz;
      let s = 0;
      if (z0) {
        if (y0) s += (1 - fz) * (1 - fy) * ((x0 ? (1 - fx) * d[q] : 0) + (x1 ? fx * d[q + 1] : 0));
        if (y1) s += (1 - fz) * fy * ((x0 ? (1 - fx) * d[q + nx] : 0) + (x1 ? fx * d[q + nx + 1] : 0));
      }
      if (z1) {
        if (y0) s += fz * (1 - fy) * ((x0 ? (1 - fx) * d[q + xy] : 0) + (x1 ? fx * d[q + xy + 1] : 0));
        if (y1) s += fz * fy * ((x0 ? (1 - fx) * d[q + xy + nx] : 0) + (x1 ? fx * d[q + xy + nx + 1] : 0));
      }
      out[k] = s;
    }
  }
  return out;
};

/* ---------------------------------------------------------------- scales of colour */
{
  const mix = (stops) => {
    const rgb = stops.map((s) => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16))), out = new Uint8Array(256 * 3);
    for (let i = 0; i < 256; i++) {
      const t = i / 255 * (rgb.length - 1), k = Math.min(rgb.length - 2, Math.floor(t)), f = t - k;
      for (let c = 0; c < 3; c++) out[3 * i + c] = Math.round(rgb[k][c] * (1 - f) + rgb[k + 1][c] * f);
    }
    return out;
  };
  /* blue below, neutral in the middle, red above; one hue from dark to light for amounts; greys for folds. */
  const stops = {
    both: ['#5cb0ff', '#2f7fd6', '#1e4f8c', '#2b2b2b', '#93352b', '#e0523f', '#ff9a86'],
    amount: ['#1f1206', '#6b3208', '#b8560f', '#f0892f', '#ffd0a0'],
    cool: ['#04161f', '#0b4a63', '#12819f', '#4fc0d3', '#c9f3f2'],
    folds: ['#f4f0e8', '#d8d2c6', '#8d877b', '#3b3832', '#26241f'], paper: ['#1c5fb5', '#6aa5e6', '#efe9dd', '#ea8a77', '#b8321f'],
    heat: ['#5a2a08', '#a34a0e', '#e57a22', '#ffb46b', '#ffe9cf'],
  };
  LX.scale = Object.fromEntries(Object.entries(stops).map(([k, v]) => [k, mix(v)]));
  LX.bar = (name) => `linear-gradient(90deg, ${stops[name].join(', ')})`;
  LX.stops = stops;
}
/* The colours of outlines on images: each has a line of its own kind too, so none is told by its colour alone. */
LX.lines = {
  mask: { colour: '#ffe14d', dash: [5, 3] }, white: { colour: '#2fb4ff' }, outer: { colour: '#ff6b1a' }, run: { colour: '#19d38a', dash: [5, 3] },
};
