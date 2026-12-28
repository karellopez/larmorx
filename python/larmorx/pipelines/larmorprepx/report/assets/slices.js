/* SPDX-License-Identifier: Apache-2.0
 * Three cuts through images that lie on each other, with one cross in all of them: the viewer of the report. Images stay on their own
 * voxels; each is cut where the viewer looks. Two can be compared by switching between them or by a bar that is drawn across. The cut
 * and the lines of a surface on it follow the idea of this project's documentation site (static/js/surface-cut.js); the code is new. */
'use strict';
/* across which of the viewer's directions (0 right, 1 front, 2 up), which go to the right and up, the letters at the sides */
LX.PLANES = [
  { id: 'axial', words: 'Axial', u: 0, v: 1, w: 2, marks: ['L', 'R'], ends: ['below', 'above'] },
  { id: 'coronal', words: 'Coronal', u: 0, v: 2, w: 1, marks: ['L', 'R'], ends: ['back', 'front'] },
  { id: 'sagittal', words: 'Sagittal', u: 1, v: 2, w: 0, marks: ['P', 'A'], ends: ['left', 'right'] },
];

/* The border of what is above one half in a field of w x h numbers, as pieces of lines. */
LX.contour = (f, w, h, emit) => {
  for (let j = 0; j < h - 1; j++) for (let i = 0; i < w - 1; i++) {
    const k = j * w + i, a = f[k] - 0.5, b = f[k + 1] - 0.5, c = f[k + w + 1] - 0.5, d = f[k + w] - 0.5;
    const n = (a > 0) + (b > 0) + (c > 0) + (d > 0);
    if (n === 0 || n === 4) continue;
    const p = [];
    if ((a > 0) !== (b > 0)) p.push(i + a / (a - b), j);
    if ((b > 0) !== (c > 0)) p.push(i + 1, j + b / (b - c));
    if ((c > 0) !== (d > 0)) p.push(i + d / (d - c), j + 1);
    if ((d > 0) !== (a > 0)) p.push(i, j + a / (a - d));
    emit(p[0], p[1], p[2], p[3]);
    if (p.length > 4) emit(p[4], p[5], p[6], p[7]);
  }
};
/* A yes-or-no field smoothed over its neighbours, so that a border of voxels becomes a line. */
LX.soft = (f, w, h) => {
  const t = new Float32Array(f.length), o = new Float32Array(f.length);
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { const k = j * w + i; t[k] = (f[i ? k - 1 : k] + 2 * f[k] + f[i < w - 1 ? k + 1 : k]) / 4; }
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { const k = j * w + i; o[k] = (t[j ? k - w : k] + 2 * t[k] + t[j < h - 1 ? k + w : k]) / 4; }
  return o;
};

/* Pieces of lines (four numbers each) joined where they meet, so that a dash can be longer than a piece. */
LX.joined = (p) => {
  const name = (i) => `${Math.round(p[i] * 32)},${Math.round(p[i + 1] * 32)}`, at = new Map(), used = new Uint8Array(p.length / 4), out = [];
  for (let i = 0; i < p.length; i += 2) { const k = name(i); if (at.has(k)) at.get(k).push(i); else at.set(k, [i]); }
  const next = (i) => (at.get(name(i)) || []).find((j) => !used[j >> 2]);
  for (let s = 0; s < used.length; s++) {
    if (used[s]) continue;
    used[s] = 1;
    const run = [p[4 * s], p[4 * s + 1], p[4 * s + 2], p[4 * s + 3]];
    for (const end of [4 * s + 2, 4 * s]) for (let j = next(end); j !== undefined;) {
      used[j >> 2] = 1; const o = j ^ 2;
      if (end & 2) run.push(p[o], p[o + 1]); else run.unshift(p[o], p[o + 1]);
      j = next(o);
    }
    out.push(run);
  }
  return out;
};

