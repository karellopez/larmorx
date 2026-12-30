/* SPDX-License-Identifier: Apache-2.0
 * A functional run over time: its signals, its carpet and its volumes on one axis. A volume chosen anywhere is chosen everywhere, and
 * a row of the carpet is a place in the head. */
'use strict';
/* A run's volumes: how far each cell is from its own mean, in per cent of the brain's (rows: cells, group after group). */
LX.Film = class {
  constructor(run) { this.run = run; this.f = run.film; this.step = this.f.step; this.t = -1; }
  range() { const r = +(6 * this.step).toPrecision(1); return [-r, r]; }
  ready() {
    return this.made || (this.made = (async () => {
      const [cells, change] = await Promise.all([LX.image(this.f.cells), LX.data(this.f.change)]), n = cells.data.length, start = new Map(); let total = 0;
      for (const [g, , count] of this.f.groups) { start.set(g, total); total += count; }
      this.cells = cells; this.change = change; this.n = total; this.T = this.f.volumes; this.where = new Int32Array(total); this.row = new Int32Array(n).fill(-1);
      const next = new Map(start);
      for (let i = 0; i < n; i++) { const g = cells.data[i]; if (g) { const r = next.get(g); next.set(g, r + 1); this.where[r] = i; this.row[i] = r; } }
      const mean = await LX.image(this.run.mean); this.base = new Float32Array(total);
      for (let r = 0; r < total; r++) this.base[r] = LX.at(mean, this.centre(r)) / mean.step;
      this.gray = this.f.level / 100 / mean.step;
      this.now = { ...cells, kind: 'numbers', step: this.step, data: new Float32Array(n) }; this.full = { ...cells, kind: 'picture', step: 1, data: new Float32Array(n) };
    })());
  }
  /* The middle of a row's cell, in the run's own space. */
  centre(r) { const i = this.where[r], [nx, ny] = this.cells.shape; return LX.apply(this.cells.affine, [i % nx, Math.floor(i / nx) % ny, Math.floor(i / nx / ny)]); }
  fill() {
    const t = Math.min(this.T - 1, LX.state.volume);
    if (t === this.t) return;
    this.t = t;
    for (let r = 0, k = t; r < this.n; r++, k += this.T) { const i = this.where[r], v = this.change[k]; this.now.data[i] = v; this.full.data[i] = this.base[r] + v * this.step * this.gray; }
  }
  async image() { await this.ready(); this.fill(); return this.now; }
  async whole() { await this.ready(); this.fill(); return this.full; }
  /* The row at a place of the T1w's space, -1 where the run has none. */
  at(p) {
    const [x, y, z] = LX.apply(this.cells.inv, LX.apply(LX.inverse(this.run.place), p)).map(Math.round), [nx, ny, nz] = this.cells.shape;
    return x < 0 || y < 0 || z < 0 || x >= nx || y >= ny || z >= nz ? -1 : this.row[x + nx * (y + ny * z)];
  }
  course(r) { return Float64Array.from(this.change.subarray(r * this.T, (r + 1) * this.T), (v) => v * this.step); }
  /* Every row freed from its slow drift (a parabola) and divided by its spread, for the carpet. */
  even() {
    if (this.z) return this.z;
    const { T, n, change } = this, t = Float64Array.from({ length: T }, (_, i) => 2 * i / (T - 1) - 1), base = [];
    for (const f of [() => 1, (x) => x, (x) => x * x]) { const b = Float64Array.from(t, f); for (const a of base) { let d = 0; for (let i = 0; i < T; i++) d += a[i] * b[i]; for (let i = 0; i < T; i++) b[i] -= d * a[i]; } const l = Math.hypot(...b); base.push(b.map((v) => v / l)); }
    const z = this.z = new Float32Array(n * T);
    for (let r = 0; r < n; r++) {
      const o = r * T; let a = 0, b = 0, c = 0, s = 0;
      for (let i = 0; i < T; i++) { const v = change[o + i]; a += v * base[0][i]; b += v * base[1][i]; c += v * base[2][i]; }
      for (let i = 0; i < T; i++) { const v = change[o + i] - a * base[0][i] - b * base[1][i] - c * base[2][i]; z[o + i] = v; s += v * v; }
      s = Math.sqrt(s / Math.max(1, T - 3)) || 1; for (let i = 0; i < T; i++) z[o + i] /= s;
    }
    return z;
  }
  /* The rows of each group in the order of their likeness to the group's own mean course. */
  alike() {
    if (this.likeness) return this.likeness;
    const z = this.even(), { T, n } = this, order = Int32Array.from({ length: n }, (_, i) => i), score = new Float32Array(n);
    let from = 0;
    for (const [, , count] of this.f.groups) {
      const m = new Float64Array(T); for (let r = from; r < from + count; r++) for (let i = 0; i < T; i++) m[i] += z[r * T + i];
      for (let r = from; r < from + count; r++) { let s = 0; for (let i = 0; i < T; i++) s += m[i] * z[r * T + i]; score[r] = s; }
      order.subarray(from, from + count).sort((a, b) => score[b] - score[a]); from += count;
    }
    return (this.likeness = order);
  }
};

