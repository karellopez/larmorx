/* SPDX-License-Identifier: Apache-2.0
 * The cortex: its surfaces as lines on the cuts, and in space with the maps on them. One WebGL 2 canvas, drawn when something changes. How the
 * triangles are lit and a place is found under the pointer follows this project's documentation site (static/js/surface.js). */
'use strict';
{
  let made = null;
  const parts = [];   // [{h, n, faces, shapes: {white, pial, inflated}: Float32Array x y z ..., maps, cortex, parcels, names}]
  const sections = new Map();
  LX.cortex = {
    parts,
    /* The surfaces' numbers, made once. */
    ready() {
      if (!made) {
        made = (async () => {
          for (const h of ['L', 'R']) {
            const s = LX.doc.surfaces.halves[h], n = s.vertices, m = s.triangles, part = { h, n, m, shapes: {}, maps: {}, names: s.names };
            const f = LX.sums(await LX.data(s.faces), 3); part.faces = new Uint32Array(3 * m);
            for (let i = 0; i < m; i++) for (let k = 0; k < 3; k++) part.faces[3 * i + k] = f[k * m + i];
            for (const [name, spec] of Object.entries(s.shapes)) {
              const v = LX.sums(await LX.data(spec), 3), p = new Float32Array(3 * n);
              for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) p[3 * i + k] = v[k * n + i] * spec.step;
              part.shapes[name] = p;
            }
            for (const [name, spec] of Object.entries(s.maps)) part.maps[name] = Float32Array.from(await LX.data(spec), (v) => v * spec.step);
            part.cortex = Uint8Array.from(await LX.data(s.cortex));
            if (s.parcels) part.parcels = Int16Array.from(await LX.data(s.parcels), (v) => v - 1);
            parts.push(part);
          }
          return parts;
        })();
      }
      return made;
    },
    /* Where a plane across the viewer's direction ``w`` at ``at`` cuts a surface: pieces of lines, both ends as three numbers in the viewer's
     * directions F. The triangles lie in order of where they begin along w, so only those near the plane are looked at. */
    section(shape, F, w, at, emit) {
      for (const part of parts) {
        const key = `${shape}|${part.h}|${F.flat().join()}`;
        let s = sections.get(key);
        if (!s) {
          const p = part.shapes[shape], q = new Float32Array(p.length);
          for (let i = 0; i < p.length; i += 3) for (let c = 0; c < 3; c++) q[i + c] = F[0][c] * p[i] + F[1][c] * p[i + 1] + F[2][c] * p[i + 2];
          s = { q, by: [null, null, null] }; sections.set(key, s);
        }
        const q = s.q, f = part.faces;
        if (!s.by[w]) {
          const m = part.m, low = new Float32Array(m); let far = 0;
          for (let i = 0; i < m; i++) { const a = q[3 * f[3 * i] + w], b = q[3 * f[3 * i + 1] + w], c = q[3 * f[3 * i + 2] + w], l = Math.min(a, b, c); low[i] = l; far = Math.max(far, Math.max(a, b, c) - l); }
          const base = Math.floor(low.reduce((x, y) => Math.min(x, y), Infinity)), bins = 260, start = new Uint32Array(bins + 1), order = new Uint32Array(m), bin = (v) => Math.min(bins - 1, Math.max(0, Math.floor(v - base)));
          for (let i = 0; i < m; i++) start[bin(low[i]) + 1]++;
          for (let i = 0; i < bins; i++) start[i + 1] += start[i];
          const fill = start.slice(); for (let i = 0; i < m; i++) order[fill[bin(low[i])]++] = i;
          s.by[w] = { base, start, order, far: Math.min(far, 12), bin };
        }
        const { base, start, order, far, bin } = s.by[w], out = [];
        if (at < base) continue;
        for (let k = start[bin(at - far - 1)]; k < start[bin(at) + 1]; k++) {
          const i = 3 * order[k], v = [3 * f[i], 3 * f[i + 1], 3 * f[i + 2]], d = v.map((x) => q[x + w] - at);
          const up = (d[0] >= 0) + (d[1] >= 0) + (d[2] >= 0);
          if (up === 0 || up === 3) continue;
          for (let e = 0; e < 3; e++) {
            const a = e, b = (e + 1) % 3;
            if ((d[a] >= 0) === (d[b] >= 0)) continue;
            const t = d[a] / (d[a] - d[b]);
            for (let c = 0; c < 3; c++) out.push(q[v[a] + c] * (1 - t) + q[v[b] + c] * t);
          }
        }
        emit(out);
      }
    },
  };
}