/* What lies at a place of the T1w's space, in words. */
LX.where = async (p) => {
  const d = LX.doc, out = [];
  if (d.template.length && d.template[0].to_template) {
    const q = await LX.warp(d.template[0].to_template, p);
    if (q) out.push(`${d.template[0].template} ${q.map((v) => v.toFixed(0)).join(', ')}`);
  }
  for (const name of ['aparcaseg', 'aseg', 'tissues']) {
    if (!d.images[name]) continue;
    const im = await LX.image(name), code = LX.at(im, p);
    if (code) out.push(name === 'tissues' ? ['', 'grey matter', 'white matter', 'fluid'][code] : im.table[code - 1][0]);
    break;
  }
  return out.join(' · ');
};
/* A point carried to the other space by a grid of points 6 mm apart (null outside it). */
LX.warp = async (way, p) => {
  const v = await LX.data(way), [nx, ny, nz] = way.grid, n = nx * ny * nz;
  const at = p.map((x, i) => (x - way.origin[i]) / way.spacing), lo = at.map(Math.floor);
  if (lo.some((a, i) => a < 0 || a + 1 >= way.grid[i])) return null;
  const f = at.map((a, i) => a - lo[i]), out = [...p];
  for (let c = 0; c < 3; c++) for (let k = 0; k < 8; k++) {
    const b = [k & 1, (k >> 1) & 1, k >> 2], w = b.reduce((s, e, i) => s * (e ? f[i] : 1 - f[i]), 1);
    out[c] += w * way.step * v[c * n + lo[0] + b[0] + nx * (lo[1] + b[1] + ny * (lo[2] + b[2]))];
  }
  return out;
};

/* spec: frame, centre, reach (mm); world: null (the T1w's space) or a template's entry; pictures: [{id, words, image, place}]; a, b: ids; view:
 * 'one', 'switch', 'slide'; layers: [{id, words, image, place, scale, note}] laid over in colour, one at a time; lines: [{id, words, key, image,
 * codes | bit | surface, place, on}]; film: a run's volumes (time.js). */
