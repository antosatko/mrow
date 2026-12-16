// Seeded randomness, noise and polygon helpers shared by the generator stages.
(function (root) {
  'use strict';
  const C = root.City = root.City || {};

  C.hash = function (...v) {
    let h = 0x9e3779b9;
    for (const x of v) {
      h = Math.imul(h ^ (x | 0), 0x85ebca6b); h ^= h >>> 13;
      h = Math.imul(h, 0xc2b2ae35); h ^= h >>> 16;
    }
    return h >>> 0;
  };
  // Each stage and each block seeds its own stream, so moving one slider does
  // not reshuffle everything else.
  C.rng = function (seed) {
    let a = seed >>> 0;
    const f = () => {
      a = (a + 0x6d2b79f5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    f.range = (lo, hi) => lo + (hi - lo) * f();
    f.gauss = () => Math.sqrt(-2 * Math.log(1 - f())) * Math.cos(6.283185 * f());
    return f;
  };
  // Gradient noise, about -1..1.
  C.noise = function (seed) {
    const g = (ix, iy, dx, dy) => {
      const a = C.hash(seed, ix, iy) / 4294967296 * 6.283185;
      return Math.cos(a) * dx + Math.sin(a) * dy;
    };
    const f = (x, y) => {
      const ix = Math.floor(x), iy = Math.floor(y), dx = x - ix, dy = y - iy;
      const s = t => t * t * t * (t * (t * 6 - 15) + 10), u = s(dx), v = s(dy);
      const a = g(ix, iy, dx, dy), b = g(ix + 1, iy, dx - 1, dy);
      const c = g(ix, iy + 1, dx, dy - 1), d = g(ix + 1, iy + 1, dx - 1, dy - 1);
      return 1.5 * (a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v);
    };
    f.fbm = (x, y) => (f(x, y) + 0.5 * f(2 * x + 7, 2 * y) + 0.25 * f(4 * x, 4 * y + 3)) / 1.5;
    return f;
  };
  C.clamp = (x, a, b) => x < a ? a : x > b ? b : x;
  C.smooth = (a, b, x) => { const t = C.clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
  C.dist = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);

  C.area = function (p) {
    let s = 0;
    for (let i = 0, j = p.length - 1; i < p.length; j = i++) s += p[j].x * p[i].y - p[i].x * p[j].y;
    return s / 2;
  };
  C.centroid = function (p) {
    let a = 0, x = 0, y = 0; const o = p[0];
    for (let i = 0, j = p.length - 1; i < p.length; j = i++) {
      const ax = p[j].x - o.x, ay = p[j].y - o.y, bx = p[i].x - o.x, by = p[i].y - o.y;
      const c = ax * by - bx * ay; a += c; x += (ax + bx) * c; y += (ay + by) * c;
    }
    return Math.abs(a) < 1e-9 ? { x: o.x, y: o.y } : { x: o.x + x / (3 * a), y: o.y + y / (3 * a) };
  };
  C.perimeter = p => p.reduce((s, q, i) => s + C.dist(q, p[(i + 1) % p.length]), 0);
  C.inside = function (p, x, y) {
    let r = false;
    for (let i = 0, j = p.length - 1; i < p.length; j = i++) {
      const a = p[i], b = p[j];
      if ((a.y > y) !== (b.y > y) && x < (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x) r = !r;
    }
    return r;
  };
  C.segDist = function (p, a, b) {
    const dx = b.x - a.x, dy = b.y - a.y, l = dx * dx + dy * dy;
    const t = l ? C.clamp(((p.x - a.x) * dx + (p.y - a.y) * dy) / l, 0, 1) : 0;
    return Math.hypot(p.x - a.x - t * dx, p.y - a.y - t * dy);
  };
  // Crossing of a-b and c-d as [t along ab, t along cd], or null.
  C.cross = function (a, b, c, d) {
    const rx = b.x - a.x, ry = b.y - a.y, sx = d.x - c.x, sy = d.y - c.y, k = rx * sy - ry * sx;
    if (Math.abs(k) < 1e-9) return null;
    const qx = c.x - a.x, qy = c.y - a.y, t = (qx * sy - qy * sx) / k, u = (qx * ry - qy * rx) / k;
    return t >= 0 && t <= 1 && u >= 0 && u <= 1 ? [t, u] : null;
  };
  // Smallest oriented box over the polygon's own edge directions.
  C.obb = function (p) {
    let best = null;
    for (let i = 0; i < p.length; i++) {
      const a = p[i], b = p[(i + 1) % p.length], l = C.dist(a, b);
      if (l < 4) continue;
      const ux = (b.x - a.x) / l, uy = (b.y - a.y) / l;
      let u0 = 1e9, u1 = -1e9, v0 = 1e9, v1 = -1e9;
      for (const q of p) {
        const u = q.x * ux + q.y * uy, v = q.y * ux - q.x * uy;
        if (u < u0) u0 = u; if (u > u1) u1 = u; if (v < v0) v0 = v; if (v > v1) v1 = v;
      }
      const A = (u1 - u0) * (v1 - v0);
      if (!best || A < best.A) best = { A, ux, uy, u0, u1, v0, v1 };
    }
    if (!best) return null;
    let { ux, uy, u0, u1, v0, v1 } = best;
    if (u1 - u0 < v1 - v0) [ux, uy, u0, u1, v0, v1] = [-uy, ux, v0, v1, -u1, -u0];
    // u is the long axis, v the short one.
    return { ux, uy, u0, u1, v0, v1, L: u1 - u0, W: v1 - v0,
      at: (s, t) => { const u = u0 + s * (u1 - u0), v = v0 + t * (v1 - v0); return { x: u * ux - v * uy, y: u * uy + v * ux }; } };
  };
  C.simplify = function (p, eps) {
    if (p.length < 3) return p.slice();
    const keep = new Uint8Array(p.length); keep[0] = keep[p.length - 1] = 1;
    const st = [[0, p.length - 1]];
    while (st.length) {
      const [a, b] = st.pop(); let m = 0, k = -1;
      for (let i = a + 1; i < b; i++) { const d = C.segDist(p[i], p[a], p[b]); if (d > m) { m = d; k = i; } }
      if (m > eps) { keep[k] = 1; st.push([a, k], [k, b]); }
    }
    return p.filter((_, i) => keep[i]);
  };
  // Inward offset with its own distance per edge. Dead-end streets appear as
  // slits (out and back along one edge) and get a square cap at the tip. Each
  // returned point says whether the edge it starts lies on a street.
  C.inset = function (p, w, road) {
    let L = [];
    const n = p.length;
    for (let i = 0; i < n; i++) {
      const a = p[i], b = p[(i + 1) % n], l = C.dist(a, b);
      if (l < 0.05) continue;
      const dx = (b.x - a.x) / l, dy = (b.y - a.y) / l;
      L.push({ x: a.x, y: a.y, ex: b.x, ey: b.y, dx, dy, w: w[i], road: !road || road[i] });
    }
    const M = [];
    for (let i = 0; i < L.length; i++) {
      const a = L[i], b = L[(i + 1) % L.length]; M.push(a);
      if (a.dx * b.dx + a.dy * b.dy < -0.5 && a.dx * b.dy - a.dy * b.dx < 0.02) {
        let dx = -b.dy + a.dy, dy = b.dx - a.dx; const l = Math.hypot(dx, dy) || 1;
        M.push({ x: a.ex, y: a.ey, ex: a.ex, ey: a.ey, dx: dx / l, dy: dy / l, w: Math.max(a.w, b.w), road: a.road });
      }
    }
    L = M;
    for (let it = 0; it < 40 && L.length >= 3; it++) {
      const V = L.map((b, i) => {
        const a = L[(i + L.length - 1) % L.length];
        const ax = a.x - a.dy * a.w, ay = a.y + a.dx * a.w, bx = b.x - b.dy * b.w, by = b.y + b.dx * b.w;
        const k = a.dx * b.dy - a.dy * b.dx;
        if (Math.abs(k) < 0.03) { const m = Math.max(a.w, b.w); return { x: b.x - b.dy * m, y: b.y + b.dx * m, road: b.road }; }
        const t = ((bx - ax) * b.dy - (by - ay) * b.dx) / k;
        return { x: ax + a.dx * t, y: ay + a.dy * t, road: b.road };
      });
      let bad = -1, worst = -0.01;
      for (let i = 0; i < L.length; i++) {
        const a = V[i], b = V[(i + 1) % L.length], f = (b.x - a.x) * L[i].dx + (b.y - a.y) * L[i].dy;
        if (f < worst) { worst = f; bad = i; }
      }
      if (bad < 0) return C.area(V) > 0 ? V : null;
      L.splice(bad, 1);
    }
    return null;
  };
})(typeof window !== 'undefined' ? window : globalThis);
