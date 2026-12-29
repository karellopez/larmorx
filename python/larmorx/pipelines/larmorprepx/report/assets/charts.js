/* SPDX-License-Identifier: Apache-2.0
 * The report's other figures: how much of the signal the components hold, and how the signals go together. */
'use strict';
/* How much of the variance the first k components explain, one line a kind of voxels. */
LX.components = (run) => {
  const { el, svg } = LX, parts = Object.entries(run.components), order = ['fluid', 'white matter', 'fluid and white matter', 'most variance', 'rim'];
  parts.sort((a, b) => order.indexOf(a[0]) - order.indexOf(b[0]));
  const longest = Math.max(...parts.map(([, p]) => p.share.length)), count = (p, x) => { const i = p.share.findIndex((v) => v >= x); return i < 0 ? null : i + 1; };
  const plot = el('div', { class: 'plot' }), said = el('p', { class: 'said' }, 'Point at the figure for the shares at a number of components.');
  const table = el('table', { class: 'plain' }, el('thead', {}, el('tr', {}, el('th', {}, 'Voxels'), ...[50, 70, 90].map((x) => el('th', { class: 'n' }, `for ${x} %`)), el('th', { class: 'n' }, 'in the table'))),
    el('tbody', {}, parts.map(([name, p], k) => el('tr', {}, el('th', {}, el('i', { class: 'line', style: `--c:var(--s${k + 1})` }), ` ${name}`), ...[0.5, 0.7, 0.9].map((x) => el('td', { class: 'n' }, count(p, x) ?? 'more')), el('td', { class: 'n' }, p.kept)))));
  const paint = () => {
    const W = plot.clientWidth, H = 230, l = 40, b = 26, X = (k) => l + k / longest * (W - l - 10), Y = (v) => 8 + (1 - v) * (H - b - 8), g = svg('svg', { width: W, height: H, role: 'img', 'aria-label': 'Share of the variance explained by the first components' });
    for (const v of [0, 0.5, 0.7, 0.9, 1]) g.append(svg('line', { x1: l, x2: W - 10, y1: Y(v), y2: Y(v), class: v % 1 ? 'limit' : 'grid' }), svg('text', { x: l - 6, y: Y(v) + 4, class: 'tick-y' }, `${v * 100}`));
    const step = [10, 20, 50, 100, 200].find((s) => longest / s <= W / 60) || 500; for (let k = 0; k <= longest; k += step) g.append(svg('text', { x: X(k), y: H - 8, class: 'tick-x' }, `${k}`));
    parts.forEach(([, p], k) => g.append(svg('path', { d: `M${X(0)} ${Y(0)}${p.share.map((v, i) => `L${X(i + 1).toFixed(1)} ${Y(v).toFixed(1)}`).join('')}`, class: 'signal', style: `stroke:var(--s${k + 1})` })));
    const line = svg('line', { y1: 8, y2: H - b, class: 'hair', visibility: 'hidden' }); g.append(line); plot.replaceChildren(g);
    plot.onpointermove = (e) => { const x = e.clientX - plot.getBoundingClientRect().left, n = Math.max(1, Math.min(longest, Math.round((x - l) / (W - l - 10) * longest))); line.setAttribute('x1', X(n)); line.setAttribute('x2', X(n)); line.setAttribute('visibility', 'visible'); said.textContent = `The first ${n}: ${parts.map(([name, p]) => `${name} ${(100 * (p.share[n - 1] ?? 1)).toFixed(0)} %`).join(', ')}`; };
  };
  const box = el('div', { class: 'two' }, el('div', {}, el('p', { class: 'axis-name' }, 'Variance explained (%) by the first k components'), plot, said), el('div', { class: 'scroll' }, table)); LX.painter(box, paint); return box;
};