/* The signals, one above the other, and the carpet below them. */
LX.Time = class {
  constructor(run, signals, film) {
    const { el } = LX;
    Object.assign(this, { run, film, T: run.volumes || film.f.volumes, tr: run.repetition || 1, order: 'alike', extra: null });
    this.col = (name) => { const k = run.signals ? run.signals.names.indexOf(name) : -1; return k < 0 ? null : signals.subarray(k * this.T, (k + 1) * this.T); };
    this.marked = new Set(run.marked || []);
    this.tracks = el('div', { class: 'tracks' }); this.line = el('i', { class: 'cursor', 'aria-hidden': 'true' }); this.ghost = el('i', { class: 'cursor ghost', 'aria-hidden': 'true' });
    this.over = el('div', { class: 'over', tabindex: 0, role: 'slider', 'aria-label': 'Volume of the run. Arrow keys: the next one; with Shift, ten; Home, End: the first, the last; Space plays.', 'aria-valuemin': 1, 'aria-valuemax': this.T }, this.ghost, this.line);
    this.axis = el('div', { class: 'axis' }); this.build();
    this.box = el('div', { class: 'time' }, this.controls(), el('div', { class: 'tracks-frame' }, this.tracks, this.axis, this.over));
    this.ask = LX.painter(this.box, () => this.paint());
    LX.on('volume', () => { this.move(); }); LX.on('place', (p) => { this.here(p); });
    if (LX.state.place) this.here(LX.state.place);
    this.wire();
  }
  controls() {
    const { el } = LX, b = (words, label, f) => el('button', { type: 'button', 'aria-label': label, title: label, onclick: f }, words);
    this.number = el('input', { type: 'number', min: 1, max: this.T, 'aria-label': 'Volume', onchange: () => this.pick(this.number.value - 1) });
    this.when = el('span', { class: 'when' }); this.playing = b('Play', 'Play the run (Space)', () => this.play());
    const marks = [...this.marked].sort((x, y) => x - y), hop = (d) => { const v = LX.state.volume, m = d > 0 ? marks.find((x) => x > v) : marks.filter((x) => x < v).pop(); if (m !== undefined) this.pick(m); };
    return el('div', { class: 'bar' },
      LX.field('Volume', el('div', { class: 'choice' }, b('‹', 'The volume before', () => this.pick(LX.state.volume - 1)), this.number, b('›', 'The next volume', () => this.pick(LX.state.volume + 1)), this.playing)), this.when,
      marks.length ? LX.field(`${marks.length} marked`, el('div', { class: 'choice' }, b('‹ before', 'The marked volume before this one', () => hop(-1)), b('next ›', 'The next marked volume', () => hop(1)))) : null,
      this.film ? LX.field('Rows', LX.choice('Order of the rows', [['alike', 'By likeness', 'Within each group: first the rows that follow the group\'s mean most'], ['place', 'By place', 'As the voxels lie in the head, slice after slice']], 'alike', (id) => { this.order = id; this.carpet = null; this.ask(); })) : null);
  }
  pick(v) { LX.set('volume', Math.max(0, Math.min(this.T - 1, Math.round(v) || 0)), this); }
  play() {
    if (this.timer) { clearInterval(this.timer); this.timer = null; this.playing.textContent = 'Play'; return; }
    this.playing.textContent = 'Stop'; this.timer = setInterval(() => { if (!this.box.isConnected) { clearInterval(this.timer); return; } this.pick((LX.state.volume + 1) % this.T); }, 125);
  }
  build() {
    const per = (name) => { const v = this.col(name); if (!v) return null; let s = 0, n = 0; for (const x of v) if (Number.isFinite(x)) { s += x; n++; } const m = s / n; return v.map((x) => (x / m - 1) * 100); };
    const turns = ['rot_x', 'rot_y', 'rot_z'].map((n) => { const v = this.col(n); return v && v.map((x) => x * 180 / Math.PI); });
    const all = [
      { id: 'fd', words: 'Motion', note: 'framewise displacement', unit: 'mm', limit: 0.5, zero: true, lines: [['', this.col('framewise_displacement')]] },
      { id: 'dvars', words: 'Signal change', note: 'standardised DVARS', unit: '', limit: 1.5, lines: [['', this.col('std_dvars')]] },
      { id: 'move', words: 'Head shifts', note: 'from its place at the reference volume', unit: 'mm', lines: [['right', this.col('trans_x')], ['front', this.col('trans_y')], ['up', this.col('trans_z')]] },
      { id: 'turn', words: 'Head turns', note: 'about the axes to the right, to the front and up', unit: '°', lines: [['nod', turns[0]], ['tilt', turns[1]], ['shake', turns[2]]] },
      { id: 'mean', words: 'Mean signals', note: 'around their own mean', unit: '%', lines: [['brain', per('global_signal')], ['white', per('white_matter')], ['fluid', per('csf')]] },
      { id: 'extra', words: 'Any other signal', note: '', unit: '', lines: [['', null]], select: true },
      { id: 'here', words: 'Under the cross', note: 'this voxel around its mean', unit: '%', lines: [['', null]], here: true },
    ];
    this.rows = all.filter((t) => t.here ? this.film : t.select ? this.run.signals : t.lines.some((l) => l[1]));
    for (const t of this.rows) {
      const { el } = LX; t.values = el('div', { class: 'values' });
      t.head = el('div', { class: 'track-head', title: t.note || null }, el('b', {}, t.words, t.unit ? el('small', {}, ` ${t.unit}`) : null), t.select ? this.chooser(t) : null, t.values);
      t.plot = el('div', { class: 'track-plot' }); this.tracks.append(el('div', { class: `track track-${t.id}` }, t.head, t.plot));
    }
    if (this.film) {
      this.names = LX.el('div', { class: 'track-head carpet-names' }); this.canvas = LX.el('canvas', { class: 'carpet', 'aria-hidden': 'true' });
      this.tracks.append(LX.el('div', { class: 'track track-carpet' }, this.names, LX.el('div', { class: 'track-plot' }, this.canvas)));
    }
  }
  chooser(t) {
    const names = this.run.signals.names, s = LX.el('select', { 'aria-label': 'Signal', onchange: () => { t.lines[0][1] = this.col(s.value); this.ask(); } }, names.map((n) => LX.el('option', { value: n }, n)));
    s.value = names.includes('a_comp_cor_00') ? 'a_comp_cor_00' : names[0]; t.lines[0][1] = this.col(s.value); return s;
  }
  async here(p) {
    if (!this.film) return;
    await this.film.ready();
    const r = this.film.at(p), t = this.rows.find((x) => x.here); this.found = r; t.lines[0][1] = r < 0 ? null : this.film.course(r); this.ask();
  }
  /* The middle of what the run holds, in the T1w's space. */
  middle() { const c = [0, 0, 0], n = this.film.n; for (let r = 0; r < n; r++) { const p = this.film.centre(r); for (let k = 0; k < 3; k++) c[k] += p[k] / n; } return LX.apply(this.run.place, c); }
  paint() {
    const W = this.over.clientWidth, svg = LX.svg, colours = [1, 2, 3].map((k) => `var(--s${k})`);
    if (!W) return;
    const X = (i) => (i + 0.5) / this.T * W;
    for (const t of this.rows) {
      const lines = t.lines.filter((l) => l[1]), H = t.lines.length > 1 ? 74 : 52; t.plot.replaceChildren();
      if (!lines.length) { t.plot.append(LX.el('p', { class: 'nothing' }, t.here ? 'The run has no voxel under the cross. ' : 'Nothing to show.', t.here ? LX.el('button', { type: 'button', class: 'link', onclick: () => LX.set('place', this.middle(), this) }, 'Go to its middle') : null)); continue; }
      let lo = Infinity, hi = -Infinity; const calm = this.run.unsteady || 0;   // (the first volumes, before the signal is steady, would press all others flat)
      for (const [, v] of lines) for (let i = calm; i < v.length; i++) if (Number.isFinite(v[i])) { lo = Math.min(lo, v[i]); hi = Math.max(hi, v[i]); }
      if (t.zero) lo = 0; if (t.limit) hi = Math.max(hi, t.limit * 1.1); if (hi === lo) hi = lo + 1; t.digits = Math.max(0, Math.min(5, 2 - Math.floor(Math.log10(hi - lo) + 1e-9)));
      const Y = (v) => Math.max(-9, Math.min(H + 9, H - 5 - (v - lo) / (hi - lo) * (H - 10))), g = svg('svg', { width: W, height: H, 'aria-hidden': 'true' });
      for (const m of this.marked) g.append(svg('rect', { x: m / this.T * W, y: 0, width: Math.max(1, W / this.T), height: H, class: 'mark' }));
      if (lo < 0 && hi > 0) g.append(svg('line', { x1: 0, x2: W, y1: Y(0), y2: Y(0), class: 'grid' }));
      if (t.limit) g.append(svg('line', { x1: 0, x2: W, y1: Y(t.limit), y2: Y(t.limit), class: 'limit' }));
      lines.forEach(([, v], k) => {
        let d = '', pen = false; for (let i = 0; i < v.length; i++) { if (!Number.isFinite(v[i])) { pen = false; continue; } d += `${pen ? 'L' : 'M'}${X(i).toFixed(1)} ${Y(v[i]).toFixed(1)}`; pen = true; }
        g.append(svg('path', { d, class: 'signal', style: `stroke:${colours[k]}` }));
      });
      t.plot.append(g, LX.el('span', { class: 'top' }, LX.short(hi, 2)), LX.el('span', { class: 'low' }, LX.short(lo, 2)));
    }
    this.drawAxis(W, X); if (this.film) this.drawCarpet(W); this.move();
  }
  drawAxis(W) {
    const total = this.T * this.tr, steps = [10, 20, 30, 60, 120, 300, 600, 1200], step = steps.find((s) => total / s <= W / 70) || 1800;
    this.axis.replaceChildren(...Array.from({ length: Math.floor(total / step) + 1 }, (_, i) => LX.el('span', { style: `left:${(i * step / total * 100).toFixed(2)}%` }, LX.clock(i * step))));
  }
  async drawCarpet(W) {
    await this.film.ready();
    const groups = this.film.f.groups, dpr = Math.min(window.devicePixelRatio || 1, 2), gap = 3, H = Math.max(400, 26 * groups.length), space = H - gap * (groups.length - 1), weight = (g) => g[2] * ([8, 9, 10, 11].includes(g[0]) ? 1 : 3), total = groups.reduce((s, g) => s + weight(g), 0);   // (the grey matter's lines are drawn three times as high)
    const least = 17, small = groups.filter((g) => weight(g) / total * space < least), rest = space - least * small.length, large = groups.filter((g) => !small.includes(g)).reduce((s, g) => s + weight(g), 0);
    this.bands = []; let y = 0, from = 0;
    for (const g of groups) { const h = small.includes(g) ? least : weight(g) / large * rest; this.bands.push({ g, y, h, from, count: g[2] }); y += h + gap; from += g[2]; }
    const c = this.canvas, pw = Math.round(W * dpr), ph = Math.round(H * dpr); c.style.height = `${H}px`;
    if (!this.carpet || this.carpet.ph !== ph) {
      const z = this.film.even(), T = this.T, order = this.order === 'alike' ? this.film.alike() : null, sheet = document.createElement('canvas'); sheet.width = T; sheet.height = ph;
      const pen = sheet.getContext('2d'), im = pen.createImageData(T, ph), sum = new Float32Array(T); this.lines = new Int32Array(ph).fill(-1);
      const means = [], paint = [];
      for (const b of this.bands) {
        const y0 = Math.round(b.y * dpr), y1 = Math.round((b.y + b.h) * dpr);
        for (let j = y0; j < y1; j++) {
          const r0 = b.from + Math.floor((j - y0) / (y1 - y0) * b.count), r1 = Math.max(r0 + 1, b.from + Math.floor((j - y0 + 1) / (y1 - y0) * b.count)); sum.fill(0);
          for (let r = r0; r < r1; r++) { const o = (order ? order[r] : r) * T; for (let i = 0; i < T; i++) sum[i] += z[o + i]; }
          const m = Float32Array.from(sum, (v) => v / (r1 - r0)); let s = 0; for (const v of m) s += v * v; means.push(Math.sqrt(s / T)); paint.push([j, m]); this.lines[j] = order ? order[r0] : r0;
        }
      }
      means.sort((a, b) => a - b); const reach = 2.4 * means[Math.floor(means.length * 0.6)] || 1;
      for (const [j, m] of paint) for (let i = 0; i < T; i++) { const v = 128 + m[i] / reach * 127, k = 4 * (j * T + i); im.data[k] = im.data[k + 1] = im.data[k + 2] = v; im.data[k + 3] = 255; }
      pen.putImageData(im, 0, 0); this.carpet = sheet; this.carpet.ph = ph;
      this.names.style.height = `${H}px`; this.names.replaceChildren(...this.bands.map((b) => LX.el('span', { style: `top:${b.y.toFixed(1)}px;height:${b.h.toFixed(1)}px`, title: `${b.count.toLocaleString('en')} ${this.film.f.joined.join('') === '111' ? 'voxels' : 'cells'}` }, b.g[1])));
    }
    c.width = pw; c.height = ph; const pen = c.getContext('2d'); pen.imageSmoothingEnabled = false; pen.clearRect(0, 0, pw, ph); pen.drawImage(this.carpet, 0, 0, pw, ph);
    if (this.found >= 0) { const j = this.nearLine(this.found); if (j >= 0) { pen.fillStyle = LX.css('--accent-ink'); const y0 = j; pen.beginPath(); pen.moveTo(0, y0 - 6 * dpr); pen.lineTo(10 * dpr, y0); pen.lineTo(0, y0 + 6 * dpr); pen.fill(); pen.beginPath(); pen.moveTo(pw, y0 - 6 * dpr); pen.lineTo(pw - 10 * dpr, y0); pen.lineTo(pw, y0 + 6 * dpr); pen.fill(); } }
  }
  /* The line of the carpet a row was drawn into. */
  nearLine(row) {
    const b = this.bands.find((x) => row >= x.from && row < x.from + x.count); if (!b) return -1;
    let k = row; if (this.order === 'alike') { const o = this.film.alike(); k = b.from; while (o[k] !== row) k++; }
    return Math.round((b.y + (k - b.from + 0.5) / b.count * b.h) * Math.min(window.devicePixelRatio || 1, 2));
  }
  move() {
    const v = Math.min(this.T - 1, LX.state.volume), at = this.hover ?? v;
    this.line.style.left = `${(v + 0.5) / this.T * 100}%`; this.ghost.hidden = this.hover === null || this.hover === undefined; if (!this.ghost.hidden) this.ghost.style.left = `${(this.hover + 0.5) / this.T * 100}%`;
    this.number.value = v + 1; this.when.textContent = `of ${this.T} · ${LX.clock(v * this.tr)}${this.marked.has(v) ? ' · marked' : ''}`;
    this.over.setAttribute('aria-valuenow', v + 1); this.over.setAttribute('aria-valuetext', `volume ${v + 1}, ${LX.clock(v * this.tr)}${this.marked.has(v) ? ', marked' : ''}`);
    for (const t of this.rows) t.values.replaceChildren(...t.lines.filter((l) => l[1]).map(([name, x], k) => LX.el('span', {}, t.lines.length > 1 ? LX.el('i', { class: 'line', style: `--c:var(--s${k + 1})` }) : null, name ? `${name} ` : '', LX.el('b', {}, Number.isFinite(x[at]) ? x[at].toFixed(t.digits ?? 2) : 'none'))));
  }
  wire() {
    const o = this.over; let held = false; const at = (e) => { const r = o.getBoundingClientRect(); return Math.max(0, Math.min(this.T - 1, Math.floor((e.clientX - r.left) / r.width * this.T))); };
    o.addEventListener('pointerdown', (e) => { if (e.button) return; held = true; o.setPointerCapture(e.pointerId); this.pick(at(e)); this.row(e); });
    o.addEventListener('pointermove', (e) => { if (held) this.pick(at(e)); this.hover = e.pointerType === 'mouse' && !held ? at(e) : null; this.move(); });
    for (const n of ['pointerup', 'pointercancel']) o.addEventListener(n, () => { held = false; }); o.addEventListener('pointerleave', () => { this.hover = null; this.move(); });
    o.addEventListener('keydown', (e) => {
      const s = e.shiftKey ? 10 : 1, v = LX.state.volume, k = { ArrowRight: v + s, ArrowUp: v + s, ArrowLeft: v - s, ArrowDown: v - s, Home: 0, End: this.T - 1, PageUp: v + 10, PageDown: v - 10 }[e.key];
      if (k !== undefined) { e.preventDefault(); this.pick(k); } else if (e.key === ' ') { e.preventDefault(); this.play(); }
    });
  }
  /* A click in the carpet: the place of the row under it. */
  row(e) {
    if (!this.film || !this.lines) return;
    const r = this.canvas.getBoundingClientRect(), j = Math.floor((e.clientY - r.top) * Math.min(window.devicePixelRatio || 1, 2)); if (j < 0 || j >= this.lines.length) return;
    let row = this.lines[j]; if (row < 0) return;
    LX.set('place', LX.apply(this.run.place, this.film.centre(row)), this);
  }
};
