// Stage 6: blocks and buildings. Each block's edge is walked and lined with
// buildings whose depth, gaps and height follow the district.
(function (root) {
  'use strict';
  const C = root.City;
  // Widths, depths and heights in metres; `roof` is the chance of a pitched roof.
  const STYLE = {
    core: { w: [7, 13], d: [9, 13], gap: 0, set: 0, h: [7, 13], roof: 1 },
    inner: { w: [14, 26], d: [12, 15], gap: 0, set: 0.5, h: [14, 22], roof: 0.4 },
    suburb: { w: [9, 14], d: [8, 11], gap: 7, set: 5, h: [4, 7], roof: 1 },
    industry: { w: [28, 60], d: [22, 45], gap: 12, set: 6, h: [7, 12], roof: 0 },
    tower: { w: [26, 38], d: [24, 32], gap: 12, set: 3, h: [30, 60], roof: 0 },
  };
  C.roadWidth = (P, e) => ({ main: P.mainWidth, collector: P.streetWidth * 1.45, quay: P.streetWidth * 1.1, local: P.streetWidth, alley: P.streetWidth * 0.65 })[e.type] || 0;
  C.isRoad = e => e.type !== 'bound' && e.type !== 'bank' && e.type !== 'hedge';

  C.makeBlocks = function (S, P, G, D, main) {
    const blocks = [], a = C.rng(C.hash(P.seed, 51)).range(0, 6.2832), off = S.R * (P.oldTown + 0.1);
    const cbd = { x: Math.cos(a) * off, y: Math.sin(a) * off };
    G.faces.forEach((cyc, f) => {
      if (!cyc) return;
      const poly = G.poly(f), c = C.centroid(poly), area = C.area(poly), box = C.obb(poly);
      if (!box || area > 150000) return;
      const edges = cyc.map((n, i) => G.edge(n, cyc[(i + 1) % cyc.length]));
      if (!edges.some(C.isRoad)) return;
      let wet = 0, rural = 0, tot = 0;
      const count = {};
      for (let j = 0; j < 5; j++) for (let i = 0; i < 5; i++) {
        const p = box.at((i + 0.5) / 5, (j + 0.5) / 5);
        if (!C.inside(poly, p.x, p.y)) continue;
        const s = D.style(p); tot++;
        if (S.sample(S.water, p) < S.bankGap * 0.6) wet++; else if (s === 'rural') rural++; else count[s] = (count[s] || 0) + 1;
      }
      if (wet > tot / 2 || rural > tot / 2) return;
      const style = Object.keys(count).sort((x, y) => count[y] - count[x])[0] || D.style(c);
      if (style === 'rural') return;
      const r = C.rng(C.hash(P.seed, 52, Math.round(c.x), Math.round(c.y)));
      const lot = C.inset(poly, edges.map(e => C.isRoad(e) ? C.roadWidth(P, e) / 2 + (e.type === 'alley' ? 1 : 2.5) : 1), edges.map(C.isRoad));
      const b = { f, c, style, area, poly, lot, buildings: [], trees: [], use: 'built' };
      if (style === 'inner' && P.towers > 0 && C.dist(c, cbd) < S.R * (0.1 + 0.18 * P.towers) && r() < 0.8) b.style = 'tower';
      const steep = Math.hypot(S.sample(S.gx, c), S.sample(S.gy, c)) > 0.3;
      if (!lot || C.area(lot) < 110) b.use = 'green'; // traffic islands at forks
      else if (steep || (style !== 'core' && area > 2500 && r() < P.parks)) b.use = 'park';
      blocks.push(b);
    });
    // The market square and village greens: the fitting block nearest each centre.
    for (const s of main.sites) {
      const [lo, hi] = s.main ? [900, 9000] : [500, 6000];
      const near = blocks.filter(b => b.use === 'built' && C.area(b.lot) > lo && C.area(b.lot) < hi).sort((x, y) => C.dist(x.c, s) - C.dist(y.c, s));
      if (!near[0] || C.dist(near[0].c, s) > s.r * 0.3) continue;
      near[0].use = s.main ? 'square' : 'park';
      const ch = near.slice(1, 9).find(x => C.dist(x.c, s) < s.r * 0.4 && C.area(x.lot) > 800);
      if (ch) church(ch, s.main);
    }
    for (const b of blocks) {
      const r = C.rng(C.hash(P.seed, 53, Math.round(b.c.x), Math.round(b.c.y)));
      if (b.use === 'built') fill(b, STYLE[b.style], r, P, C.clamp(1 - Math.hypot(b.c.x, b.c.y) / S.R, 0, 1));
      plant(b, r);
    }
    return { blocks, cbd };
  };

  function plant(b, r) {
    const per = { park: 130, green: 60 }[b.use] || (b.use === 'built' && { suburb: 420, inner: 600 }[b.style]);
    const ground = b.lot || b.poly, box = C.obb(ground);
    if (!per || !box) return;
    const taken = b.buildings.map(q => grow(q, 2));
    for (let i = 0, n = Math.min(400, C.area(ground) / per); i < n; i++) {
      const p = box.at(r(), r()); p.r = r.range(2, 4);
      if (C.inside(ground, p.x, p.y) && !taken.some(q => C.inside(q, p.x, p.y))) b.trees.push(p);
    }
  }

  function church(b, big) {
    const bx = C.obb(b.lot), l = Math.min(big ? 46 : 24, bx.L * 0.6), w = Math.min(l * 0.38, bx.W * 0.4), k = l / 2 + w * 0.3;
    b.use = 'church';
    b.buildings.push(rect(b.c, bx.ux, bx.uy, l, w, big ? 18 : 9, 1.2, 'church'));
    b.buildings.push(rect({ x: b.c.x - bx.ux * k, y: b.c.y - bx.uy * k }, bx.ux, bx.uy, w * 0.75, w * 0.75, big ? 42 : 18, 2.4, 'church'));
  }

  // Four corners, the first two along the street, plus height and roof pitch.
  function rect(c, ux, uy, w, d, h, roof, style) {
    const q = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([s, t]) => ({ x: c.x + ux * s * w / 2 - uy * t * d / 2, y: c.y + uy * s * w / 2 + ux * t * d / 2 }));
    return Object.assign(q, { h, roof, style, w, d });
  }
  function grow(q, m) {
    const x = (q[0].x + q[2].x) / 2, y = (q[0].y + q[2].y) / 2, l = C.dist(q[0], q[2]) / 2, k = (l + m) / l;
    return q.map(p => ({ x: x + (p.x - x) * k, y: y + (p.y - y) * k }));
  }
  function overlap(a, b, tol) {
    for (const q of [a, b]) for (let i = 0; i < 2; i++) {
      const l = C.dist(q[i], q[i + 1]) || 1, x = (q[i + 1].x - q[i].x) / l, y = (q[i + 1].y - q[i].y) / l;
      let a0 = 1e9, a1 = -1e9, b0 = 1e9, b1 = -1e9;
      for (const p of a) { const t = p.x * x + p.y * y; a0 = Math.min(a0, t); a1 = Math.max(a1, t); }
      for (const p of b) { const t = p.x * x + p.y * y; b0 = Math.min(b0, t); b1 = Math.max(b1, t); }
      if (a1 < b0 + tol || b1 < a0 + tol) return false;
    }
    return true;
  }
  // The block's outline as runs between its corners, longest first.
  function sidesOf(poly) {
    const n = poly.length, corners = [];
    for (let i = 0; i < n; i++) {
      const a = poly[(i + n - 1) % n], c = poly[i], d = poly[(i + 1) % n], l = C.dist(a, c) * C.dist(c, d) || 1;
      if (a.road !== c.road || ((c.x - a.x) * (d.x - c.x) + (c.y - a.y) * (d.y - c.y)) / l < 0.85) corners.push(i);
    }
    if (!corners.length) corners.push(0);
    return corners.map((s, k) => {
      const e = corners[(k + 1) % corners.length], pts = [poly[s]];
      let i = s, len = 0;
      do { const p = poly[i]; i = (i + 1) % n; pts.push(poly[i]); len += C.dist(p, poly[i]); } while (i !== e);
      return { pts, len, road: poly[s].road };
    }).filter(s => s.road).sort((x, y) => y.len - x.len);
  }
  function along(pts, s) {
    for (let i = 1; ; i++) {
      const a = pts[i - 1], b = pts[i], l = C.dist(a, b);
      if (s <= l || i === pts.length - 1) { const t = l ? s / l : 0; return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }; }
      s -= l;
    }
  }

  function fill(b, K, r, P, centrality) {
    const poly = b.lot, n = poly.length, base = r.range(K.h[0], K.h[1]);
    const tall = (b.style === 'tower' ? P.towerHeight / 45 : P.floors) * (b.style === 'inner' ? 0.75 + 0.5 * centrality : 1);
    const spread = b.style === 'suburb' ? 1.6 - P.density : 1;
    for (const { pts, len } of sidesOf(poly)) for (let s = 0; s < len - 5;) {
      let w = r.range(K.w[0], K.w[1]);
      if (len - s < w * 1.5) w = Math.min(len - s - 0.01, K.w[1] * 1.3);
      if (w < K.w[0] * 0.6) break;
      const A = along(pts, s), B = along(pts, s + w), l = C.dist(A, B);
      const ux = (B.x - A.x) / l, uy = (B.y - A.y) / l, mx = (A.x + B.x) / 2, my = (A.y + B.y) / 2;
      let room = 80; // depth of the block behind this plot
      for (let i = 0; i < n; i++) { const c = C.cross({ x: mx - uy, y: my + ux }, { x: mx - uy * 80, y: my + ux * 80 }, poly[i], poly[(i + 1) % n]); if (c) room = Math.min(room, 1 + c[0] * 79); }
      const set = Math.min(K.set * r.range(0.8, 1.2), room * 0.2);
      const d = Math.min(r.range(K.d[0], K.d[1]), room < 2 * K.d[0] + 2 * set ? room - 2 * set - 0.5 : room / 2 - set);
      let ok = d > 4.5 && l > 4;
      if (ok) {
        const h = (K.gap ? r.range(K.h[0], K.h[1]) : base * r.range(0.82, 1.18)) * tall * (b.style === 'tower' ? 0.6 + 1.2 * r() ** 2 : 1);
        const q = rect({ x: mx - uy * (set + d / 2), y: my + ux * (set + d / 2) }, ux, uy, l, d, h, r() < K.roof ? 1 : 0, b.style);
        ok = grow(q, -0.9).every(p => C.inside(poly, p.x, p.y)) && !b.buildings.some(o => overlap(o, q, K.gap ? -2 : 0.8));
        if (ok) b.buildings.push(q);
      }
      s += ok ? w + K.gap * spread * r.range(0.7, 1.4) : 2.5;
    }
  }
})(typeof window !== 'undefined' ? window : globalThis);
