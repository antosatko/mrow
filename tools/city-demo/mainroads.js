// Stage 2: main roads. The old town, outlying villages and the gates to the
// rest of the world are joined by cheapest paths that prefer roads already
// built, the way country roads came before the city that filled them in.
(function (root) {
  'use strict';
  const C = root.City;

  function router(S, P) {
    const { N, cell, D } = S, road = new Uint8Array(N * N), near = new Uint8Array(N * N);
    const links = new Map(), n = C.noise(C.hash(P.seed, 11));
    const base = S.grid((p, k) => Math.hypot(p.x, p.y) > D - cell ? 1e9 : 1 + P.roadWander * 1.6 * Math.max(0, 0.45 + n.fbm(p.x / 260, p.y / 260)));
    const wet = k => S.water[k] < S.bankGap;
    const moves = [];
    for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++)
      if ((x || y) && !(Math.abs(x) !== 1 && Math.abs(y) !== 1 && x && y) && !(Math.abs(x) === 2 && !y) && !(Math.abs(y) === 2 && !x)) moves.push([x, y, Math.hypot(x, y) * cell]);
    const key = (a, b) => a < b ? a * 1048576 + b : b * 1048576 + a;
    const g = new Float32Array(N * N), from = new Int32Array(N * N);
    return {
      links, road,
      route(a, b, reuse) {
        const s = S.index(a), e = S.index(b), ex = e % N, ey = e / N | 0;
        g.fill(1e9); from.fill(-1); g[s] = 0;
        const heap = [[0, s]], done = new Uint8Array(N * N);
        const push = it => { let i = heap.push(it) - 1; while (i) { const q = (i - 1) >> 1; if (heap[q][0] <= it[0]) break; heap[i] = heap[q]; i = q; } heap[i] = it; };
        const pop = () => {
          const top = heap[0], it = heap.pop(), n = heap.length; if (!n) return top;
          let i = 0;
          for (;;) { let c = 2 * i + 1; if (c >= n) break; if (c + 1 < n && heap[c + 1][0] < heap[c][0]) c++; if (heap[c][0] >= it[0]) break; heap[i] = heap[c]; i = c; }
          heap[i] = it; return top;
        };
        while (heap.length) {
          const k = pop()[1];
          if (done[k]) continue; done[k] = 1;
          if (k === e) break;
          const x = k % N, y = k / N | 0;
          for (const [mx, my, len] of moves) {
            const nx = x + mx, ny = y + my;
            if (nx < 1 || ny < 1 || nx >= N - 1 || ny >= N - 1) continue;
            const q = ny * N + nx;
            if (done[q] || base[q] > 1e8) continue;
            const old = links.has(key(k, q));
            // No forks on a bridge.
            if (!old && ((wet(k) && road[k]) || (wet(q) && road[q]))) continue;
            const grade = (S.height[q] - S.height[k]) / len;
            let c = len * base[q] * (1 + 60 * grade * grade);
            if (old) c *= reuse;
            else { if (near[q] && !road[q]) c *= 1.7; if (wet(q)) c = len * (4 + 14 * P.bridgeCost); }
            if (g[k] + c < g[q]) {
              g[q] = g[k] + c; from[q] = k;
              push([g[q] + 0.35 * Math.hypot(nx - ex, ny - ey) * cell, q]);
            }
          }
        }
        if (from[e] < 0) return;
        for (let k = e; k !== s; k = from[k]) links.set(key(k, from[k]), [k, from[k]]);
        for (let k = e; k >= 0; k = from[k]) {
          road[k] = 1; const x = k % N, y = k / N | 0;
          for (let j = -4; j <= 4; j++) for (let i = -4; i <= 4; i++) if (x + i >= 0 && y + j >= 0 && x + i < N && y + j < N) near[(y + j) * N + x + i] = 1;
        }
      },
    };
  }

  C.makeMainRoads = function (S, P) {
    const r = C.rng(C.hash(P.seed, 12)), { R, D } = S, dry = p => S.sample(S.water, p) > S.bankGap + 20;
    const centre = { x: 0, y: 0, r: R, main: true }, villages = [];
    for (let t = 0; t < 400 && villages.length < P.villages; t++) {
      const a = r.range(0, 6.2832), d = R * r.range(0.45, 1.12), v = { x: Math.cos(a) * d, y: Math.sin(a) * d, r: R * r.range(0.16, 0.3) };
      if (dry(v) && villages.every(o => C.dist(o, v) > R * 0.42)) villages.push(v);
    }
    const G = router(S, P), sites = [centre, ...villages], pins = new Set([S.index(centre)]);
    // Relative neighbourhood graph, as the game's own roads use.
    const pairs = [];
    for (let i = 0; i < sites.length; i++) for (let j = i + 1; j < sites.length; j++) {
      const d = C.dist(sites[i], sites[j]);
      if (!sites.some((o, k) => k !== i && k !== j && C.dist(o, sites[i]) < d && C.dist(o, sites[j]) < d)) pairs.push([d, i, j]);
    }
    pairs.sort((a, b) => a[0] - b[0]);
    for (const [, i, j] of pairs) G.route(sites[i], sites[j], 0.45);
    const gates = [], a0 = r.range(0, 6.2832);
    for (let i = 0; i < P.gates; i++) {
      const a = a0 + (i + r.range(-0.3, 0.3)) * 6.2832 / P.gates, d = D - 2.5 * S.cell, p = { x: Math.cos(a) * d, y: Math.sin(a) * d };
      if (dry(p)) gates.push(p);
    }
    for (const p of gates) { G.route(centre, p, 0.45); pins.add(S.index(p)); }
    const rn = C.noise(C.hash(P.seed, 13));
    for (let k = 0; k < P.rings; k++) {
      const rad = R * (P.ringRadius + k * (0.95 - P.ringRadius) / Math.max(1, P.rings)), pts = [], m = 14;
      for (let i = 0; i < m; i++) {
        const a = i / m * 6.2832, q = rad * (1 + 0.28 * rn(Math.cos(a) * 1.1 + 5 * k, Math.sin(a) * 1.1)), p = { x: Math.cos(a) * q, y: Math.sin(a) * q };
        pts.push(dry(p) ? p : null);
      }
      for (let i = 0; i < m; i++) {
        const a = pts[i], b = pts[(i + 1) % m] || pts[(i + 2) % m];
        if (a && b && r() < P.ringComplete) G.route(a, b, 0.7);
      }
    }

    // Relax the whole graph at once, so shared stretches stay shared and
    // forks settle into natural Y shapes.
    const nodes = new Map(), get = k => { if (!nodes.has(k)) nodes.set(k, { k, ...S.pos(k), adj: [] }); return nodes.get(k); };
    for (const [a, b] of G.links.values()) { get(a).adj.push(get(b)); get(b).adj.push(get(a)); }
    const all = [...nodes.values()];
    for (let it = 0; it < P.roadSmooth; it++) {
      for (const n of all) {
        n.mx = n.x; n.my = n.y;
        if (pins.has(n.k) || n.adj.length < 2) continue;
        let x = 0, y = 0; for (const o of n.adj) { x += o.x; y += o.y; }
        n.mx = (n.x + x / n.adj.length) / 2; n.my = (n.y + y / n.adj.length) / 2;
      }
      for (const n of all) { n.x = n.mx; n.y = n.my; }
    }
    // Chains between forks, with straight bridges.
    const lines = [], seen = new Set(), ek = (a, b) => Math.min(a.k, b.k) * 1048576 + Math.max(a.k, b.k);
    const walk = (a, b) => {
      const c = [a]; let p = a, n = b;
      for (;;) { seen.add(ek(p, n)); c.push(n); if (n.adj.length !== 2 || n === a) break; const q = n.adj[0] === p ? n.adj[1] : n.adj[0]; if (seen.has(ek(n, q))) break; p = n; n = q; }
      return c;
    };
    for (const n of all) if (n.adj.length !== 2) for (const o of n.adj) if (!seen.has(ek(n, o))) lines.push(walk(n, o));
    for (const n of all) for (const o of n.adj) if (!seen.has(ek(n, o))) lines.push(walk(n, o));
    const out = lines.map(c => {
      c = c.map(p => ({ x: p.x, y: p.y }));
      for (let i = 0; i < c.length; i++) if (S.sample(S.water, c[i]) < S.bankGap) {
        let j = i; while (j + 1 < c.length && S.sample(S.water, c[j + 1]) < S.bankGap) j++;
        const a = Math.max(0, i - 2), b = Math.min(c.length - 1, j + 2);
        for (let k = a + 1; k < b; k++) { const t = (k - a) / (b - a); c[k] = { x: c[a].x + (c[b].x - c[a].x) * t, y: c[a].y + (c[b].y - c[a].y) * t }; }
        i = b;
      }
      return C.simplify(c, 1.2);
    });
    for (const p of gates) { const l = Math.hypot(p.x, p.y), k = S.pos(S.index(p)); out.push([k, { x: p.x / l * D * 1.02, y: p.y / l * D * 1.02 }]); }
    return { centre, villages, sites, gates, lines: out };
  };
})(typeof window !== 'undefined' ? window : globalThis);
