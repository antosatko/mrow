// Draws a city as a map. The 3D view drapes the same picture over the ground.
(function (root) {
  'use strict';
  const C = root.City;
  const COL = {
    land: '#c9cfa6', water: '#8fb8cc', shore: '#b9c596', walk: '#d8d3c8', asphalt: '#6d6f74', main: '#5b5d63', line: '#e8dfc2',
    core: '#d9c7ae', inner: '#d6cdbd', suburb: '#bccb98', industry: '#c5c2bd', tower: '#cfd0d2', park: '#9fbf7f', green: '#a9c487', square: '#e3d8c3', church: '#cfd3ad',
  };
  C.ROOF = { core: ['#b4614a', '#a8573f', '#c07555', '#9c5a48'], inner: ['#9b6a58', '#8b8a8c', '#a77a63', '#7f7a7a'], suburb: ['#b0705a', '#8f6a5e', '#7d7f86', '#a5806a'], industry: ['#a9adb0', '#979ca1', '#b5b3ad'], tower: ['#8d99a6', '#a3adb7', '#7c8894'], church: ['#5f8a80'] };
  C.pick = (list, b) => list[C.hash(Math.round(b[0].x * 10), Math.round(b[0].y * 10)) % list.length];
  const FLAT = { core: '#c4573a', inner: '#d99243', suburb: '#7fa35a', industry: '#8a7fb0', tower: '#4c8fb5', church: '#333333' };

  const trace = (g, p) => { g.moveTo(p[0].x, p[0].y); for (let i = 1; i < p.length; i++) g.lineTo(p[i].x, p[i].y); };
  const poly = (g, p) => { trace(g, p); g.closePath(); };

  // `o`: buildings, trees, districts, field, sites, ground (3D texture).
  C.drawMap = function (g, city, o) {
    const { S, G, P, blocks } = city;
    g.lineJoin = g.lineCap = 'round';
    g.save();
    if (!o.ground) { g.beginPath(); g.arc(0, 0, S.D, 0, 7); g.clip(); }
    g.fillStyle = COL.land; g.fillRect(-S.D * 1.5, -S.D * 1.5, 3 * S.D, 3 * S.D);
    if (o.relief) g.drawImage(o.relief, -S.D, -S.D, 2 * S.D, 2 * S.D);
    for (const [grow, col] of [[16, COL.shore], [0, COL.water]]) {
      if (S.river) { g.beginPath(); trace(g, S.river.mid); g.strokeStyle = col; g.lineWidth = 2 * S.river.w + grow; g.stroke(); }
      if (S.coast) { g.beginPath(); poly(g, S.coast.poly); g.fillStyle = g.strokeStyle = col; g.lineWidth = Math.max(grow, 0.1); g.fill(); g.stroke(); }
    }

    const roads = [...G.edges.values()].filter(C.isRoad);
    const stroke = (list, col, extra) => {
      const by = new Map();
      for (const e of list) { if (!by.has(e.width)) by.set(e.width, []); by.get(e.width).push(e); }
      g.strokeStyle = col;
      for (const [w, es] of by) {
        g.lineWidth = Math.max(0.1, w + extra); g.beginPath();
        for (const e of es) { const a = G.nodes[e.a], b = G.nodes[e.b]; g.moveTo(a.x, a.y); g.lineTo(b.x, b.y); }
        g.stroke();
      }
    };
    const dry = o.ground ? roads.filter(e => !e.bridge) : roads;
    for (const b of blocks) {
      g.beginPath(); poly(g, b.poly);
      g.fillStyle = o.districts ? FLAT[b.style] : COL[b.use === 'built' ? b.style : b.use] || COL.green; g.fill();
    }
    stroke(dry, COL.walk, 5);
    for (const b of blocks) if (b.lot && b.use !== 'green') {
      g.beginPath(); poly(g, b.lot);
      g.fillStyle = o.districts ? FLAT[b.style] : COL[b.use === 'built' ? b.style : b.use]; g.fill();
    }
    stroke(dry.filter(e => e.type !== 'main'), COL.asphalt, 0);
    stroke(dry.filter(e => e.type === 'main'), COL.main, 0);
    if (P.mainWidth > 11) {
      g.setLineDash([6, 8]); g.strokeStyle = COL.line; g.lineWidth = 0.4; g.beginPath();
      for (const e of dry) if (e.type === 'main') { const a = G.nodes[e.a], b = G.nodes[e.b]; g.moveTo(a.x, a.y); g.lineTo(b.x, b.y); }
      g.stroke(); g.setLineDash([]);
    }

    if (o.buildings) {
      const k = 0.55; // shadow length per metre of height
      g.beginPath();
      for (const b of blocks) for (const q of b.buildings) {
        const h = Math.min(q.h, 60) * k;
        poly(g, hull([...q, ...q.map(p => ({ x: p.x + h * 0.75, y: p.y + h * 0.66 }))]));
      }
      g.fillStyle = 'rgba(40,42,60,0.28)'; g.fill();
    }
    if (o.trees && !o.ground) {
      g.fillStyle = '#6f9a58'; g.beginPath();
      for (const b of blocks) for (const t of b.trees) { g.moveTo(t.x + t.r, t.y); g.arc(t.x, t.y, t.r, 0, 7); }
      g.fill();
    }
    if (o.buildings && !o.ground) for (const b of blocks) for (const q of b.buildings) {
      g.beginPath(); poly(g, q); g.fillStyle = o.districts ? '#00000055' : C.pick(C.ROOF[q.style], q); g.fill();
      if (q.roof) { // shade one slope of the pitched roof
        const m = (a, c) => ({ x: (a.x + c.x) / 2, y: (a.y + c.y) / 2 });
        g.beginPath(); poly(g, [m(q[1], q[2]), q[2], q[3], m(q[3], q[0])]); g.fillStyle = 'rgba(0,0,0,0.16)'; g.fill();
      }
    }
    if (o.field) {
      g.strokeStyle = '#1b3fae'; g.lineWidth = 1.2; g.beginPath();
      for (let x = -S.D; x < S.D; x += 38) for (let y = -S.D; y < S.D; y += 38) {
        const p = { x, y }, st = city.D.style(p); if (st === 'rural') continue;
        const a = city.D.angle(p, city.D.loose(st));
        for (const t of [a, a + Math.PI / 2]) { const u = Math.cos(t) * 13, v = Math.sin(t) * 13; g.moveTo(x - u, y - v); g.lineTo(x + u, y + v); }
      }
      g.stroke();
    }
    if (o.sites) for (const s of city.main.sites) {
      g.beginPath(); g.arc(s.x, s.y, s.main ? 16 : 11, 0, 7); g.fillStyle = s.main ? '#c22' : '#e0902a'; g.fill(); g.strokeStyle = '#fff'; g.lineWidth = 4; g.stroke();
    }
    g.restore();
  };

  function hull(p) {
    p.sort((a, b) => a.x - b.x || a.y - b.y);
    const half = q => { const o = []; for (const c of q) { while (o.length > 1 && (o[o.length - 1].x - o[o.length - 2].x) * (c.y - o[o.length - 2].y) - (o[o.length - 1].y - o[o.length - 2].y) * (c.x - o[o.length - 2].x) <= 0) o.pop(); o.push(c); } o.pop(); return o; };
    return half(p).concat(half(p.slice().reverse()));
  }

  // Hill shading, one pixel per ground sample.
  C.relief = function ({ S }) {
    const c = document.createElement('canvas'); c.width = c.height = S.N;
    const g = c.getContext('2d'), d = g.createImageData(S.N, S.N);
    for (let k = 0; k < S.N * S.N; k++) {
      const s = S.water[k] < S.cell ? 0 : C.clamp((S.gx[k] + S.gy[k]) * -2.2, -0.35, 0.35), h = C.clamp(S.height[k] / 160, 0, 0.35);
      d.data.set([s > 0 ? 255 : 30, s > 0 ? 250 : 50, s > 0 ? 220 : 40, 255 * (Math.abs(s) + h * 0.2)], k * 4);
    }
    g.putImageData(d, 0, 0); return c;
  };
})(typeof window !== 'undefined' ? window : globalThis);
