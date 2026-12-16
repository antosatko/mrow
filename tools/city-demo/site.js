// Stage 1: the ground the city stands on: water, hills, and the grid of
// samples the later stages read.
(function (root) {
  'use strict';
  const C = root.City;

  C.makeSite = function (P) {
    const R = P.radius, D = R * 1.5, r = C.rng(C.hash(P.seed, 1));
    const n1 = C.noise(C.hash(P.seed, 2)), n2 = C.noise(C.hash(P.seed, 3));
    const N = Math.min(300, Math.ceil(2 * D / 10)), cell = 2 * D / N;
    const S = { R, D, N, cell, river: null, coast: null };

    const line = (ang, off, amp, wave, seed) => {
      const dx = Math.cos(ang), dy = Math.sin(ang), pts = [];
      for (let s = -1.5 * D; s <= 1.5 * D; s += 40) {
        const l = off + amp * (n1(s / wave, seed) - n1(0, seed));
        pts.push({ x: dx * s - dy * l, y: dy * s + dx * l });
      }
      return pts;
    };
    const side = (pts, w) => pts.map((p, i) => {
      const a = pts[Math.max(0, i - 1)], b = pts[Math.min(pts.length - 1, i + 1)], l = C.dist(a, b);
      return { x: p.x - (b.y - a.y) / l * w, y: p.y + (b.x - a.x) / l * w };
    });
    const ang = r.range(0, Math.PI * 2);
    S.bankGap = 11; // land between the water and the quay line
    if (P.river > 0) {
      const w = P.river / 2, off = Math.max(P.riverOffset * R, w + 45);
      const mid = line(ang, off, P.meander * R * 0.8, R * 0.8, 5.5);
      S.river = { mid, w, a: side(mid, w + S.bankGap), b: side(mid, -w - S.bankGap) };
    }
    if (P.coast > 0) {
      // The slider brings the shore from the far edge to just outside the centre.
      const off = R * (1.35 - 1.1 * P.coast);
      const mid = line(ang + Math.PI / 2 + r.range(-0.4, 0.4), off, R * 0.35, R * 0.7, 9.5);
      const e = mid[mid.length - 1], s = mid[0], nx = -(e.y - s.y), ny = e.x - s.x, l = Math.hypot(nx, ny) / (3 * D);
      S.coast = { mid, a: side(mid, -S.bankGap), poly: mid.concat([{ x: e.x + nx / l, y: e.y + ny / l }, { x: s.x + nx / l, y: s.y + ny / l }]) };
    }
    const pline = (p, pts) => { let d = 1e9; for (let i = 1; i < pts.length; i++) d = Math.min(d, C.segDist(p, pts[i - 1], pts[i])); return d; };
    // Distance to the water's edge, negative in the water.
    S.waterDist = p => {
      let d = 1e9;
      if (S.river) d = pline(p, S.river.mid) - S.river.w;
      if (S.coast) { const c = pline(p, S.coast.mid); d = Math.min(d, C.inside(S.coast.poly, p.x, p.y) ? -c : c); }
      return d;
    };

    const grid = f => {
      const g = new Float32Array(N * N);
      for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) g[j * N + i] = f({ x: (i + 0.5) * cell - D, y: (j + 0.5) * cell - D }, j * N + i);
      return g;
    };
    S.grid = grid;
    S.sample = (g, p) => {
      const x = C.clamp((p.x + D) / cell - 0.5, 0, N - 1.001), y = C.clamp((p.y + D) / cell - 0.5, 0, N - 1.001);
      const i = x | 0, j = y | 0, u = x - i, v = y - j, k = j * N + i;
      return (g[k] * (1 - u) + g[k + 1] * u) * (1 - v) + (g[k + N] * (1 - u) + g[k + N + 1] * u) * v;
    };
    S.index = p => C.clamp((p.y + D) / cell | 0, 0, N - 1) * N + C.clamp((p.x + D) / cell | 0, 0, N - 1);
    S.pos = k => ({ x: (k % N + 0.5) * cell - D, y: ((k / N | 0) + 0.5) * cell - D });
    S.water = grid(S.waterDist);
    S.height = grid((p, k) => {
      const w = S.water[k];
      if (w < 0) return Math.max(-5, w * 0.4);
      let h = P.hills * (0.5 + 0.8 * n2.fbm(p.x / 700, p.y / 700));
      h += P.centreHill * Math.exp(-(p.x * p.x + p.y * p.y) / (R * R * 0.06));
      return 2 + Math.max(0, h) * C.smooth(0, 260, w);
    });
    const gx = new Float32Array(N * N), gy = new Float32Array(N * N);
    for (let j = 1; j < N - 1; j++) for (let i = 1; i < N - 1; i++) {
      const k = j * N + i;
      gx[k] = (S.height[k + 1] - S.height[k - 1]) / (2 * cell); gy[k] = (S.height[k + N] - S.height[k - N]) / (2 * cell);
    }
    S.gx = gx; S.gy = gy;
    return S;
  };
})(typeof window !== 'undefined' ? window : globalThis);