/* The cortex in space. */
LX.Cortex = class {
  constructor(runs) {
    const { el } = LX, half = LX.doc.surfaces.halves.L, self = this;
    this.shape = 'pial'; this.map = half.maps.thickness ? 'thickness' : Object.keys(half.maps)[0]; this.halves = 'LR'; this.zoom = 1; this.pick = null; this.turn = [-1.75, 0.16]; this.runs = runs.filter((r) => r.steady);
    const maps = [];
    if (half.maps.sulc) maps.push(['sulc', 'Folds', 'The depth of the folds (FreeSurfer: sulc)']);
    if (half.maps.curv) maps.push(['curv', 'Curvature']);
    if (half.maps.thickness) maps.push(['thickness', 'Thickness']);
    if (half.parcels) maps.push(['parcels', 'Parcels', 'The regions of the Desikan-Killiany atlas']);
    if (this.runs.length) maps.push(['steady', 'Steadiness', 'The chosen run\'s signal over its noise, in the middle of the cortex']);
    this.canvas = el('canvas', { tabindex: 0, role: 'img', 'aria-label': 'The cortex in space. Arrow keys turn it.' });
    this.said = el('p', { class: 'said', 'aria-live': 'polite' }); this.scaleBox = el('div', { class: 'scale' });
    this.box = el('div', { class: 'viewer cortex' },
      el('div', { class: 'bar' },
        LX.field('Surface', LX.choice('Surface', [['pial', 'Outer', 'Where the cortex meets the fluid (pial)'], ['white', 'White', 'Where it meets the white matter'], ['inflated', 'Inflated', 'The folds blown up, so that their floor is seen']], this.shape, (id) => { this.shape = id; this.dirty = true; this.fit = null; this.ask(); })),
        LX.field('Colours', LX.choice('Colours', maps, this.map, (id) => { this.map = id; this.dirty = true; this.legend(); this.ask(); }))),
      el('div', { class: 'stage space' }, this.canvas),
      el('div', { class: 'under' }, this.said, this.scaleBox),
      el('div', { class: 'bar second' },
        LX.field('Seen from', LX.choice('Seen from', [['l', 'Left'], ['r', 'Right'], ['a', 'Front'], ['p', 'Back'], ['s', 'Above'], ['i', 'Below']], 'l', (id) => { this.fit = null; this.turn = { l: [-Math.PI / 2, 0], r: [Math.PI / 2, 0], a: [Math.PI, 0], p: [0, 0], s: [0, Math.PI / 2], i: [0, -Math.PI / 2] }[id].slice(); this.zoom = 1; this.ask(); })),
        LX.field('Halves', LX.choice('Halves', [['LR', 'Both'], ['L', 'Left'], ['R', 'Right']], 'LR', (id) => { this.halves = id; this.dirty = true; this.fit = null; this.ask(); })),
        LX.field('Size', el('div', { class: 'choice' }, el('button', { type: 'button', onclick: () => { this.zoom = Math.min(8, this.zoom * 1.3); this.ask(); }, 'aria-label': 'Larger' }, '+'), el('button', { type: 'button', onclick: () => { this.zoom = Math.max(0.6, this.zoom / 1.3); this.ask(); }, 'aria-label': 'Smaller' }, '−')))));
    this.ask = LX.painter(this.box, () => this.paint());
    LX.on('place', (p, by) => { if (by !== this) this.near(p); });
    LX.on('run', () => { if (this.map === 'steady') { this.dirty = true; this.legend(); this.ask(); } });
    let from = null; const c = this.canvas;
    c.addEventListener('pointerdown', (e) => { from = [e.clientX, e.clientY, ...this.turn]; this.moved = false; c.setPointerCapture(e.pointerId); });
    c.addEventListener('pointermove', (e) => {
      if (!from) return;
      if (Math.hypot(e.clientX - from[0], e.clientY - from[1]) > 4) this.moved = true;
      if (this.moved) { this.turn = [from[2] + (e.clientX - from[0]) * 0.009, Math.max(-1.6, Math.min(1.6, from[3] + (e.clientY - from[1]) * 0.009))]; this.ask(); }
    });
    c.addEventListener('pointerup', (e) => { if (from && !this.moved) this.find(e); from = null; });
    c.addEventListener('pointercancel', () => { from = null; });
    c.addEventListener('keydown', (e) => { const k = { ArrowLeft: [-0.12, 0], ArrowRight: [0.12, 0], ArrowUp: [0, -0.12], ArrowDown: [0, 0.12] }[e.key]; if (k) { e.preventDefault(); this.turn = [this.turn[0] + k[0], Math.max(-1.6, Math.min(1.6, this.turn[1] + k[1]))]; self.ask(); } });
    this.said.textContent = 'Drag to turn it. Select a point: the cross in every image moves there.';
    this.dirty = true; this.legend();
  }
  /* What the chosen map's colours stand for. */
  legend() {
    const s = { sulc: ['folds', 'top of a fold', 'floor'], curv: ['folds', 'outward', 'inward'], thickness: ['heat', '1 mm', '4 mm'], steady: ['cool', '0', `${this.top()}`] }[this.map];
    this.scaleBox.replaceChildren(...(s ? [LX.el('span', {}, s[1]), LX.el('i', { style: `background:${LX.bar(s[0])}` }), LX.el('span', {}, s[2])] : [LX.el('span', {}, 'one colour a parcel: select one for its name')]));
  }
  run() { const r = LX.doc.runs[LX.state.run]; return r && r.steady ? r : this.runs[0]; }
  top() { const r = this.run(); return r ? LX.doc.images[r.steady].range[1] : 0; }

  begin() {
    const gl = this.gl = this.canvas.getContext('webgl2', { antialias: true, alpha: false, preserveDrawingBuffer: true });
    if (!gl) return false;
    const program = gl.createProgram();
    for (const [kind, code] of [[gl.VERTEX_SHADER, `#version 300 es
      in vec3 p; in vec3 n; in vec3 c; uniform mat3 turn; uniform vec4 view; uniform vec3 middle; out vec3 colour; out vec3 normal; out vec3 at;
      void main() { vec3 q = turn * (p - middle); normal = turn * n; colour = c; at = p; gl_Position = vec4(q.x * view.x, q.z * view.y, q.y / 400.0, 1.0); }`],
    [gl.FRAGMENT_SHADER, `#version 300 es
      precision highp float; in vec3 colour; in vec3 normal; in vec3 at; uniform vec4 pick; out vec4 o;
      void main() { vec3 n = normalize(normal); float l = 0.42 + 0.5 * max(0.0, -n.y) + 0.16 * max(0.0, n.z); vec3 c = colour * l;
        if (pick.w > 0.0) { float d = distance(at, pick.xyz) / pick.w; float a = fwidth(d); c = mix(c, vec3(1.0), smoothstep(2.1 - a, 2.1, d) * (1.0 - smoothstep(3.6, 3.6 + a, d))); c = mix(c, vec3(0.05), smoothstep(2.6 - a, 2.6, d) * (1.0 - smoothstep(3.1, 3.1 + a, d))); }
        o = vec4(c, 1.0); }`]]) {
      const s = gl.createShader(kind); gl.shaderSource(s, code); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      gl.attachShader(program, s);
    }
    ['p', 'n', 'c'].forEach((a, i) => gl.bindAttribLocation(program, i, a));
    gl.linkProgram(program); gl.useProgram(program);
    this.loc = Object.fromEntries(['turn', 'view', 'pick', 'middle'].map((u) => [u, gl.getUniformLocation(program, u)]));
    gl.enable(gl.DEPTH_TEST);
    this.buffers = LX.cortex.parts.map((part) => {
      const index = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, index); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, part.faces, gl.STATIC_DRAW);
      return { index, p: gl.createBuffer(), n: gl.createBuffer(), c: gl.createBuffer() };
    });
    return true;
  }
  normals(part, shape) {
    part.lit = part.lit || {};
    if (part.lit[shape]) return part.lit[shape];
    const p = part.shapes[shape], f = part.faces, n = new Float32Array(p.length);
    for (let i = 0; i < f.length; i += 3) {
      const a = 3 * f[i], b = 3 * f[i + 1], c = 3 * f[i + 2], ux = p[b] - p[a], uy = p[b + 1] - p[a + 1], uz = p[b + 2] - p[a + 2], vx = p[c] - p[a], vy = p[c + 1] - p[a + 1], vz = p[c + 2] - p[a + 2];
      const x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
      for (const v of [a, b, c]) { n[v] += x; n[v + 1] += y; n[v + 2] += z; }
    }
    return (part.lit[shape] = n);
  }
  /* The half's place in space: the inflated halves are laid beside each other. */
  placed(part) {
    if (this.shape !== 'inflated') return part.shapes[this.shape];
    if (!part.apart) {
      const p = part.shapes.inflated, q = part.shapes.pial, mean = (a, k) => { let s = 0; for (let i = k; i < a.length; i += 3) s += a[i]; return s / (a.length / 3); };
      let edge = part.h === 'L' ? -Infinity : Infinity;
      for (let i = 0; i < p.length; i += 3) edge = part.h === 'L' ? Math.max(edge, p[i]) : Math.min(edge, p[i]);
      const by = [(part.h === 'L' ? -3 : 3) - edge, mean(q, 1) - mean(p, 1), mean(q, 2) - mean(p, 2)]; part.apart = Float32Array.from(p, (v, i) => v + by[i % 3]);
    }
    return part.apart;
  }
  async values(part) {
    if (this.map === 'parcels') return part.parcels;
    if (this.map !== 'steady') return part.maps[this.map];
    const r = this.run(), im = await LX.image(r.steady), back = LX.inverse(r.place), out = new Float32Array(part.n), w = part.shapes.white, p = part.shapes.pial;
    for (let i = 0; i < part.n; i++) out[i] = LX.at(im, LX.apply(back, [0, 1, 2].map((k) => (w[3 * i + k] + p[3 * i + k]) / 2)));
    return out;
  }
  async colours(part) {
    const v = this.now[part.h] = await this.values(part), out = new Float32Array(3 * part.n), none = [0.42, 0.4, 0.37];
    const rgb = this.map === 'parcels' ? part.names.map(([, c]) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) / 255)) : null;
    const [scale, lo, hi] = { sulc: [LX.scale.folds, -6, 7], curv: [LX.scale.folds, -0.2, 0.2], thickness: [LX.scale.heat, 1, 4], steady: [LX.scale.cool, 0, this.top()] }[this.map] || [];
    for (let i = 0; i < part.n; i++) {
      let c = none;
      if (rgb) { if (v[i] >= 0 && part.cortex[i] && rgb[v[i]]) c = rgb[v[i]]; }
      else if (this.map === 'sulc' || this.map === 'curv' || part.cortex[i]) { const s = 3 * Math.round(255 * Math.min(1, Math.max(0, (v[i] - lo) / (hi - lo)))); c = [scale[s] / 255, scale[s + 1] / 255, scale[s + 2] / 255]; }
      out[3 * i] = c[0]; out[3 * i + 1] = c[1]; out[3 * i + 2] = c[2];
    }
    return out;
  }
  async paint() {
    await LX.cortex.ready();
    if (this.gl === undefined && !this.begin()) { this.canvas.parentElement.hidden = true; this.said.textContent = 'This browser cannot draw in space (it has no WebGL 2). The lines of the same surfaces lie on the cuts of the T1w above.'; return; }
    const gl = this.gl; if (!gl || this.busy) { this.again = this.busy; return; }
    this.busy = true;
    if (this.dirty) {
      this.dirty = false; this.now = {};
      for (const [i, part] of LX.cortex.parts.entries()) {
        const b = this.buffers[i], c = await this.colours(part);
        for (const [name, data] of [['p', this.placed(part)], ['n', this.normals(part, this.shape)], ['c', c]]) { gl.bindBuffer(gl.ARRAY_BUFFER, b[name]); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW); }
      }
      const low = [1e9, 1e9, 1e9], high = [-1e9, -1e9, -1e9];
      for (const part of LX.cortex.parts) if (this.halves.includes(part.h)) { const p = this.placed(part); for (let i = 0; i < p.length; i++) { const k = i % 3; if (p[i] < low[k]) low[k] = p[i]; if (p[i] > high[k]) high[k] = p[i]; } }
      this.middle = low.map((v, k) => (v + high[k]) / 2); this.half = low.map((v, k) => (high[k] - v) / 2);
    }
    const c = this.canvas, dpr = Math.min(window.devicePixelRatio || 1, 2), W = Math.round(c.clientWidth * dpr), H = Math.round(c.clientHeight * dpr);
    if (W && H) {
      if (c.width !== W || c.height !== H) { c.width = W; c.height = H; }
      gl.viewport(0, 0, W, H); gl.clearColor(0.055, 0.052, 0.047, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const m = this.matrix();
      if (!this.fit) this.fit = [0, 2].map((r) => m[r].reduce((t, v, k) => t + Math.abs(v) * this.half[k], 0));   // (how far it reaches to the side and up, seen from here: kept while it is turned)
      const fit = this.zoom * Math.min(W / 2 / this.fit[0], H / 2 / this.fit[1]) * 0.94;
      gl.uniformMatrix3fv(this.loc.turn, false, new Float32Array([m[0][0], m[1][0], m[2][0], m[0][1], m[1][1], m[2][1], m[0][2], m[1][2], m[2][2]]));
      this.scale = fit / dpr;
      gl.uniform4f(this.loc.view, 2 * fit / W, 2 * fit / H, 0, 0); gl.uniform3f(this.loc.middle, ...this.middle);
      for (const [i, part] of LX.cortex.parts.entries()) {
        if (!this.halves.includes(part.h)) continue;
        const p = this.placed(part), k = this.pick && this.pick[0] === part.h ? 3 * this.pick[1] : -1, b = this.buffers[i];
        if (k >= 0) gl.uniform4f(this.loc.pick, p[k], p[k + 1], p[k + 2], 1); else gl.uniform4f(this.loc.pick, 0, 0, 0, 0);
        for (const [slot, name] of ['p', 'n', 'c'].entries()) { gl.bindBuffer(gl.ARRAY_BUFFER, b[name]); gl.enableVertexAttribArray(slot); gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 0, 0); }
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b.index); gl.drawElements(gl.TRIANGLES, part.faces.length, gl.UNSIGNED_INT, 0);
      }
      this.words();
    }
    this.busy = false; if (this.again || this.dirty) { this.again = false; this.ask(); }
  }
  /* The turn: x to the right, y away from the reader, z up. */
  matrix() {
    const [a, b] = this.turn, ca = Math.cos(a), sa = Math.sin(a), cb = Math.cos(b), sb = Math.sin(b);
    return [[ca, sa, 0], [-sa * cb, ca * cb, -sb], [-sa * sb, ca * sb, cb]].map((r) => r);
  }
  /* The vertex under the pointer, the nearest to the reader. */
  find(e) {
    const r = this.canvas.getBoundingClientRect(), x = (e.clientX - r.left - r.width / 2) / this.scale, z = -(e.clientY - r.top - r.height / 2) / this.scale, m = this.matrix(), c = this.middle;
    let best = null, depth = Infinity;
    for (const part of LX.cortex.parts) {
      if (!this.halves.includes(part.h)) continue;
      const p = this.placed(part);
      for (let i = 0; i < p.length; i += 3) {
        const a = p[i] - c[0], b = p[i + 1] - c[1], d = p[i + 2] - c[2], u = m[0][0] * a + m[0][1] * b + m[0][2] * d - x, w = m[2][0] * a + m[2][1] * b + m[2][2] * d - z, q = u * u + w * w;
        if (q > 3) continue;
        const y = m[1][0] * a + m[1][1] * b + m[1][2] * d + 2 * q;
        if (y < depth) { depth = y; best = [part.h, i / 3]; }
      }
    }
    if (!best) return;
    this.pick = best; this.ask();
    const part = LX.cortex.parts.find((q) => q.h === best[0]), w = part.shapes.white, p = part.shapes.pial;
    LX.set('place', [0, 1, 2].map((k) => (w[3 * best[1] + k] + p[3 * best[1] + k]) / 2), this);
  }
  /* The vertex nearest to a place in the head, marked when it is within 6 mm of the cortex. */
  async near(at) {
    await LX.cortex.ready();
    let best = null, d = 36;
    for (const part of LX.cortex.parts) { const w = part.shapes.white, p = part.shapes.pial; for (let i = 0; i < w.length; i += 3) { const x = (w[i] + p[i]) / 2 - at[0], y = (w[i + 1] + p[i + 1]) / 2 - at[1], z = (w[i + 2] + p[i + 2]) / 2 - at[2], q = x * x + y * y + z * z; if (q < d) { d = q; best = [part.h, i / 3]; } } }
    this.pick = best; this.ask();
  }
  words() {
    if (!this.pick || !this.now) return;
    const [h, i] = this.pick, part = LX.cortex.parts.find((p) => p.h === h), v = this.now[h][i], out = [h === 'L' ? 'Left half' : 'Right half'];
    if (part.parcels) { const k = part.parcels[i]; out.push(k >= 0 && part.names[k] ? part.names[k][0].replace(/^ctx-[lr]h-/, '') : 'no parcel'); }
    if (part.maps.thickness) out.push(`thickness ${part.maps.thickness[i].toFixed(2)} mm`);
    if (this.map === 'steady') out.push(`steadiness (tSNR) ${v.toFixed(1)}`);
    if (part.maps.sulc && this.map === 'sulc') out.push(`depth ${v.toFixed(2)} mm`);
    if (this.map === 'curv') out.push(`curvature ${v.toFixed(3)} per mm`);
    this.said.textContent = out.join(' · ');
  }
};