/* The correlations of the signals with each other, and with the brain's mean. */
LX.together = (run, signals) => {
  const { el, svg } = LX, T = run.volumes, skip = run.unsteady, names = run.correlated, n = names.length;
  const col = names.map((s) => { const k = run.signals.names.indexOf(s); return signals.subarray(k * T + skip, (k + 1) * T); });
  const r = (a, b) => { let c = 0, x = 0, y = 0, xx = 0, yy = 0, xy = 0; for (let i = 0; i < a.length; i++) { if (!Number.isFinite(a[i]) || !Number.isFinite(b[i])) continue; c++; x += a[i]; y += b[i]; } const mx = x / c, my = y / c; for (let i = 0; i < a.length; i++) { if (!Number.isFinite(a[i]) || !Number.isFinite(b[i])) continue; const u = a[i] - mx, v = b[i] - my; xx += u * u; yy += v * v; xy += u * v; } return xy / Math.sqrt(xx * yy); };
  const m = col.map((a) => col.map((b) => r(a, b))), g0 = names.indexOf('global_signal');
  const map = el('div', { class: 'plot' }), bars = el('div', { class: 'plot' }), said = el('p', { class: 'said' }, 'Point at a square for its two signals.');
  const dark = () => LX.css('color-scheme').includes('dark') || getComputedStyle(document.documentElement).colorScheme === 'dark', scale = () => dark() ? 'both' : 'paper', key = el('i', {});
  const colour = (v) => { const s = 3 * Math.round((v + 1) / 2 * 255), c = LX.scale[scale()]; return `rgb(${c[s]},${c[s + 1]},${c[s + 2]})`; };
  const paint = () => {
    const W = map.clientWidth, l = 146, size = Math.min((W - l - 4) / n, 24), g = svg('svg', { width: W, height: size * n + 4, role: 'img', 'aria-label': 'Correlations of the signals' }), ring = svg('rect', { class: 'ring', width: size, height: size, visibility: 'hidden' });
    names.forEach((a, i) => { g.append(svg('text', { x: l - 6, y: i * size + size / 2 + 4, class: 'tick-y' }, a)); names.forEach((b, j) => { if (i !== j) g.append(svg('rect', { x: l + j * size + 0.5, y: i * size + 0.5, width: size - 1, height: size - 1, fill: colour(m[i][j]) })); }); });
    g.append(ring); map.replaceChildren(g); key.style.background = LX.bar(scale());
    map.onpointermove = (e) => { const q = map.getBoundingClientRect(), j = Math.floor((e.clientX - q.left - l) / size), i = Math.floor((e.clientY - q.top) / size); if (i < 0 || j < 0 || i >= n || j >= n) return; ring.setAttribute('x', l + j * size); ring.setAttribute('y', i * size); ring.setAttribute('visibility', 'visible'); said.textContent = i === j ? names[i] : `${names[i]} and ${names[j]}: r = ${m[i][j].toFixed(2)}`; };
    if (g0 < 0) return;
    const rank = names.map((s, i) => [s, m[i][g0]]).filter(([s]) => s !== 'global_signal').sort((a, b) => Math.abs(b[1]) - Math.abs(a[1])), V = bars.clientWidth, h = 17, k = V - l - 44, s = svg('svg', { width: V, height: rank.length * h + 4, role: 'img', 'aria-label': 'Correlation with the brain\'s mean signal' });
    rank.forEach(([name, v], i) => { const w = Math.max(1, Math.abs(v) * k), y = i * h + 3; s.append(svg('text', { x: l - 6, y: y + 10, class: 'tick-y' }, name), svg('path', { d: `M${l} ${y}h${Math.max(0, w - 3)}q3 0 3 3v5q0 3 -3 3h${-Math.max(0, w - 3)}z`, class: 'bar-fill', fill: colour(v < 0 ? -0.72 : 0.72) }), svg('text', { x: l + w + 6, y: y + 10, class: 'tick-v' }, v.toFixed(2))); });
    bars.replaceChildren(s);
  };
  const box = el('div', { class: 'two' },
    el('div', {}, el('p', { class: 'axis-name' }, 'Every signal with every other'), map, said, el('div', { class: 'scale' }, el('span', {}, 'r = −1'), key, el('span', {}, '+1'))),
    g0 < 0 ? null : el('div', {}, el('p', { class: 'axis-name' }, 'With the mean signal of the brain: the length is the size of r'), bars));
  LX.painter(box, paint); return box;
};

/* How often each value is found. h: {counts, width, above}. */
LX.histogram = (h, unit) => {
  const { el, svg } = LX, n = h.counts.length, most = Math.max(...h.counts), all = h.counts.reduce((a, b) => a + b, 0) + h.above, plot = el('div', { class: 'plot' }), said = el('p', { class: 'said' }, h.above ? `${h.above.toLocaleString('en')} of ${all.toLocaleString('en')} voxels lie above ${n * h.width} ${unit}.` : `${all.toLocaleString('en')} voxels.`), first = said.textContent;
  const paint = () => {
    const W = Math.min(plot.clientWidth, 720), H = 170, b = 22, w = W / n, g = svg('svg', { width: W, height: H, role: 'img', 'aria-label': 'How many voxels have each value' });
    h.counts.forEach((c, i) => { const t = c / most * (H - b - 8); if (c) g.append(svg('rect', { x: i * w + 1, y: H - b - t, width: Math.max(1, w - 2), height: t, rx: Math.min(2, w / 3), fill: 'var(--s1)' })); });
    g.append(svg('line', { x1: 0, x2: W, y1: H - b, y2: H - b, class: 'grid' })); for (let i = 0; i <= n; i += 10) g.append(svg('text', { x: Math.min(W - 14, Math.max(4, i * w)), y: H - 6, class: i ? 'tick-x' : '' }, `${i * h.width}`));
    plot.replaceChildren(g);
    plot.onpointermove = (e) => { const i = Math.floor((e.clientX - plot.getBoundingClientRect().left) / w); said.textContent = i >= 0 && i < n ? `${i * h.width} to ${(i + 1) * h.width} ${unit}: ${h.counts[i].toLocaleString('en')} voxels` : first; }; plot.onpointerleave = () => { said.textContent = first; };
  };
  const box = el('div', {}, el('p', { class: 'axis-name' }, `Voxels by their value (${unit})`), plot, said); LX.painter(box, paint); return box;
};
