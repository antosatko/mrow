// Sliders, presets, camera input and the comparison with real cities.
(function () {
  'use strict';
  const C = window.City, $ = id => document.getElementById(id);

  // [key, label, min, max, step, hint]
  const GROUPS = [
    ['Site', [
      ['radius', 'City radius (m)', 350, 1500, 50, 'Distance from the centre to the last houses.'],
      ['river', 'River width (m)', 0, 140, 5, '0 removes the river.'],
      ['riverOffset', 'River distance', 0.05, 0.9, 0.01, 'How far from the old town the river runs.'],
      ['meander', 'River bends', 0, 1, 0.05, ''],
      ['bridgeCost', 'Bridge cost', 0, 1, 0.05, 'Higher means fewer bridges, with more roads sharing each.'],
      ['coast', 'Sea', 0, 1, 0.05, '0 is inland. Higher brings the shore closer to the centre.'],
      ['hills', 'Hills (m)', 0, 120, 5, 'Roads avoid steep ground and streets follow the slope.'],
      ['centreHill', 'Hill under old town (m)', 0, 70, 5, ''],
    ]],
    ['Main roads', [
      ['gates', 'Roads out of town', 2, 12, 1, ''],
      ['villages', 'Swallowed villages', 0, 14, 1, 'Old villages the city grew over. Each keeps its own small core.'],
      ['rings', 'Ring roads', 0, 3, 1, 'Often the line of a former city wall.'],
      ['ringRadius', 'Inner ring radius', 0.15, 0.8, 0.01, 'As a share of the city radius.'],
      ['ringComplete', 'Ring completeness', 0.2, 1, 0.05, ''],
      ['roadWander', 'Wander', 0, 1, 0.05, 'How much main roads stray from the direct line.'],
      ['roadSmooth', 'Smoothness', 2, 50, 1, 'Higher gives longer, faster bends.'],
      ['mainWidth', 'Main road width (m)', 9, 34, 1, ''],
    ]],
    ['Districts', [
      ['oldTown', 'Old town size', 0, 0.6, 0.01, ''],
      ['innerCity', 'Inner city size', 0, 0.8, 0.01, 'Dense blocks around the old town. Suburbs fill the rest.'],
      ['industry', 'Industry', 0, 0.7, 0.05, 'Share of outer districts with large sheds.'],
      ['raggedEdge', 'Ragged edge', 0, 1, 0.05, 'How uneven the outline of the city is.'],
      ['openEdge', 'Open edge', 0, 1, 0.05, 'Outer houses back onto fields instead of facing a street around the town.'],
      ['ribbon', 'Growth along roads', 0, 1, 0.05, 'Houses strung out along the main roads.'],
      ['parks', 'Parks', 0, 0.3, 0.01, ''],
    ]],
    ['Street pattern', [
      ['organicCore', 'Old town irregularity', 0, 1, 0.05, 'Bends and uneven spacing in the old town.'],
      ['organicOuter', 'Outer irregularity', 0, 1, 0.05, 'The same for later districts.'],
      ['followRoads', 'Follow main roads', 0, 1, 0.05, 'Streets run along and across the nearest main road or shore.'],
      ['planned', 'Planned districts', 0, 1, 0.05, 'Each district keeps its own street direction.'],
      ['districts', 'Number of districts', 1, 50, 1, '1 with high Planned gives a single grid.'],
      ['radial', 'Web around centre', 0, 1, 0.05, 'Streets point at or circle the centre.'],
      ['contours', 'Follow slopes', 0, 1, 0.05, ''],
      ['crossings', 'Crossroads', 0, 1, 0.05, 'Low gives T-junctions, high lets streets run straight on.'],
      ['deadEnds', 'Dead ends', 0, 1, 0.05, ''],
      ['quays', 'Streets along water', 0, 1, 1, ''],
    ]],
    ['Blocks and buildings', [
      ['blockCore', 'Old town block (m)', 28, 110, 1, ''],
      ['blockInner', 'Inner city block (m)', 45, 180, 1, ''],
      ['blockSuburb', 'Suburb block (m)', 50, 200, 1, ''],
      ['blockIndustry', 'Industry block (m)', 80, 300, 5, ''],
      ['blockVariety', 'Block size variety', 0, 1, 0.05, ''],
      ['longBlocks', 'Suburb block length', 1, 4, 0.1, 'Length of a block compared with its width.'],
      ['streetWidth', 'Street width (m)', 5, 16, 0.5, 'Collectors are wider, alleys narrower.'],
      ['density', 'House density', 0, 1, 0.05, ''],
      ['floors', 'Building height', 0.4, 2, 0.05, ''],
      ['towers', 'High-rise quarter', 0, 1, 0.05, ''],
      ['towerHeight', 'High-rise height (m)', 30, 200, 5, ''],
    ]],
  ];
  const PRESETS = {
    'Old river city': {},
    'Hill town': { radius: 500, river: 0, hills: 70, centreHill: 45, gates: 5, villages: 3, rings: 1, ringRadius: 0.45, oldTown: 0.45, innerCity: 0.1, organicCore: 0.8, organicOuter: 0.5, contours: 1, planned: 0.05, industry: 0, blockCore: 42, blockSuburb: 75, roadWander: 0.8, crossings: 0.2, streetWidth: 7, mainWidth: 12 },
    'Boulevards': { radius: 1100, river: 80, gates: 10, villages: 8, rings: 2, ringRadius: 0.3, ringComplete: 1, roadWander: 0.1, roadSmooth: 35, oldTown: 0.12, innerCity: 0.65, organicCore: 0.4, organicOuter: 0.08, followRoads: 0.9, planned: 0.1, radial: 0.4, mainWidth: 26, crossings: 0.65, deadEnds: 0.05, floors: 1.2, hills: 15 },
    'Harbour city': { radius: 1000, river: 40, riverOffset: 0.35, coast: 0.75, hills: 60, gates: 6, villages: 6, oldTown: 0.25, industry: 0.35, towers: 0.35, towerHeight: 90, planned: 0.4, organicOuter: 0.25 },
    'Planned grid': { radius: 1200, river: 90, riverOffset: 0.4, gates: 6, villages: 2, rings: 0, roadWander: 0.1, oldTown: 0, innerCity: 0.5, organicOuter: 0.03, followRoads: 0.02, planned: 1, districts: 2, radial: 0, contours: 0.1, crossings: 1, deadEnds: 0.05, blockInner: 95, blockSuburb: 100, blockVariety: 0.1, streetWidth: 12, mainWidth: 24, towers: 0.7, towerHeight: 130, hills: 10 },
    'Leafy sprawl': { radius: 1300, river: 25, riverOffset: 0.5, gates: 5, villages: 10, oldTown: 0.06, innerCity: 0.1, organicOuter: 0.85, followRoads: 0.5, planned: 0.1, deadEnds: 0.8, crossings: 0.1, blockSuburb: 105, longBlocks: 2.6, density: 0.4, ribbon: 0.9, raggedEdge: 0.9, parks: 0.14, hills: 45 },
    'Market town': { radius: 400, river: 22, riverOffset: 0.3, gates: 5, villages: 2, rings: 0, oldTown: 0.4, innerCity: 0.05, industry: 0.15, ribbon: 1, raggedEdge: 0.8, blockSuburb: 90, mainWidth: 11, streetWidth: 7, hills: 30 },
  };

  let P = { ...C.DEFAULTS }, city = null, mode = 'map', timer = 0, relief = null, stale3d = true;
  const layers = { buildings: true, trees: true, districts: false, field: false, sites: false };
  const map = $('map'), gl = $('gl'), cam = { x: 0, y: 0, k: 0, fit: true }, view = new C.View3D(gl), keys = new Set(), inputs = {};

  // The address bar keeps every value that differs from the defaults.
  const diff = () => Object.fromEntries(Object.entries(P).filter(([k, v]) => v !== C.DEFAULTS[k]));
  function readHash() {
    try {
      const o = JSON.parse(decodeURIComponent(location.hash.slice(1)) || '{}');
      for (const k in o) if (k in C.DEFAULTS && Number.isFinite(o[k])) P[k] = o[k];
    } catch { /* an unreadable link just opens the defaults */ }
  }

  function build() {
    for (const [title, rows] of GROUPS) {
      const d = document.createElement('details'); d.open = title === 'Main roads' || title === 'Street pattern' || title === 'Site';
      const s = document.createElement('summary'); s.textContent = title; d.append(s);
      for (const [key, label, min, max, step, hint] of rows) {
        const row = document.createElement('label'); row.className = 'row'; row.title = hint;
        const name = document.createElement('span'), out = document.createElement('output'), i = document.createElement('input');
        name.textContent = label; Object.assign(i, { type: 'range', min, max, step });
        i.addEventListener('input', () => { P[key] = +i.value; out.textContent = i.value; queue(); });
        row.addEventListener('dblclick', () => { P[key] = C.DEFAULTS[key]; sync(); queue(); });
        row.append(name, out, i); d.append(row); inputs[key] = { i, out };
      }
      $('sliders').append(d);
    }
    for (const name in PRESETS) { const o = document.createElement('option'); o.textContent = name; $('preset').append(o); }
    $('preset').addEventListener('change', e => { P = { ...C.DEFAULTS, ...PRESETS[e.target.value], seed: P.seed }; sync(); cam.fit = true; run(); });
    $('seed').addEventListener('change', e => { P.seed = +e.target.value | 0; run(); });
    $('next').addEventListener('click', () => { P.seed++; sync(); run(); });
    $('prev').addEventListener('click', () => { P.seed--; sync(); run(); });
    $('copy').addEventListener('click', async () => {
      const t = JSON.stringify({ seed: P.seed, ...diff() }, null, 1);
      try { await navigator.clipboard.writeText(t); $('copy').textContent = 'Copied'; } catch { window.prompt('Copy these settings', t); }
      setTimeout(() => { $('copy').textContent = 'Copy settings'; }, 1500);
    });
    for (const b of document.querySelectorAll('[data-mode]')) b.addEventListener('click', () => setMode(b.dataset.mode));
    for (const b of document.querySelectorAll('[data-layer]')) { b.checked = layers[b.dataset.layer]; b.addEventListener('change', () => { layers[b.dataset.layer] = b.checked; drawMap(); }); }
  }
  function sync() { for (const k in inputs) { inputs[k].i.value = P[k]; inputs[k].out.textContent = P[k]; } $('seed').value = P.seed; }
  function queue() { clearTimeout(timer); timer = setTimeout(run, 120); }

  function run() {
    clearTimeout(timer); $('status').textContent = 'Generating…';
    setTimeout(() => {
      const t = performance.now();
      try { city = C.generate(P); } catch (e) { console.error(e); $('status').textContent = 'Generation failed for these values: ' + e.message; return; }
      relief = C.relief(city); stale3d = true;
      history.replaceState(null, '', '#' + encodeURIComponent(JSON.stringify(diff())));
      refresh(); stats();
      const m = city.metrics;
      $('status').textContent = `${m.buildings} buildings, ${m.blocks} blocks, ${m.km.toFixed(0)} km of streets, ${((performance.now() - t) / 1000).toFixed(1)} s`;
    }, 10);
  }
  function refresh() {
    if (mode === 'map') return drawMap();
    if (stale3d) { view.setCity(city); stale3d = false; if (mode === 'drive') view.startDrive(); }
    view.draw();
  }
  function setMode(m) {
    mode = m; $('scale').hidden = m !== 'map'; map.hidden = m !== 'map'; gl.hidden = m === 'map'; $('layers').hidden = m !== 'map';
    if (m !== 'map' && !view.gl) { $('status').textContent = 'This browser has no WebGL 2, so only the map works.'; return setMode('map'); }
    for (const b of document.querySelectorAll('[data-mode]')) b.setAttribute('aria-pressed', b.dataset.mode === m);
    $('help').textContent = { map: 'Drag to move, scroll to zoom', orbit: 'Drag to turn, right-drag to move, scroll to zoom', drive: 'W A S D or arrow keys to drive' }[m];
    view.drive = null; if (!city) return;
    refresh(); if (m === 'drive') { view.startDrive(); last = 0; requestAnimationFrame(tick); }
  }

  function drawMap() {
    if (!city || mode !== 'map') return;
    const k = devicePixelRatio || 1, w = map.clientWidth, h = map.clientHeight; map.width = w * k; map.height = h * k;
    if (cam.fit) { cam.k = Math.min(w, h) / (2.35 * city.S.R); cam.x = cam.y = 0; }
    const g = map.getContext('2d'), z = cam.k * k; g.setTransform(z, 0, 0, z, w * k / 2 - cam.x * z, h * k / 2 - cam.y * z);
    C.drawMap(g, city, { ...layers, relief });
    const m = [1000, 500, 200, 100, 50, 20].find(d => d * cam.k < 160) || 20; $('scale').style.width = m * cam.k + 'px'; $('scale').textContent = m + ' m';
  }

  function stats() {
    const m = city.metrics, f = (v, i) => i === 1 ? v.toFixed(0) + ' m' : i === 2 ? v.toFixed(2) : (v * 100).toFixed(0) + '%', rows = ['Grid order', 'Street length', 'Streets per junction', 'Dead ends', 'Crossroads'];
    const mine = [m.order, m.length, m.degree, m.dead, m.four], real = C.REAL[m.like], cmp = $('compare').value && C.REAL[$('compare').value] ? $('compare').value : m.like;
    $('like').textContent = m.like; const r = C.REAL[cmp] || real;
    $('stats').innerHTML = `<tr><th></th><th>This city</th><th>${cmp}</th></tr>` + rows.map((n, i) => `<tr><td>${n}</td><td>${f(mine[i], i)}</td><td>${f(r[i], i)}</td></tr>`).join('');
    const c = $('rose'), g = c.getContext('2d'), s = c.width / 2, top = Math.max(...m.bins); g.clearRect(0, 0, 2 * s, 2 * s); g.fillStyle = getComputedStyle(document.body).getPropertyValue('--accent');
    m.bins.forEach((b, i) => { const a = i * Math.PI / 18; g.beginPath(); g.moveTo(s, s); g.arc(s, s, (s - 2) * Math.sqrt(b / top), a - 0.08, a + 0.08); g.fill(); });
  }

  let drag = null, last = 0;
  for (const el of [map, gl]) {
    el.addEventListener('pointerdown', e => { drag = { x: e.clientX, y: e.clientY, pan: e.button === 2 || e.shiftKey }; el.setPointerCapture(e.pointerId); });
    el.addEventListener('pointerup', () => { drag = null; });
    el.addEventListener('contextmenu', e => e.preventDefault());
    el.addEventListener('pointermove', e => {
      if (!drag) return; const dx = e.clientX - drag.x, dy = e.clientY - drag.y; drag.x = e.clientX; drag.y = e.clientY;
      if (mode === 'map') { cam.fit = false; cam.x -= dx / cam.k; cam.y -= dy / cam.k; return requestAnimationFrame(drawMap); }
      if (mode !== 'orbit') return;
      if (drag.pan) { const s = view.zoom / gl.clientHeight, c = Math.cos(view.yaw), n = Math.sin(view.yaw); view.at[0] -= (dx * c + dy * n) * s; view.at[1] -= (-dx * n + dy * c) * s; }
      else { view.yaw -= dx * 0.005; view.pitch = C.clamp(view.pitch + dy * 0.005, 0.03, 1.55); }
      requestAnimationFrame(() => view.draw());
    });
    el.addEventListener('wheel', e => {
      e.preventDefault(); const f = Math.exp(-e.deltaY * 0.0012);
      if (mode === 'map') { const b = map.getBoundingClientRect(), x = e.clientX - b.left - b.width / 2, y = e.clientY - b.top - b.height / 2, k = C.clamp(cam.k * f, 0.1, 12); cam.x += x / cam.k - x / k; cam.y += y / cam.k - y / k; cam.k = k; cam.fit = false; requestAnimationFrame(drawMap); }
      else if (mode === 'orbit') { view.zoom = C.clamp(view.zoom / f, 40, 6000); requestAnimationFrame(() => view.draw()); }
    }, { passive: false });
  }
  function tick(t) { if (mode !== 'drive') return; view.step(last ? Math.min(0.05, (t - last) / 1000) : 0, keys); last = t; view.draw(); requestAnimationFrame(tick); }
  const typing = e => e.target.matches('input:not([type=range]):not([type=checkbox]), select');
  addEventListener('keydown', e => { if (typing(e)) return; const k = e.key.toLowerCase(); keys.add(k); if (mode === 'drive' && k.startsWith('arrow')) e.preventDefault(); });
  addEventListener('keyup', e => keys.delete(e.key.toLowerCase()));
  addEventListener('blur', () => keys.clear());
  addEventListener('resize', () => city && refresh());

  for (const n of Object.keys(C.REAL)) { const o = document.createElement('option'); o.textContent = o.value = n; $('compare').append(o); }
  $('compare').addEventListener('change', () => city && stats());
  window.demo = { view, PRESETS, get city() { return city; } }; // for the console
  readHash(); build(); sync(); setMode('map'); run();
})();
