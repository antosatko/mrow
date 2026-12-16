// Runs the stages in order and measures the result against real cities.
(function (root) {
  'use strict';
  const C = root.City;

  C.DEFAULTS = {
    seed: 7, radius: 900, river: 55, riverOffset: 0.18, meander: 0.35, bridgeCost: 0.5, coast: 0, hills: 25, centreHill: 0,
    gates: 6, villages: 5, rings: 1, ringRadius: 0.4, ringComplete: 0.9, roadWander: 0.5, roadSmooth: 12,
    oldTown: 0.22, innerCity: 0.35, industry: 0.2, raggedEdge: 0.6, openEdge: 0.75, ribbon: 0.5,
    organicCore: 0.65, organicOuter: 0.3, followRoads: 0.6, planned: 0.25, radial: 0.2, contours: 0.4, districts: 14,
    blockCore: 48, blockInner: 80, blockSuburb: 85, blockIndustry: 150, blockVariety: 0.5, longBlocks: 2, crossings: 0.4, deadEnds: 0.25, quays: 1,
    mainWidth: 17, streetWidth: 8, parks: 0.06, density: 0.6, floors: 1, towers: 0, towerHeight: 70,
  };

  C.generate = function (params) {
    const P = { ...C.DEFAULTS, ...params }, times = {};
    let t = performance.now();
    const lap = k => { const n = performance.now(); times[k] = n - t; t = n; };
    const S = C.makeSite(P); lap('site');
    const main = C.makeMainRoads(S, P); lap('roads');

    const G = new C.Graph(), circle = [];
    for (let i = 0; i <= 96; i++) circle.push({ x: S.D * Math.cos(i % 96 / 96 * 2 * Math.PI), y: S.D * Math.sin(i % 96 / 96 * 2 * Math.PI) });
    const line = (pts, type, rank) => ({ pts, data: { type, rank } });
    const lines = [...main.lines.map(pts => line(pts, 'main', 5)), line(circle, 'bound', 0)];
    if (S.river) lines.push(line(S.river.a, 'bank', 1), line(S.river.b, 'bank', 1));
    if (S.coast) lines.push(line(S.coast.a, 'bank', 1));
    G.arrange(lines);
    for (const e of [...G.edges.values()]) {
      const a = G.nodes[e.a], b = G.nodes[e.b];
      if (Math.hypot(a.x + b.x, a.y + b.y) / 2 > S.D * 1.001) G.dropEdge(e.a, e.b);
    }
    G.prune();
    G.keepConnected(i => Math.hypot(G.nodes[i].x, G.nodes[i].y) > S.D * 0.99);
    G.buildFaces();
    // Main roads that fork and meet again at once become one road.
    for (let pass = 0; pass < 3; pass++) {
      let cut = false;
      G.faces.forEach((c, f) => {
        if (!c || C.area(G.poly(f)) > 1100) return;
        const es = c.map((n, i) => [n, c[(i + 1) % c.length]]);
        if (!es.every(([a, b]) => G.edge(a, b) && G.edge(a, b).type === 'main')) return;
        const [a, b] = es.sort((x, y) => C.dist(G.nodes[y[0]], G.nodes[y[1]]) - C.dist(G.nodes[x[0]], G.nodes[x[1]]))[0];
        G.dropEdge(a, b); cut = true;
      });
      if (!cut) break;
      G.prune(); G.buildFaces();
    }
    lap('graph');

    const D = C.makeDistricts(S, P, main, G); lap('districts');
    const info = C.cutStreets(S, P, G, D); lap('streets');
    C.finishStreets(S, P, G, info);
    for (const e of G.edges.values()) {
      const a = G.nodes[e.a], b = G.nodes[e.b];
      e.width = C.roadWidth(P, e);
      e.bridge = C.isRoad(e) && e.type !== 'quay' && S.sample(S.water, { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }) < S.bankGap * 0.8;
    }
    lap('finish');
    const { blocks, cbd } = C.makeBlocks(S, P, G, D, main); lap('buildings');
    const city = { P, S, G, D, main, blocks, cbd, times };
    city.metrics = C.measure(city); lap('metrics');
    return city;
  };

  // Figures from Boeing 2019, "Urban Spatial Order" (arXiv 1808.00600): grid
  // order, median street length (m), streets per junction, share of dead
  // ends, share of four-way junctions.
  C.REAL = {
    Chicago: [0.899, 105.3, 3.343, 0.074, 0.507], Manhattan: [0.669, 82.2, 3.508, 0.027, 0.572],
    Barcelona: [0.108, 78.1, 3.135, 0.078, 0.303], London: [0.015, 70.3, 2.561, 0.251, 0.07],
    Paris: [0.016, 71.5, 3.11, 0.05, 0.24], Prague: [0.049, 84.5, 2.807, 0.177, 0.171],
    Rome: [0.005, 73.7, 2.82, 0.161, 0.145], 'São Paulo': [0.002, 76, 2.936, 0.12, 0.176],
    Boston: [0.026, 77, 2.945, 0.135, 0.211], Charlotte: [0.002, 117.2, 2.546, 0.288, 0.139],
  };

  C.measure = function ({ G, D, blocks }) {
    const road = G.nodes.map((p, n) => [...p.adj].filter(m => C.isRoad(G.edge(n, m))));
    const bins = new Array(36).fill(0), lens = [];
    let n = 0, ends = 0, dead = 0, four = 0;
    G.nodes.forEach((p, i) => {
      const k = road[i].length;
      if (!k || k === 2 || D.urban(p) <= 0.04) return;
      n++; ends += k; if (k === 1) dead++; if (k === 4) four++;
      for (const m of road[i]) {
        let a = i, b = m, l = C.dist(p, G.nodes[m]);
        for (let g = 0; road[b].length === 2 && g < 500; g++) { const x = road[b][0] === a ? road[b][1] : road[b][0]; a = b; b = x; l += C.dist(G.nodes[a], G.nodes[b]); }
        const q = G.nodes[b];
        if (b !== i) bins[Math.floor((Math.atan2(q.y - p.y, q.x - p.x) / (2 * Math.PI) + 1) * 36 + 0.5) % 36]++;
        if (b >= i) lens.push(l);
      }
    });
    const sum = bins.reduce((a, b) => a + b, 0) || 1, share = bins.map(b => b / sum);
    const H = -share.reduce((s, b) => s + (b ? b * Math.log(b) : 0), 0), hg = Math.log(4), hm = Math.log(36);
    lens.sort((a, b) => a - b);
    const m = {
      order: 1 - ((H - hg) / (hm - hg)) ** 2, length: lens[lens.length >> 1] || 0, degree: ends / (n || 1), dead: dead / (n || 1), four: four / (n || 1),
      bins: share, km: lens.reduce((a, b) => a + b, 0) / 1000, junctions: n, blocks: blocks.length, buildings: blocks.reduce((s, b) => s + b.buildings.length, 0),
    };
    const v = [m.order, m.length, m.degree, m.dead, m.four], scale = [0.25, 18, 0.28, 0.08, 0.14];
    const off = x => Math.hypot(...x.map((y, i) => (y - v[i]) / scale[i]));
    m.like = Object.keys(C.REAL).sort((a, b) => off(C.REAL[a]) - off(C.REAL[b]))[0];
    return m;
  };
})(typeof window !== 'undefined' ? window : globalThis);
