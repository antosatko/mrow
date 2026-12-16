// Stage 4: streets. The areas between main roads are cut again and again along
// the cross field until each block suits its district.
(function (root) {
  'use strict';
  const C = root.City;
  const SIZE = { core: 'blockCore', inner: 'blockInner', suburb: 'blockSuburb', industry: 'blockIndustry' };
  const ASPECT = { core: 1.3, inner: 1.5, industry: 1.4 };

  C.cutStreets = function (S, P, G, D) {
    const queue = G.faces.map((f, i) => f ? i : -1).filter(i => i >= 0), info = [];
    for (let qi = 0; qi < queue.length && qi < 12000; qi++) {
      const f = queue[qi], poly = G.poly(f), area = C.area(poly), box = C.obb(poly), c = C.centroid(poly);
      const meta = info[f] = { rural: true, style: 'rural', water: false };
      if (!box || area < 60) continue;
      let built = 0, total = 0, wet = 0;
      const count = {}, k = area > 40000 ? 9 : 5;
      const look = p => { total++; if (S.sample(S.water, p) < S.bankGap * 0.6) { wet++; return; } const s = D.style(p); if (s !== 'rural') { built++; count[s] = (count[s] || 0) + 1; } };
      for (let j = 0; j < k; j++) for (let i = 0; i < k; i++) {
        const p = box.at((i + 0.5) / k, (j + 0.5) / k);
        if (C.inside(poly, p.x, p.y)) look(p);
      }
      if (!total) look(c);
      if (wet > total / 2) { meta.water = true; continue; }
      if (!built) continue;
      const st = Object.keys(count).sort((a, b) => count[b] - count[a])[0];
      meta.style = st; meta.rural = built < total / 2;
      // Seeded by place, so a block's fate does not depend on its neighbours.
      const r = C.rng(C.hash(P.seed, 31, Math.round(c.x), Math.round(c.y)));
      const size = P[SIZE[st]], target = size * size * Math.exp(C.clamp(r.gauss(), -2, 2) * 0.55 * P.blockVariety) * (meta.rural ? 1.5 : 1);
      if (area < 1.5 * target) continue;
      const g = cut(P, G, D, f, poly, area, box, st, target, st === 'suburb' ? P.longBlocks : ASPECT[st], r);
      if (g >= 0) queue.push(f, g);
    }
    return info;
  };

  // Cuts one face in two with the best of several candidate streets.
  function cut(P, G, D, f, poly, area, box, st, target, asp, r) {
    const lo = D.loose(st), short = Math.sqrt(target / asp), long = short * asp;
    const acrossLong = box.L / long >= box.W / short * 0.8;
    const n = Math.max(2, Math.round(acrossLong ? box.L / long : box.W / short));
    const type = area > 45000 ? 'collector' : st === 'core' && area < 3 * target ? 'alley' : 'local';
    const rank = { collector: 3, local: 2, alley: 1 }[type];
    const cont = st === 'core' ? P.crossings * 0.4 : P.crossings, minGap = Math.min(26, short * 0.4);
    const heading = Math.atan2(box.uy, box.ux) + (acrossLong ? Math.PI / 2 : 0);
    let best = null;
    for (let tr = 0; tr < 10; tr++) {
      // A whole number of blocks along the side, loosened where organic.
      let t = (Math.floor(n / 2) + (n % 2 && r() < 0.5 ? 1 : 0)) / n;
      t = C.clamp(t + r.range(-1, 1) * (0.04 + 0.22 * lo + 0.015 * tr), 0.15, 0.85);
      // Crescents miss their own middle, so look for ground along the cut.
      const j = r.range(-0.06, 0.06), p = [0.5, 0.35, 0.65, 0.2, 0.8, 0.08, 0.92].map(o => acrossLong ? box.at(t, o + j) : box.at(o + j, t)).find(q => C.inside(poly, q.x, q.y));
      if (!p) continue;
      const straight = tr > 6; // give up on the field if it keeps failing
      const a = trace(p, heading, straight), b = trace(p, heading + Math.PI, straight);
      if (!a || !b) continue;
      const A = end(a), B = end(b);
      if ((A.node >= 0 && A.node === B.node) || (A.node < 0 && B.node < 0 && A.hit === B.hit)) continue;
      if (C.dist(A.p, B.p) < 12 || Math.min(A.sin, B.sin) < 0.45) continue;
      // Spread a snapped end's shift along the street instead of kinking it.
      const path = [...a.pts.slice().reverse(), p, ...b.pts].map(q => {
        const wa = Math.max(0, 1 - C.dist(q, A.q) / 70), wb = Math.max(0, 1 - C.dist(q, B.q) / 70);
        return { x: q.x + wa * (A.p.x - A.q.x) + wb * (B.p.x - B.q.x), y: q.y + wa * (A.p.y - A.q.y) + wb * (B.p.y - B.q.y) };
      });
      path[0] = A.p; path[path.length - 1] = B.p;
      const line = C.simplify(path, 0.6);
      if (!clear(line)) continue;
      const ring = half(A, B, line), a1 = C.area(ring), a2 = area - a1, low = Math.min(a1, a2);
      if (low < 0.38 * target) continue;
      const score = 1.2 * low / Math.max(a1, a2) + 18.8 * a1 / C.perimeter(ring) ** 2 + 0.9 * (A.sin + B.sin) + A.bonus + B.bonus + r() * 0.5 * lo;
      if (!best || score > best.score) best = { score, A, B, line };
    }
    if (!best) return -1;
    const [i, j] = [best.A, best.B].map(e => e.node >= 0 ? e.node : insert(e));
    if (i === j || G.nodes[i].adj.has(j)) return -1;
    return G.split(f, i, j, best.line.slice(1, -1), { type, rank });

    function insert(e) {
      return G.insertOn(e.u, e.v, e.p);
    }
    function trace(p, h, straight) {
      const pts = [];
      for (let i = 0; i < 260; i++) {
        let a = D.angle(p, lo); a += Math.round((h - a) / (Math.PI / 2)) * Math.PI / 2;
        if (straight || (i === 0 && Math.abs(a - h) > 0.7)) a = h;
        const q = { x: p.x + Math.cos(a) * 9, y: p.y + Math.sin(a) * 9 };
        let hit = -1, ht = 2;
        for (let e = 0; e < poly.length; e++) {
          const c = C.cross(p, q, poly[e], poly[(e + 1) % poly.length]);
          if (c && c[0] < ht) { ht = c[0]; hit = e; }
        }
        if (hit >= 0) { const e = { x: p.x + (q.x - p.x) * ht, y: p.y + (q.y - p.y) * ht }; pts.push(e); return { pts, hit, q: e, h: a }; }
        pts.push(q); p = q; h = a;
      }
      return null;
    }
    // Where a street meets the block's edge: sometimes carried on from the
    // street opposite (a crossroads), otherwise a T-junction clear of others.
    function end({ hit, q, h }) {
      const cyc = G.faces[f], m = poly.length;
      const sin = (x, y) => Math.abs(Math.sin(Math.atan2(y.y - x.y, y.x - x.x) - h));
      let at = -1, bd = 1e9, gap = 1e9;
      cyc.forEach((n, i) => {
        const d = C.dist(poly[i], q), deg = G.nodes[n].adj.size;
        const reach = deg === 3 ? minGap * (0.6 + 1.2 * cont) : deg === 2 ? 9 : 0;
        if (d < reach && d < bd && (deg === 2 || d < 12 || r() < cont)) { bd = d; at = i; }
      });
      cyc.forEach((n, i) => { if (G.nodes[n].adj.size > 2 && i !== at) gap = Math.min(gap, C.dist(poly[i], q)); });
      let bonus = gap < minGap ? -0.3 - 1.6 * (1 - gap / minGap) : 0;
      if (at < 0) return { node: -1, u: cyc[hit], v: cyc[(hit + 1) % m], hit, q, p: q, sin: sin(poly[hit], poly[(hit + 1) % m]), bonus };
      if (G.nodes[cyc[at]].adj.size === 3) bonus += 1.2 * cont - 0.5;
      return { node: cyc[at], at, hit, q, p: poly[at], sin: Math.min(sin(poly[(at + m - 1) % m], poly[at]), sin(poly[at], poly[(at + 1) % m])), bonus };
    }
    function clear(line) {
      for (let i = 1; i < line.length; i++) {
        let a = line[i - 1], b = line[i];
        const l = C.dist(a, b), s = 0.3 / l; if (l < 0.7) return false;
        const a0 = a;
        if (i === 1) a = { x: a.x + (b.x - a.x) * s, y: a.y + (b.y - a.y) * s };
        if (i === line.length - 1) b = { x: b.x + (a0.x - b.x) * s, y: b.y + (a0.y - b.y) * s };
        for (let e = 0; e < poly.length; e++) if (C.cross(a, b, poly[e], poly[(e + 1) % poly.length])) return false;
        for (let k = 1; k < i - 1; k++) if (C.cross(a, b, line[k - 1], line[k])) return false;
      }
      return C.inside(poly, (line[0].x + line[1].x) / 2, (line[0].y + line[1].y) / 2);
    }
    // Outline of the part running from A round the block to B and back.
    function half(A, B, line) {
      const n = poly.length, o = [A.p], stop = B.node >= 0 ? B.at : (B.hit + 1) % n;
      for (let k = A.node >= 0 ? (A.at + 1) % n : (A.hit + 1) % n, g = 0; k !== stop && g <= n; k = (k + 1) % n, g++) o.push(poly[k]);
      o.push(B.p);
      for (let k = line.length - 2; k > 0; k--) o.push(line[k]);
      return o;
    }
  }

  // Most blocks on the rim back onto the fields instead of onto a street, so
  // the outline does not read as a wall. Each keeps at least one street.
  function openEdge(P, G, info) {
    const built = f => f >= 0 && info[f] && !info[f].rural && !info[f].water;
    for (let f = 0; f < G.faces.length; f++) {
      if (!built(f)) continue;
      const c = G.faces[f], run = c.map((n, i) => G.edge(n, c[(i + 1) % c.length])), p = c.map(n => G.nodes[n]), o = C.centroid(p);
      const rim = run.map((e, i) => e && e.type !== 'main' && C.isRoad(e) && e.type !== 'quay' && !built(G.sideOf(c[(i + 1) % c.length], c[i])));
      if (!rim.includes(true) || C.area(p) > 22000 || run.every((e, i) => !e || rim[i] || !C.isRoad(e))) continue;
      if (C.rng(C.hash(P.seed, 42, Math.round(o.x), Math.round(o.y)))() < P.openEdge) run.forEach((e, i) => { if (rim[i]) e.type = 'hedge'; });
    }
  }

  // Stage 5: drop streets in open country, then close some into dead ends.
  C.finishStreets = function (S, P, G, info) {
    const meta = f => info[f] || { rural: true }, minor = e => e.type === 'local' || e.type === 'alley';
    for (const e of [...G.edges.values()]) {
      const a = meta(G.sideOf(e.a, e.b)), b = meta(G.sideOf(e.b, e.a)), open = m => m.rural || m.water;
      if (e.type === 'main' || e.type === 'bound') continue;
      if (e.type === 'bank') { if (P.quays && open(a) !== open(b) && (a.water || b.water)) e.type = 'quay'; continue; }
      if (open(a) && open(b)) G.dropEdge(e.a, e.b);
    }
    const r = C.rng(C.hash(P.seed, 41)), used = new Set(), seen = new Set(), key = C.Graph.key;
    for (const e0 of [...G.edges.values()]) {
      if (!minor(e0) || seen.has(key(e0.a, e0.b))) continue;
      const chain = [e0.a, e0.b];
      for (const fwd of [false, true]) for (;;) {
        const n = fwd ? chain[chain.length - 1] : chain[0], m = fwd ? chain[chain.length - 2] : chain[1];
        if (G.nodes[n].adj.size !== 2) break;
        const x = [...G.nodes[n].adj].find(k => k !== m);
        if (chain.includes(x) || !minor(G.edge(n, x))) break;
        if (fwd) chain.push(x); else chain.unshift(x);
      }
      for (let i = 1; i < chain.length; i++) seen.add(key(chain[i - 1], chain[i]));
      const fa = G.sideOf(e0.a, e0.b), fb = G.sideOf(e0.b, e0.a), roll = r(), flip = r() < 0.5;
      // Each block joins at most one neighbour, so they never grow without end.
      if (fa < 0 || fb < 0 || fa === fb || used.has(fa) || used.has(fb) || meta(fa).rural || meta(fb).rural) continue;
      const st = meta(fa).style;
      if (roll > P.deadEnds * (st === 'suburb' ? 1 : st === 'core' ? 0.6 : 0.3)) continue;
      if (flip) chain.reverse();
      if (G.nodes[chain[0]].adj.size < 3 || G.nodes[chain[chain.length - 1]].adj.size < 3) continue;
      let len = 0;
      for (let i = 1; i < chain.length; i++) len += C.dist(G.nodes[chain[i - 1]], G.nodes[chain[i]]);
      if (len < 55) continue;
      used.add(fa); used.add(fb);
      let left = Math.min(len * 0.5, 34);
      for (let i = chain.length - 1; i > 0 && left > 0.5; i--) {
        const a = chain[i - 1], b = chain[i], A = G.nodes[a], B = G.nodes[b], l = C.dist(A, B);
        if (l <= left + 4) { G.dropEdge(a, b); left -= l; continue; }
        const t = 1 - left / l, m = G.insertOn(a, b, { x: A.x + (B.x - A.x) * t, y: A.y + (B.y - A.y) * t });
        G.dropEdge(m, b); break;
      }
    }
    openEdge(P, G, info);
    const main = new Set();
    for (const e of G.edges.values()) if (e.type === 'main' || e.type === 'bound') main.add(e.a).add(e.b);
    G.keepConnected(i => main.has(i));
    G.buildFaces();
  };
})(typeof window !== 'undefined' ? window : globalThis);
