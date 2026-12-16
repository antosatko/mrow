// Planar street graph: nodes, typed edges, and faces (the blocks between
// streets) kept in step as streets are cut through them.
(function (root) {
  'use strict';
  const C = root.City, K = 1048576;

  C.Graph = class {
    constructor() { this.nodes = []; this.edges = new Map(); this.faces = []; this.side = new Map(); this.bins = new Map(); }
    static key(a, b) { return a < b ? a * K + b : b * K + a; }
    edge(a, b) { return this.edges.get(C.Graph.key(a, b)); }
    addNode(p) { this.nodes.push({ x: p.x, y: p.y, adj: new Set() }); return this.nodes.length - 1; }
    addEdge(a, b, data) {
      if (a === b) return;
      const k = C.Graph.key(a, b), o = this.edges.get(k);
      if (o && o.rank >= data.rank) return;
      this.edges.set(k, { ...data, a, b });
      this.nodes[a].adj.add(b); this.nodes[b].adj.add(a);
    }
    dropEdge(a, b) { this.edges.delete(C.Graph.key(a, b)); this.nodes[a].adj.delete(b); this.nodes[b].adj.delete(a); }
    snapNode(p, eps) {
      const bx = Math.floor(p.x / 8), by = Math.floor(p.y / 8); let best = -1, d = eps;
      for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) for (const n of this.bins.get((bx + i) * 100003 + by + j) || []) {
        const e = C.dist(this.nodes[n], p); if (e < d) { d = e; best = n; }
      }
      if (best >= 0) return best;
      const n = this.addNode(p), k = bx * 100003 + by;
      if (!this.bins.has(k)) this.bins.set(k, []); this.bins.get(k).push(n);
      return n;
    }
    // Builds the arrangement of polylines [{pts, data}], splitting at crossings.
    arrange(lines) {
      let segs = [];
      for (const { pts, data } of lines) for (let i = 1; i < pts.length; i++) segs.push({ a: pts[i - 1], b: pts[i], data });
      for (let pass = 0; pass < 2; pass++) {
        const cuts = segs.map(() => [0, 1]);
        const bb = segs.map(s => [Math.min(s.a.x, s.b.x), Math.max(s.a.x, s.b.x), Math.min(s.a.y, s.b.y), Math.max(s.a.y, s.b.y)]);
        const ord = segs.map((_, i) => i).sort((i, j) => bb[i][0] - bb[j][0]);
        for (let u = 0; u < ord.length; u++) for (let v = u + 1; v < ord.length; v++) {
          const i = ord[u], j = ord[v];
          if (bb[j][0] > bb[i][1]) break;
          if (bb[i][2] > bb[j][3] || bb[j][2] > bb[i][3]) continue;
          const c = C.cross(segs[i].a, segs[i].b, segs[j].a, segs[j].b);
          if (c) { cuts[i].push(c[0]); cuts[j].push(c[1]); }
        }
        this.nodes = []; this.edges.clear(); this.bins.clear();
        segs.forEach((s, i) => {
          let prev = -1;
          for (const t of cuts[i].sort((x, y) => x - y)) {
            const n = this.snapNode({ x: s.a.x + (s.b.x - s.a.x) * t, y: s.a.y + (s.b.y - s.a.y) * t }, 3);
            if (prev >= 0) this.addEdge(prev, n, s.data);
            prev = n;
          }
        });
        segs = [...this.edges.values()].map(e => ({ a: this.nodes[e.a], b: this.nodes[e.b], data: { type: e.type, rank: e.rank } }));
      }
    }
    prune(keep) {
      const q = this.nodes.map((_, i) => i);
      while (q.length) { const n = q.pop(), A = this.nodes[n].adj; if (A.size === 1) { const [m] = A; if (keep && keep(this.edge(n, m), n)) continue; this.dropEdge(n, m); q.push(m); } }
    }
    // Keeps only what is connected to a node matching `pred`.
    keepConnected(pred) {
      const seen = new Uint8Array(this.nodes.length), st = [];
      this.nodes.forEach((n, i) => { if (n.adj.size && pred(i)) { seen[i] = 1; st.push(i); } });
      while (st.length) for (const m of this.nodes[st.pop()].adj) if (!seen[m]) { seen[m] = 1; st.push(m); }
      for (const e of [...this.edges.values()]) if (!seen[e.a]) this.dropEdge(e.a, e.b);
    }
    buildFaces() {
      this.faces = []; this.side.clear();
      const next = new Map();
      this.nodes.forEach((n, i) => {
        const A = [...n.adj].map(m => [Math.atan2(this.nodes[m].y - n.y, this.nodes[m].x - n.x), m]).sort((a, b) => a[0] - b[0]);
        // Arriving from A[k], leave by the neighbour just before it in angle.
        A.forEach(([, m], k) => next.set(m * K + i, A[(k + A.length - 1) % A.length][1]));
      });
      for (const e of this.edges.values()) for (const [a, b] of [[e.a, e.b], [e.b, e.a]]) {
        if (this.side.has(a * K + b)) continue;
        const cyc = []; let u = a, v = b; const id = this.faces.length;
        do { cyc.push(u); this.side.set(u * K + v, id); const w = next.get(u * K + v); u = v; v = w; } while (u !== a || v !== b);
        this.faces.push(cyc);
      }
      for (let i = 0; i < this.faces.length; i++) if (C.area(this.poly(i)) <= 1) this.faces[i] = null;
    }
    poly(f) { return this.faces[f].map(n => this.nodes[n]); }
    sideOf(a, b) { const f = this.side.get(a * K + b); return f !== undefined && this.faces[f] ? f : -1; }
    insertOn(a, b, p) {
      const e = this.edge(a, b), n = this.addNode(p), data = { ...e };
      this.dropEdge(a, b); this.addEdge(a, n, data); this.addEdge(n, b, data);
      for (const [u, v] of [[a, b], [b, a]]) {
        const f = this.side.get(u * K + v); this.side.delete(u * K + v);
        if (f === undefined) continue;
        this.side.set(u * K + n, f); this.side.set(n * K + v, f);
        const c = this.faces[f]; if (!c) continue;
        for (let i = 0; i < c.length; i++) if (c[i] === u && c[(i + 1) % c.length] === v) { c.splice(i + 1, 0, n); break; }
      }
      return n;
    }
    // Cuts face f along a path whose ends are already nodes of it.
    split(f, from, to, inner, data) {
      const c = this.faces[f], i = c.indexOf(from), j = c.indexOf(to);
      const mid = inner.map(p => this.addNode(p)), path = [from, ...mid, to];
      for (let k = 1; k < path.length; k++) this.addEdge(path[k - 1], path[k], data);
      const arc = (x, y) => { const o = []; for (let k = x; k !== y; k = (k + 1) % c.length) o.push(c[k]); return o; };
      const A = [...arc(i, j), to, ...mid.slice().reverse()], B = [...arc(j, i), from, ...mid], g = this.faces.length;
      this.faces[f] = A; this.faces.push(B);
      for (const [cy, id] of [[A, f], [B, g]]) cy.forEach((n, k) => this.side.set(n * K + cy[(k + 1) % cy.length], id));
      return g;
    }
  };
})(typeof window !== 'undefined' ? window : globalThis);
