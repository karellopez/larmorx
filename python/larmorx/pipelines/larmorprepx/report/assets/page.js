/* SPDX-License-Identifier: Apache-2.0
 * The report put together: which images each viewer shows, and the choice of the run. The words of the page are in its HTML already. */
'use strict';
{
  const { doc, el } = LX, at = (id) => document.getElementById(id), a = doc.anatomy;
  const head = { frame: a.frame, centre: a.centre, reach: a.reach, at: a.at };
  LX.state.place = a.at;
  /* The lines of the anatomy, in a viewer of the T1w's space: the surfaces when there are some, else the borders of the tissues. */
  const lines = (on) => [
    { id: 'mask', words: 'Brain mask', key: 'mask', image: 'mask', on: on.includes('mask') },
    ...(doc.surfaces ? [{ id: 'white', words: 'White surface', key: 'white', surface: 'white', on: on.includes('white') }, { id: 'outer', words: 'Outer surface', key: 'outer', surface: 'pial', on: on.includes('outer') }] : []),
    ...(doc.images.tissues ? [{ id: 'wm', words: 'White matter', key: 'white', image: 'tissues', codes: [2], on: on.includes('wm') }, { id: 'csf', words: 'Fluid', key: 'outer', image: 'tissues', codes: [3], on: on.includes('csf') }] : []),
  ];
  const shown = doc.surfaces ? ['mask', 'white', 'outer'] : ['mask', 'wm', 'csf'];
  const fail = (box, e) => { box.append(el('p', { class: 'nothing' }, `This part cannot be shown: ${e.message}`)); console.error(e); };
  const part = (id, make) => { const box = at(id); if (!box) return; try { const made = make(box); if (made) box.append(...[made].flat().filter(Boolean)); } catch (e) { fail(box, e); } };

  /* ------------------------------------------------ anatomy, template, cortex, field maps */
  part('v-anatomy', () => new LX.Slices({ ...head, pictures: [{ id: 't1w', words: 'T1w', image: 't1w' }], a: 't1w', lines: lines(shown),
    layers: ['tissues', 'aseg', 'aparcaseg'].filter((n) => doc.images[n] && doc.images[n].table).map((n) => ({ id: n, words: { aseg: 'Structures', aparcaseg: 'Structures and parcels' }[n], image: n })) }).box);
  const several = (box, items, make) => {   // one of several, chosen by its name
    const place = el('div', {}), made = new Map(), pick = (i) => { if (!made.has(i)) made.set(i, make(items[i])); place.replaceChildren(made.get(i)); };
    if (items.length > 1) box.append(LX.choice('Which', items.map((x, i) => [i, x.words]), 0, (i) => pick(+i)));
    box.append(place); pick(0);
  };
  part('v-template', (box) => several(box, doc.template.map((t) => ({ ...t, words: t.name })), (t) => new LX.Slices({
    frame: t.frame, centre: t.centre, reach: t.reach, world: t, at: t.worst || t.centre,
    pictures: [{ id: 'own', words: 'T1w', image: t.own }, ...(t.head ? [{ id: 'head', words: 'Template', image: t.head }] : [])], a: 'own', b: t.head ? 'head' : null, view: t.head ? 'slide' : 'one',
    layers: t.shift ? [{ id: 'shift', words: 'Misfit', image: t.shift, scale: 'amount', note: 'How far each part would have to move to fit the template best' }] : [],
    lines: [{ id: 'mask', words: 'Brain mask', key: 'mask', image: t.outline, on: true }, ...(t.tissues ? [{ id: 'wm', words: 'White matter of the participant', key: 'white', image: t.tissues, codes: [2], on: true }, { id: 'csf', words: 'Fluid of the participant', key: 'outer', image: t.tissues, codes: [3], on: false }] : [])],
  }).box));
  part('v-cortex', () => new LX.Cortex(doc.runs).box);
  const user = (f) => doc.runs.find((r) => r.fieldmap && r.fieldmap.id === f.id);
  part('v-fieldmaps', (box) => several(box, doc.fieldmaps.map((f) => ({ ...f, words: f.id })), (f) => {
    const r = user(f), place = r ? r.fieldmap.place : null, turn = (v) => place ? [0, 1, 2].map((i) => [0, 1, 2].map((k) => place[i][0] * v[0][k] + place[i][1] * v[1][k] + place[i][2] * v[2][k])) : v;
    return new LX.Slices({ frame: turn(f.frame), centre: place ? LX.apply(place, f.centre) : f.centre, reach: a.reach.map((x) => x + 6), world: place ? null : {}, at: place ? null : f.centre,
      pictures: [{ id: 'ref', words: 'Reference image', image: f.reference || f.field, place }], a: 'ref', layer: 'field',
      layers: [{ id: 'field', words: 'Field', image: f.field, place, scale: 'both' }], lines: [{ id: 'mask', words: 'Brain mask of the field map', key: 'mask', image: f.mask, place, on: true }] }).box;
  }));

  /* ------------------------------------------------ the functional runs */
  const runs = [], names = at('run-names');
  const make = (i) => {
    const r = doc.runs[i], place = r.place, box = el('div', {});
    const sub = (title, id, ...kids) => { const t = at(`t-${id}`); const s = el('section', { class: 'part' }, el('h3', {}, title), t ? t.content.cloneNode(true) : null, ...kids); box.append(s); return s; };
    box.append(at(`run-facts-${i}`).content.cloneNode(true));
    /* on the T1w */
    const f = r.fieldmap && doc.fieldmaps.find((x) => x.id === r.fieldmap.id), P = [{ id: 'run', words: 'Run', image: r.reference, place }, { id: 't1w', words: 'T1w', image: 't1w' }];
    if (r.before) P.push({ id: 'before', words: r.fieldmap ? 'Before the correction' : 'Before the preparation', short: 'Before', image: r.before, place });
    if (f && f.reference) P.push({ id: 'fmap', words: 'Field map\'s reference', short: 'Field map', image: f.reference, place: r.fieldmap.place });
    const L = [...lines([]), { id: 'run', words: 'Brain mask of the run', key: 'run', image: r.mask, place }], border = doc.surfaces ? ['white'] : ['wm'];
    if (r.regions) for (const [id, words, key, bit] of [['fluid', 'Components: fluid', 'outer', 1], ['wmc', 'Components: white matter', 'white', 2], ['most', 'Components: most variance', 'mask', 4], ['rim', 'Components: rim', 'run', 8]]) L.push({ id, words, key, image: r.regions, place, bit });
    const usual = doc.surfaces ? ['white', 'outer', 'mask', 'run'] : ['wm', 'csf', 'mask', 'run'], presets = [{ id: 'place', words: 'Run and T1w', a: 'run', b: 't1w', lines: border, offer: usual }];
    if (r.before && r.fieldmap) presets.push({ id: 'sdc', words: 'Before and after the correction', a: 'before', b: 'run', lines: border, offer: usual });
    if (f && f.reference) presets.push({ id: 'fmap', words: 'Field map and run', a: 'fmap', b: 'run', lines: ['run'], offer: usual });
    if (r.regions) presets.push({ id: 'regions', words: 'Where the components come from', a: 'run', lines: ['fluid', 'wmc', 'most', 'rim'], offer: ['fluid', 'wmc', 'most', 'rim', 'run'] });
    const layers = r.steady ? [{ id: 'steady', words: 'Steadiness', image: r.steady, place, scale: 'cool', note: 'The signal over its noise in time (tSNR)' }] : [];
    if (r.decay) layers.push({ id: 'decay', words: 'T2*', image: r.decay, place, scale: 'cool', note: 'How fast the signal decays, from the echoes (ms)' });
    if (f) layers.push({ id: 'field', words: 'Field', image: f.field, place: r.fieldmap.place, scale: 'both' });
    const turns = [{ id: 't1w', words: 'the T1w', frame: a.frame }, { id: 'run', words: 'the run\'s slices', frame: r.frame }];
    const v = new LX.Slices({ ...head, pictures: P, a: 'run', b: 't1w', lines: L, layers, presets, turns }); v.preset('place');
    sub('On the T1w', 'place', v.box);
    if (r.decays) sub('T2* of the grey matter', 'decay', LX.histogram(r.decays, 'ms'));
    /* over time */
    if (r.signals || r.film) {
      const s = sub('Over time', 'time'), grid = el('div', { class: r.film ? 'beside' : '' }), wait = el('p', { class: 'nothing' }, 'Reading the run …'); s.append(grid); grid.append(wait);
      (r.signals ? LX.data(r.signals) : Promise.resolve(null)).then((signals) => {
        const film = r.film ? new LX.Film(r) : null; wait.remove();
        if (film) {
          const cut = new LX.Slices({ ...head, frame: r.frame, stacked: true, a: 'whole', layer: 'change', pictures: [{ id: 'whole', words: 'Volume', film, place }], layers: [{ id: 'change', words: 'Change from the mean', film, place, scale: 'both' }],
            lines: [{ id: 'run', words: 'Brain mask of the run', key: 'run', image: r.mask, place, on: true }], turns: turns.slice().reverse() });
          LX.on('volume', () => cut.ask()); const j = r.film.joined; grid.append(j.every((n) => n === 1) ? cut.box : el('div', {}, cut.box, el('p', { class: 'nothing' }, `Each square is the mean of ${j.join(' x ')} voxels: with every voxel of its ${r.film.volumes} volumes this run would make the file too large.`)));
        }
        grid.append(new LX.Time(r, signals, film).box);
        if (r.components && Object.keys(r.components).length) sub('Components of the noise', 'components', LX.components(r));
        if (r.correlated && r.correlated.length > 1) sub('How the signals go together', 'together', LX.together(r, signals));
      }).catch((e) => fail(grid, e));
    }
    return box;
  };
  if (doc.runs.length) {
    const place = at('v-runs'), pick = (i) => { if (!runs[i]) runs[i] = make(i); place.replaceChildren(runs[i]); for (const x of document.querySelectorAll('[data-run]')) x.toggleAttribute('data-now', +x.dataset.run === i); LX.state.volume = Math.min(LX.state.volume, (doc.runs[i].volumes || 1) - 1); LX.set('run', i); LX.tell('volume', LX.state.volume); };
    const row = LX.choice('Functional run', doc.runs.map((r, i) => [i, r.name.replaceAll('_', ' ')]), 0, (i) => pick(+i)); names.append(row);
    LX.pickRun = (i) => { row.mark(i); pick(i); };
    if (doc.runs.length === 1) names.hidden = true;
    pick(0);
  }

  /* ------------------------------------------------ the page itself */
  document.addEventListener('click', (e) => {   // a step of the overview leads to its part, at its run and place
    const b = e.target.closest('[data-go]'); if (!b) return;
    const g = JSON.parse(b.dataset.go); if (g.run !== undefined) LX.pickRun(g.run); if (g.place) LX.set('place', g.place); if (g.volume !== undefined) LX.set('volume', g.volume);
  });
  const themes = ['auto', 'light', 'dark'], root = document.documentElement, words = { auto: 'Colours: as the computer', light: 'Colours: light', dark: 'Colours: dark' }, button = at('theme');
  let theme = 'auto'; const put = () => { if (theme === 'auto') root.removeAttribute('data-theme'); else root.setAttribute('data-theme', theme); button.textContent = words[theme]; LX.tell('theme'); };
  button.addEventListener('click', () => { theme = themes[(themes.indexOf(theme) + 1) % 3]; put(); }); matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => LX.tell('theme')); button.hidden = false; put();
  root.classList.add('ready');
}