LX.Slices = class {
  constructor(spec) {
    Object.assign(this, { view: 'one', layers: [], lines: [], layer: null, ...spec });
    this.F = spec.frame; this.zoom = 1; this.bright = 1; this.bar = 0.5; this.second = false; this.all = false; this.cross = true; this.plane = 0;
    this.on = Object.fromEntries(this.lines.map((l) => [l.id, !!l.on]));
    this.place = spec.at || spec.centre; this.buffers = {};
    this.box = LX.el('div', { class: 'viewer' });
    this.build();
    this.ask = LX.painter(this.box, () => this.paint().catch((e) => { this.said.textContent = `This part cannot be shown: ${e.message}`; }));
    LX.on('place', (p, by) => { if (by !== this) this.follow(p); });
    if (LX.state.place) this.follow(LX.state.place);
  }
  /* The page's place in this viewer's space. */
  async follow(p) {
    if (this.world) { const q = this.world.to_template && await LX.warp(this.world.to_template, p); if (!q) return; this.place = q; } else this.place = p;
    this.ask();
  }
  async go(p) {
    this.place = p; this.ask();
    if (!this.world) { LX.set('place', p, this); return; }
    const q = this.world.from_template && await LX.warp(this.world.from_template, p);
    if (q) LX.set('place', q, this);
  }
  picture(id) { return this.pictures.find((x) => x.id === id) || this.pictures[0]; }

  build() {
    const { el } = LX, box = this.box, bar = el('div', { class: 'bar' });
    if (this.presets) {
      this.presetRow = LX.choice('What to compare', this.presets.map((p) => [p.id, p.words, p.title]), this.presets[0].id, (id) => this.preset(id));
      bar.append(LX.field('Show', this.presetRow));
    }
    if (this.b && !this.presets) bar.append(LX.field('Compare', this.modes()));
    if (this.presets) { this.modeField = LX.field('Compare', this.modes()); bar.append(this.modeField); }
    if (this.layers.length) {
      this.layerRow = LX.choice('Colours', [['', 'None'], ...this.layers.map((l) => [l.id, l.words, l.note])], this.layer || '', (id) => { this.layer = id || null; this.legend(); this.ask(); });
      bar.append(LX.field('Colours', this.layerRow));
    }
    this.key = el('div', { class: 'key', role: 'group', 'aria-label': 'Outlines' });
    this.keys();
    const more = el('div', { class: 'bar second' },
      LX.field('Cuts', LX.choice('Cuts', [['three', 'Three'], ['all', 'Many'], ], 'three', (id) => { this.all = id === 'all'; box.classList.toggle('many', this.all); this.ask(); })),
      LX.field('Size', LX.choice('Size', [['1', '1×'], ['2', '2×'], ['4', '4×']], '1', (id) => { this.zoom = +id; this.ask(); })),
      LX.field('Brightness', el('input', { type: 'range', min: '-1', max: '1.5', step: '0.05', value: '0', 'aria-label': 'Brightness', oninput: (e) => { this.bright = 2 ** e.target.value; this.ask(); } })),
      LX.tick('Cross', true, (on) => { this.cross = on; this.ask(); }));
    if (this.turns) more.prepend(LX.field('Cut along', LX.choice('Cut along', this.turns.map((t) => [t.id, t.words]), this.turns[0].id, (id) => { const t = this.turns.find((x) => x.id === id); this.F = t.frame; this.ask(); })));
    this.planes = LX.choice('Plane', LX.PLANES.map((p, i) => [i, p.words]), 0, (i) => { this.plane = +i; box.dataset.plane = i; this.ask(); });
    this.planes.classList.add('narrow-only');
    box.dataset.plane = 0;
    this.panes = LX.PLANES.map((plane, i) => this.pane(plane, i));
    const row = el('div', { class: 'panes' }, this.panes.map((p) => p.box));
    if (this.stacked) box.classList.add('stacked'); row.style.gridTemplateColumns = (this.stacked ? [0, 1] : LX.PLANES.map((p) => p.u)).map((u) => `${this.reach[u].toFixed(1)}fr`).join(' ');
    this.many = el('div', { class: 'tiles' });
    this.scaleBox = el('div', { class: 'scale' }); this.said = el('p', { class: 'said', 'aria-live': 'polite' });
    box.append(bar, this.key, this.planes, row, this.many, el('div', { class: 'under' }, this.said, this.scaleBox), more);
    this.legend(); this.names();
  }
  modes() {
    this.mode = LX.choice('How to compare', [['one', 'One'], ['switch', 'Switch', 'Shows one, then the other (key S)'], ['slide', 'Slide', 'A bar across: the one on its left, the other on its right']], this.view, (id) => this.compare(id));
    this.swap = LX.el('button', { type: 'button', class: 'swap', onclick: () => this.turn() }, '');
    return LX.el('div', { class: 'pair' }, this.mode, this.swap);
  }
  compare(id) {
    this.view = id; if (id !== 'switch') this.second = false;
    clearInterval(this.timer); this.timer = null;
    if (id === 'switch' && !LX.calm()) { let n = 0; this.timer = setInterval(() => { if (++n > 8) { clearInterval(this.timer); return; } this.second = !this.second; this.names(); this.ask(); }, 700); }
    this.names(); this.ask();
  }
  turn() { clearInterval(this.timer); if (this.view === 'one' || this.view === 'switch') this.second = !this.second; this.names(); this.ask(); }
  names() {
    if (!this.swap) return;
    const now = this.second ? this.b : this.a, then = this.second ? this.a : this.b;
    this.swap.hidden = this.view === 'slide' || !this.b;
    this.swap.textContent = this.b ? `Show ${this.picture(then).words}` : '';
    this.shown = this.view === 'slide' ? null : this.picture(now).words;
  }
  preset(id) {
    const p = this.presets.find((x) => x.id === id);
    this.a = p.a; this.b = p.b; this.second = false; this.layer = p.layer || null;
    if (this.layerRow) this.layerRow.mark(this.layer || '');
    for (const l of this.lines) this.on[l.id] = (p.lines || []).includes(l.id);
    this.offered = p.offer || null;
    this.keys(); this.legend();
    this.modeField.hidden = !p.b;
    const view = p.b ? (p.view || 'slide') : 'one';
    this.mode.mark(view); this.view = view; clearInterval(this.timer); this.names();
    if (this.onpreset) this.onpreset(p);
    this.ask();
  }
  keys() {
    const lines = this.lines.filter((l) => !this.offered || this.offered.includes(l.id));
    this.key.replaceChildren(...lines.map((l) => LX.tick(l.words, this.on[l.id], (on) => { this.on[l.id] = on; this.ask(); }, LX.lines[l.key])));
    this.key.hidden = !this.lines.length;
  }
  legend() {
    const l = this.layers.find((x) => x.id === this.layer), im = l && (l.film ? { range: l.film.range(), unit: '%' } : LX.doc.images[l.image]);
    this.scaleBox.replaceChildren();
    if (!l || !im || !im.range) return;
    const unit = im.unit ? ` ${im.unit}` : '';
    this.scaleBox.append(LX.el('span', {}, `${im.range[0]}${unit}`), LX.el('i', { style: `background:${LX.bar(l.scale)}` }), LX.el('span', {}, `${im.range[1]}${unit}`));
  }
  pane(plane, i) {
    const { el } = LX, canvas = el('canvas', { tabindex: 0, role: 'img', 'aria-label': `${plane.words} cut. Arrow keys move the cross by 1 mm, Page Up and Page Down go to the next cut.` });
    const scrub = el('input', { type: 'range', class: 'scrub', step: '0.5', 'aria-label': `${plane.words}: from ${plane.ends[0]} to ${plane.ends[1]}` });
    const p = { plane, canvas, scrub, box: el('figure', { class: 'pane', 'data-i': i }, el('div', { class: 'stage', style: `aspect-ratio:${this.reach[plane.u].toFixed(1)} / ${(this.stacked && !i ? this.reach[1] : Math.max(this.reach[1], this.reach[2])).toFixed(1)}` }, canvas), scrub) };
    scrub.addEventListener('input', () => this.move(plane.w, +scrub.value - this.flat(this.place)[plane.w]));
    let held = null;
    const at = (e) => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top, r.width, r.height]; };
    const to = (e) => {
      const [x, y, w, h] = at(e), g = this.geometry(p, w, h);
      if (held === 'bar') { this.bar = Math.min(0.98, Math.max(0.02, x / w)); this.ask(); return; }
      const f = this.flat(this.place); f[plane.u] = g.u + (x - w / 2) * g.mm; f[plane.v] = g.v - (y - h / 2) * g.mm;
      this.go(this.round(f));
    };
    canvas.addEventListener('pointerdown', (e) => {
      if (e.button) return;
      const [x, , w] = at(e);
      held = this.view === 'slide' && Math.abs(x - this.bar * w) < 14 ? 'bar' : 'cross';
      canvas.setPointerCapture(e.pointerId); this.zoomed = this.flat(this.place); this.live = true; to(e);
    });
    canvas.addEventListener('pointermove', (e) => { if (held) to(e); else if (this.view === 'slide') { const [x, , w] = at(e); canvas.style.cursor = Math.abs(x - this.bar * w) < 14 ? 'ew-resize' : ''; } });
    for (const n of ['pointerup', 'pointercancel']) canvas.addEventListener(n, () => { held = null; this.zoomed = null; this.live = false; this.ask(); });
    canvas.addEventListener('wheel', (e) => { if (document.activeElement !== canvas) return; e.preventDefault(); this.move(plane.w, e.deltaY < 0 ? 1 : -1); }, { passive: false });
    canvas.addEventListener('keydown', (e) => {
      const k = { ArrowLeft: [plane.u, -1], ArrowRight: [plane.u, 1], ArrowUp: [plane.v, 1], ArrowDown: [plane.v, -1], PageUp: [plane.w, 1], PageDown: [plane.w, -1] }[e.key];
      if (k) { e.preventDefault(); this.move(k[0], k[1] * (e.shiftKey ? 5 : 1)); } else if (e.key === 's' || e.key === 'S') this.turn();
    });
    return p;
  }
  /* Points between the space and the viewer's own three directions. */
  flat(p) { const F = this.F; return [0, 1, 2].map((c) => F[0][c] * p[0] + F[1][c] * p[1] + F[2][c] * p[2]); }
  round(f) { const F = this.F; return [0, 1, 2].map((r) => F[r][0] * f[0] + F[r][1] * f[1] + F[r][2] * f[2]); }
  move(axis, by) { const f = this.flat(this.place); f[axis] += by; this.go(this.round(f)); }
  /* What a pane of w x h pixels looks at: its middle (u, v) and the millimetres of a pixel. */
  geometry(p, w, h, still) {
    const c = this.flat(this.centre), f = this.zoomed || this.flat(this.place), z = still ? 1 : this.zoom, k = 1 - 1 / z, { u, v } = p.plane;
    return { u: c[u] + (f[u] - c[u]) * k, v: c[v] + (f[v] - c[v]) * k, mm: Math.max(2 * this.reach[u] / w, 2 * this.reach[v] / h) / z };
  }

  async paint() {
    const need = [this.picture(this.a), this.b && this.picture(this.b)].filter(Boolean), layer = this.layers.find((l) => l.id === this.layer);
    const lines = this.lines.filter((l) => this.on[l.id]);
    const images = await Promise.all(need.map((x) => x.film ? x.film.whole() : LX.image(x.image)));
    const over = layer && (layer.film ? await layer.film.image() : await LX.image(layer.image));
    const flats = await Promise.all(lines.map((l) => l.surface ? LX.cortex.ready() : LX.image(l.image)));
    const seen = { a: [images[0], need[0]], b: images[1] ? [images[1], need[1]] : null, over: over && [over, layer], lines: lines.map((l, i) => [l, flats[i]]) };
    if (this.all) this.tiles(seen); else for (const p of this.panes) this.draw(p, seen);
    this.say(seen);
  }
  tiles(seen) {
    const n = 7;
    if (!this.many.children.length) {
      for (const p of this.panes) for (let i = 0; i < n; i++) {
        const canvas = LX.el('canvas', {}), t = { plane: p.plane, canvas, part: (i + 1) / (n + 1) };
        const b = LX.el('button', { type: 'button', class: 'tile', title: 'Show this cut in the three', onclick: () => { const f = this.flat(this.place); f[p.plane.w] = t.at; this.all = false; this.box.classList.remove('many'); this.box.querySelector('[aria-label="Cuts"]').mark('three'); this.go(this.round(f)); } }, canvas);
        b.tile = t; this.many.append(b);
      }
    }
    const c = this.flat(this.centre);
    for (const b of this.many.children) { const t = b.tile, w = t.plane.w; t.at = c[w] + (t.part * 2 - 1) * (this.reach[w] - 6); this.draw(t, seen, t.at); }
  }
  draw(p, seen, still) {
    const { canvas, plane } = p, dpr = Math.min(window.devicePixelRatio || 1, 2), W = canvas.clientWidth, H = canvas.clientHeight;
    if (!W || !H) return;
    if (canvas.width !== Math.round(W * dpr) || canvas.height !== Math.round(H * dpr)) { canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr); }
    const g = this.geometry(p, W, H, still !== undefined), f = this.flat(this.place), at = still === undefined ? f[plane.w] : still;
    const q = Math.max(g.mm / dpr, 0.5, this.live ? 0.8 : 0), w = Math.ceil(W * g.mm / q), h = Math.ceil(H * g.mm / q);
    const start = [0, 0, 0]; start[plane.u] = g.u - (w - 1) / 2 * q; start[plane.v] = g.v + (h - 1) / 2 * q; start[plane.w] = at;
    const F = this.F, column = (c, s) => [F[0][c] * s, F[1][c] * s, F[2][c] * s], from = this.round(start), right = column(plane.u, q), down = column(plane.v, -q);
    const cut = (im, place, smooth, name) => (this.buffers[name] = LX.cut(im, place && LX.inverse(place), from, right, down, w, h, smooth, this.buffers[name]));
    const picture = this.sheet || (this.sheet = document.createElement('canvas')); picture.width = w; picture.height = h;
    const pen = picture.getContext('2d'), sheet = pen.createImageData(w, h), px = sheet.data;
    const first = this.second && seen.b ? seen.b : seen.a, two = this.view === 'slide' && seen.b, edge = two ? Math.round(this.bar * w) : w;
    const grey = (s, name) => { return [cut(s[0], s[1].place, !s[1].film, name), this.bright]; };
    const [va, k] = grey(first, 'a'), vb = two ? grey(seen.b, 'b')[0] : null;
    for (let j = 0, i = 0; j < h; j++) for (let x = 0; x < w; x++, i++) { const v = (x < edge ? va[i] : vb[i]) * k; px[4 * i] = px[4 * i + 1] = px[4 * i + 2] = v; px[4 * i + 3] = 255; }
    if (seen.over) this.colour(px, seen.over, cut);
    pen.putImageData(sheet, 0, 0);
    const c = canvas.getContext('2d');
    c.setTransform(1, 0, 0, 1, 0, 0); c.imageSmoothingEnabled = true; c.imageSmoothingQuality = 'high';
    c.fillStyle = '#000'; c.fillRect(0, 0, canvas.width, canvas.height);
    const wide = w * q / g.mm * dpr, high = h * q / g.mm * dpr;
    c.drawImage(picture, (canvas.width - wide) / 2, (canvas.height - high) / 2, wide, high);
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    const X = (u) => W / 2 + (u - g.u) / g.mm, Y = (v) => H / 2 - (v - g.v) / g.mm;
    for (const [l, im] of seen.lines) this.outline(c, l, im, { p, cut, w, h, q, g, at, X, Y, W, H, still });
    this.marks(c, plane, { W, H, X, Y, f, two, still, at });
    if (p.scrub) {
      const mid = this.flat(this.centre)[plane.w], r = this.reach[plane.w];
      p.scrub.min = (mid - r).toFixed(1); p.scrub.max = (mid + r).toFixed(1); p.scrub.value = at.toFixed(1);
    }
  }
  colour(px, [im, l], cut) {
    const v = cut(im, l.place, im.kind !== 'labels' && !l.film, 'over'), n = v.length;
    if (im.kind === 'labels') {
      const rgb = im.rgb || (im.rgb = im.table.map(([, c]) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16))));
      for (let i = 0; i < n; i++) if (v[i]) { const c = rgb[v[i] - 1]; for (let k = 0; k < 3; k++) px[4 * i + k] = px[4 * i + k] * 0.5 + c[k] * 0.5; }
      return;
    }
    const [lo, hi] = l.film ? l.film.range() : im.range, scale = LX.scale[l.scale], both = lo < 0;
    for (let i = 0; i < n; i++) {
      if (!v[i]) continue;
      const x = v[i] * im.step, t = Math.min(1, Math.max(0, (x - lo) / (hi - lo))), s = 3 * Math.round(t * 255);
      const o = both ? Math.min(0.9, Math.abs(x) / hi * 2.2) : 0.72;
      for (let k = 0; k < 3; k++) px[4 * i + k] = px[4 * i + k] * (1 - o) + scale[s + k] * o;
    }
  }
  outline(c, l, im, { p, cut, w, h, q, g, at, X, Y, W, H, still }) {
    const key = LX.lines[l.key], { u, v } = p.plane;
    c.strokeStyle = key.colour; c.lineWidth = still === undefined ? 1.4 : 0.8; c.setLineDash(key.dash && still === undefined ? key.dash : []); c.beginPath();
    if (l.surface) LX.cortex.section(l.surface, this.F, p.plane.w, at, (a) => { for (let i = 0; i < a.length; i += 6) { const x = X(a[i + u]), y = Y(a[i + v]), r = X(a[i + 3 + u]), s = Y(a[i + 3 + v]); if ((x > -9 || r > -9) && x < W + 9 && y > -9 && y < H + 9) { c.moveTo(x, y); c.lineTo(r, s); } } });
    else {
      const raw = cut(im, l.place, false, 'line'), f = new Float32Array(raw.length), codes = l.codes;
      for (let i = 0; i < f.length; i++) f[i] = l.bit ? ((raw[i] & l.bit) ? 1 : 0) : codes ? (codes.includes(raw[i]) ? 1 : 0) : raw[i] ? 1 : 0;
      const x0 = W / 2 - (w - 1) / 2 * q / g.mm, y0 = H / 2 - (h - 1) / 2 * q / g.mm, s = q / g.mm;
      const soft = LX.soft(f, w, h), pieces = [];
      LX.contour(soft, w, h, (a, b, d, e) => { pieces.push(x0 + a * s, y0 + b * s, x0 + d * s, y0 + e * s); });
      if (key.dash && still === undefined) for (const run of LX.joined(pieces)) { c.moveTo(run[0], run[1]); for (let i = 2; i < run.length; i += 2) c.lineTo(run[i], run[i + 1]); }
      else for (let i = 0; i < pieces.length; i += 4) { c.moveTo(pieces[i], pieces[i + 1]); c.lineTo(pieces[i + 2], pieces[i + 3]); }
    }
    c.stroke(); c.setLineDash([]);
  }
  marks(c, plane, { W, H, X, Y, f, two, still, at }) {
    c.font = `600 ${still === undefined ? 12 : 9}px ui-sans-serif, system-ui, sans-serif`; c.fillStyle = 'rgba(255,255,255,0.85)'; c.textBaseline = 'top';
    c.textAlign = 'left'; c.fillText(plane.marks[0], 6, 6); c.textAlign = 'right'; c.fillText(plane.marks[1], W - 6, 6);
    if (still !== undefined) { c.textAlign = 'left'; c.textBaseline = 'bottom'; c.fillText(`${at.toFixed(0)} mm`, 5, H - 4); return; }
    if (this.cross) {
      const x = X(f[plane.u]), y = Y(f[plane.v]);
      c.strokeStyle = 'rgba(255,255,255,0.62)'; c.lineWidth = 1; c.beginPath();
      c.moveTo(0, y); c.lineTo(x - 7, y); c.moveTo(x + 7, y); c.lineTo(W, y); c.moveTo(x, 0); c.lineTo(x, y - 7); c.moveTo(x, y + 7); c.lineTo(x, H); c.stroke();
    }
    const tag = (words, x, side) => { c.font = '600 11px ui-sans-serif, system-ui, sans-serif'; const w = c.measureText(words).width + 12, l = side < 0 ? x - w : x; c.fillStyle = 'rgba(0,0,0,0.66)'; c.fillRect(l, H - 22, w, 18); c.fillStyle = '#fff'; c.textAlign = 'left'; c.textBaseline = 'middle'; c.fillText(words, l + 6, H - 12.5); };
    if (two) {
      const x = this.bar * W;
      c.strokeStyle = '#fff'; c.lineWidth = 2; c.beginPath(); c.moveTo(x, 0); c.lineTo(x, H); c.stroke();
      c.fillStyle = '#fff'; c.beginPath(); c.arc(x, H / 2, 9, 0, 7); c.fill();
      c.fillStyle = '#111'; c.beginPath(); c.moveTo(x - 5.5, H / 2); c.lineTo(x - 2, H / 2 - 3.5); c.lineTo(x - 2, H / 2 + 3.5); c.moveTo(x + 5.5, H / 2); c.lineTo(x + 2, H / 2 - 3.5); c.lineTo(x + 2, H / 2 + 3.5); c.fill();
      const [a, b] = [this.picture(this.a), this.picture(this.b)].map((s) => s.short || s.words);
      if (W > 190) { tag(a, x - 6, -1); tag(b, x + 6, 1); }
    } else if (this.b && W > 120) tag((this.second ? this.picture(this.b) : this.picture(this.a)).words, 4, 1);
  }
  async say(seen) {
    const p = this.place, parts = [];
    const world = this.world ? this.world.from_template && await LX.warp(this.world.from_template, p) : p;
    if (this.world) parts.push(`${this.world.template} ${p.map((v) => v.toFixed(0)).join(', ')} mm`); else parts.push(`Place ${p.map((v) => v.toFixed(1)).join(', ')} mm`);
    if (world) { const w = await LX.where(world); if (w) parts.push(this.world ? w.split(' · ').slice(1).join(' · ') : w); }
    if (seen.over && seen.over[0].kind !== 'labels') {
      const [im, l] = seen.over, v = LX.at(im, l.place ? LX.apply(LX.inverse(l.place), p) : p), film = l.film;
      parts.push(`${l.words}: ${v || film ? `${LX.fixed(v, film ? film.step : im.step)}${film ? ' %' : im.unit ? ` ${im.unit}` : ''}` : 'no value here'}`);
    }
    this.said.textContent = parts.filter(Boolean).join(' · ');
  }
};
