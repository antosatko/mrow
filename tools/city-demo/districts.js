// Stage 3: districts. How built-up each point is, which kind of district it
// lies in, and the cross field: the pair of natural street directions there.
(function (root) {
  'use strict';
  const C = root.City;

  C.makeDistricts = function (S, P, main, graph) {
    const { N, cell, R } = S, r = C.rng(C.hash(P.seed, 21)), n = C.noise(C.hash(P.seed, 22));
    const dist = new Float32Array(N * N).fill(1e9), c4 = new Float32Array(N * N), s4 = new Float32Array(N * N), w = new Float32Array(N * N);
    // Directions repeat every quarter turn, so they blend as cos/sin of 4x the angle.
    const mark = (a, b, wt, road) => {
      const l = C.dist(a, b), t = 4 * Math.atan2(b.y - a.y, b.x - a.x), m = Math.ceil(l / (cell * 0.5));
      for (let i = 0; i <= m; i++) {
        const p = { x: a.x + (b.x - a.x) * i / m, y: a.y + (b.y - a.y) * i / m };
        if (Math.hypot(p.x, p.y) > S.D) continue;
        const k = S.index(p);
        c4[k] += wt * Math.cos(t); s4[k] += wt * Math.sin(t); w[k] += wt;
        if (road) dist[k] = 0;
      }
    };
    for (const e of graph.edges.values()) {
      if (e.type !== 'bound') mark(graph.nodes[e.a], graph.nodes[e.b], 1.5 * P.followRoads + 0.02, e.type === 'main');
    }
    const relax = (k, q, d) => { if (dist[q] + d < dist[k]) dist[k] = dist[q] + d; }, di = cell * 1.414;
    for (let j = 1; j < N - 1; j++) for (let i = 1; i < N - 1; i++) { const k = j * N + i; relax(k, k - 1, cell); relax(k, k - N, cell); relax(k, k - N - 1, di); relax(k, k - N + 1, di); }
    for (let j = N - 2; j > 0; j--) for (let i = N - 2; i > 0; i--) { const k = j * N + i; relax(k, k + 1, cell); relax(k, k + N, cell); relax(k, k + N + 1, di); relax(k, k + N - 1, di); }

    const seeds = [], m = Math.max(1, P.districts);
    for (let i = 0; i < m; i++) {
      const a = i * 2.39996 + r() * 1.2, d = R * 1.05 * Math.sqrt((i + 0.5) / m);
      seeds.push({ x: Math.cos(a) * d, y: Math.sin(a) * d, ang: r.range(0, Math.PI / 2), ind: r() });
    }
    const district = p => {
      const q = { x: p.x + 90 * n(p.x / 200, p.y / 200), y: p.y + 90 * n(p.y / 200, p.x / 200 + 9) };
      let b = seeds[0], d = 1e9;
      for (const s of seeds) { const e = C.dist(s, q); if (e < d) { d = e; b = s; } }
      return b;
    };

    // Spread the directions smoothly outwards from roads, shores and slopes.
    for (let k = 0; k < N * N; k++) {
      const p = S.pos(k), add = (a, wt) => { c4[k] += wt * Math.cos(4 * a); s4[k] += wt * Math.sin(4 * a); w[k] += wt; };
      add(district(p).ang, 0.002 + 0.05 * P.planned);
      add(Math.atan2(p.y, p.x), 0.12 * P.radial * Math.exp(-Math.hypot(p.x, p.y) / (R * 0.5)));
      const g = Math.hypot(S.gx[k], S.gy[k]);
      add(Math.atan2(S.gy[k], S.gx[k]), P.contours * Math.min(1, 25 * g * g));
    }
    const fc = new Float32Array(N * N), fs = new Float32Array(N * N);
    for (let k = 0; k < N * N; k++) { fc[k] = c4[k] / w[k]; fs[k] = s4[k] / w[k]; }
    for (let it = 0; it < 90; it++) for (let j = 1; j < N - 1; j++) for (let i = 1; i < N - 1; i++) {
      const k = j * N + i, t = 1 / (1 + w[k]);
      fc[k] = (0.25 * (fc[k - 1] + fc[k + 1] + fc[k - N] + fc[k + N]) + c4[k]) * t;
      fs[k] = (0.25 * (fs[k - 1] + fs[k + 1] + fs[k - N] + fs[k + N]) + s4[k]) * t;
    }

    // 1 in the centre, 0 at the city's edge.
    const urban = p => {
      const d = Math.hypot(p.x, p.y);
      let u = 1 - d / R + P.raggedEdge * 0.4 * n.fbm(p.x / (R * 0.4), p.y / (R * 0.4)) * C.smooth(0, R * 0.6, d);
      for (const v of main.villages) u = Math.max(u, 0.55 * (1 - C.dist(p, v) / v.r));
      // Ribbon development along the roads out.
      return u + P.ribbon * 0.3 * Math.exp(-S.sample(dist, p) / 70) * C.smooth(1.4 * R, 0.8 * R, d);
    };
    const style = p => {
      const u = urban(p);
      if (u <= 0.04) return 'rural';
      const d = Math.hypot(p.x, p.y) / R * (1 + 0.25 * n(p.x / 170, p.y / 170 + 4));
      if (d < P.oldTown) return 'core';
      for (const v of main.villages) if (C.dist(p, v) < v.r * 0.3) return 'core';
      if (u < 0.62 && district(p).ind < P.industry) return 'industry';
      return d < P.oldTown + P.innerCity ? 'inner' : 'suburb';
    };
    const turn = C.noise(C.hash(P.seed, 23));
    const loose = st => st === 'core' ? P.organicCore : P.organicOuter * (st === 'inner' ? 0.5 : st === 'industry' ? 0.2 : 1);
    const angle = (p, lo) => Math.atan2(S.sample(fs, p), S.sample(fc, p)) / 4
      + lo * 0.9 * turn(p.x / 130, p.y / 130) + lo * 0.35 * turn(p.x / 45, p.y / 45 + 50);
    return { urban, style, angle, loose, roadDist: p => S.sample(dist, p) };
  };
})(typeof window !== 'undefined' ? window : globalThis);
