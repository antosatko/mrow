// WebGL view of a city: orbit from above, or drive through at street level.
(function (root) {
  'use strict';
  const C = root.City;
  const VS = `#version 300 es
  layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec3 c; layout(location=3) in vec2 t;
  uniform mat4 m; uniform vec3 eye; out vec3 N, K; out vec2 T; out float D;
  void main(){ N=n; K=c; T=t; D=distance(p,eye); gl_Position=m*vec4(p,1.); }`;
  const FS = `#version 300 es
  precision highp float; in vec3 N, K; in vec2 T; in float D; uniform sampler2D tex; uniform int mode; uniform float fog; out vec4 o;
  void main(){
    vec3 n=normalize(N), sun=normalize(vec3(-.55,.75,-.48)); vec3 c=K;
    if(mode==1) c=texture(tex,T).rgb;
    if(mode==0 && T.x>=0.){ // windows on walls: metres along, metres up
      vec2 f=fract(vec2(T.x/2.9,T.y/3.2)); float w=step(.28,f.x)*step(f.x,.72)*step(.3,f.y)*step(f.y,.82);
      c=mix(c,vec3(.25,.31,.38),w*.75*(1.-smoothstep(250.,700.,D))+.18*smoothstep(250.,700.,D)); c*=mix(.72,1.,smoothstep(0.,7.,T.y)); }
    float l=mode==1 ? .62+.55*max(dot(n,sun),0.) : .58+.55*max(dot(n,sun),0.)+.1*n.y;
    if(mode==2) l=1.;
    vec3 sky=vec3(.78,.85,.9); o=vec4(mix(c*l*vec3(1.03,1.,.95),sky,1.-exp(-D*fog)),1.); }`;

  const mul = (a, b) => { const o = new Float32Array(16); for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) for (let k = 0; k < 4; k++) o[i * 4 + j] += b[i * 4 + k] * a[k * 4 + j]; return o; };
  const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], nrm = a => { const l = Math.hypot(...a) || 1; return a.map(x => x / l); };
  const crs = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const look = (e, t) => { const z = nrm(sub(e, t)), x = nrm(crs([0, 1, 0], z)), y = crs(z, x); return new Float32Array([x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, e), -dot(y, e), -dot(z, e), 1]); };
  const persp = (f, a, n, r) => { const t = 1 / Math.tan(f / 2); return new Float32Array([t / a, 0, 0, 0, 0, t, 0, 0, 0, 0, (r + n) / (n - r), -1, 0, 0, 2 * r * n / (n - r), 0]); };
  const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);

  // World axes: map x, height, map y.
  C.View3D = class {
    constructor(canvas) {
      this.canvas = canvas; const gl = this.gl = canvas.getContext('webgl2', { antialias: true });
      if (!gl) return;
      const sh = (t, s) => { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(x)); return x; };
      const p = this.prog = gl.createProgram(); gl.attachShader(p, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(p, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(p);
      this.u = Object.fromEntries(['m', 'eye', 'tex', 'mode', 'fog'].map(k => [k, gl.getUniformLocation(p, k)]));
      this.yaw = 0.7; this.pitch = 0.6; this.zoom = 1500; this.at = [0, 0]; this.drive = null; this.tex = gl.createTexture();
      this.meshes = {};
    }
    upload(name, data, index) {
      const gl = this.gl, o = this.meshes[name] || (this.meshes[name] = { vao: gl.createVertexArray(), vb: gl.createBuffer(), ib: gl.createBuffer() });
      gl.bindVertexArray(o.vao); gl.bindBuffer(gl.ARRAY_BUFFER, o.vb); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      [[3, 0], [3, 12], [3, 24], [2, 36]].forEach(([n, at], i) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, 44, at); });
      o.n = data.length / 11; o.indexed = !!index;
      if (index) { gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, o.ib); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW); o.n = index.length; }
    }
    ground(p) {
      for (const [a, b, w, ya, yb] of this.decks) {
        const l = C.dist(a, b), t = ((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / (l * l);
        if (t > -0.02 && t < 1.02 && C.segDist(p, a, b) < w / 2) return ya + (yb - ya) * C.clamp(t, 0, 1);
      }
      return C.heightAt(this.city.S, p);
    }
    setCity(city) {
      this.city = city; const gl = this.gl; if (!gl) return;
      const { S, G, blocks } = city, { N, cell, D } = S, v = [];
      // Ground: the map picture draped over the height grid.
      const g = new Float32Array(N * N * 11), ix = new Uint32Array((N - 1) * (N - 1) * 6); let q = 0;
      for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
        const k = j * N + i, n = nrm([-S.gx[k], 1, -S.gy[k]]), wet = S.water[k] < 12;
        g.set([(i + 0.5) * cell - D, S.height[k], (j + 0.5) * cell - D, ...(wet ? [0, 1, 0] : n), 1, 1, 1, (i + 0.5) / N, (j + 0.5) / N], k * 11);
        if (i < N - 1 && j < N - 1) { ix.set([k, k + N, k + 1, k + 1, k + N, k + N + 1], q); q += 6; }
      }
      this.upload('ground', g, ix);
      const c = this.paint || (this.paint = document.createElement('canvas')), px = Math.min(4096, gl.getParameter(gl.MAX_TEXTURE_SIZE));
      c.width = c.height = px; const ctx = c.getContext('2d'); ctx.setTransform(px / (2 * D), 0, 0, px / (2 * D), px / 2, px / 2);
      C.drawMap(ctx, city, { ground: true, buildings: true });
      gl.bindTexture(gl.TEXTURE_2D, this.tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, gl.RGB, gl.UNSIGNED_BYTE, c); gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      const an = gl.getExtension('EXT_texture_filter_anisotropic'); if (an) gl.texParameterf(gl.TEXTURE_2D, an.TEXTURE_MAX_ANISOTROPY_EXT, 8);

      const tri = (a, b, c, col, uv) => { const n = nrm(crs(sub(b, a), sub(c, a))); [a, b, c].forEach((p, i) => v.push(...p, ...n, ...col, ...(uv ? uv[i] : [-1, -1]))); };
      const quad = (a, b, c, d, col, uv) => { tri(a, b, c, col, uv && [uv[0], uv[1], uv[2]]); tri(a, c, d, col, uv && [uv[0], uv[2], uv[3]]); };
      const WALL = { core: ['#e2cfae', '#d8b98f', '#e8dcc4', '#cfa98a', '#dcd3c0'], inner: ['#d9ccb6', '#cdbfa9', '#e0d8c8', '#c4a78f'], suburb: ['#ebe4d6', '#dccfb9', '#e6d8bd'], industry: ['#b9bcbd', '#c8c1b3'], tower: ['#aebac6', '#c2c9cf', '#94a3b1'], church: ['#d8cfbd'] };
      for (const b of blocks) for (const p of b.buildings) {
        const base = Math.min(...p.map(x => C.heightAt(S, x))) - 1, top = Math.max(...p.map(x => C.heightAt(S, x))) + p.h;
        const col = rgb(C.pick(WALL[p.style], p)), roof = rgb(C.pick(C.ROOF[p.style], p)), L = p.map(x => [x.x, base, x.y]), H = p.map(x => [x.x, top, x.y]);
        for (let i = 0; i < 4; i++) { const j = (i + 1) % 4, w = C.dist(p[i], p[j]), h = top - base; quad(L[i], H[i], H[j], L[j], col, p.style === 'church' ? null : [[0, 0], [0, h], [w, h], [w, 0]]); }
        if (!p.roof) { quad(H[0], H[3], H[2], H[1], roof.map(x => x * 0.95)); continue; }
        const r = top + Math.min(p.w, p.d) * 0.42 * p.roof, mid = (a, b) => [(a[0] + b[0]) / 2, r, (a[2] + b[2]) / 2];
        if (p.roof > 2) { const t = mid(H[0], H[2]); for (let i = 0; i < 4; i++) tri(H[i], t, H[(i + 1) % 4], roof); continue; } // spire
        const [A, B, c0, D0] = p.w >= p.d ? [0, 1, 2, 3] : [1, 2, 3, 0], m = mid(H[B], H[c0]), n = mid(H[D0], H[A]);
        quad(H[A], n, m, H[B], roof); quad(H[c0], m, n, H[D0], roof); tri(H[B], m, H[c0], col); tri(H[D0], n, H[A], col);
      }
      for (const b of blocks) for (const t of b.trees) {
        const y = C.heightAt(S, t), r = t.r, h = r * 2.6, col = C.pick([[0.36, 0.5, 0.27], [0.42, 0.55, 0.3], [0.31, 0.46, 0.26]], [t]), ring = [0, 1, 2, 3, 4].map(i => [t.x + r * Math.cos(i * 1.2566), y + h * 0.5, t.y + r * Math.sin(i * 1.2566)]);
        for (let i = 0; i < 5; i++) { const a = ring[i], c = ring[(i + 1) % 5]; tri(a, [t.x, y + h, t.y], c, col); tri(c, [t.x, y + 0.6, t.y], a, col.map(x => x * 0.8)); }
      }
      this.decks = [];
      const deckY = p => Math.max(C.heightAt(S, p), 2.4) + 0.15;
      const spans = [...G.edges.values()].filter(e => e.bridge);
      for (const e of spans) {
        const a = G.nodes[e.a], b = G.nodes[e.b], l = C.dist(a, b), nx = -(b.y - a.y) / l, ny = (b.x - a.x) / l, w = e.width / 2 + 2, ya = deckY(a), yb = deckY(b);
        this.decks.push([a, b, 2 * w, ya, yb]);
        const at = (p, s, y) => [p.x + nx * s, y, p.y + ny * s], grey = [0.43, 0.44, 0.46], stone = [0.72, 0.69, 0.63];
        quad(at(a, -w, ya), at(a, w, ya), at(b, w, yb), at(b, -w, yb), grey);
        // Railings only over the water, so they leave the riverside streets open.
        const n = Math.ceil(l / 4), mix = t => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
        for (let i = 0; i < n; i++) for (const s of [-w, w]) {
          const t = i / n, u = (i + 1) / n, p = mix(t), q = mix(u), y = ya + (yb - ya) * t, z = ya + (yb - ya) * u;
          const m = { x: (p.x + q.x) / 2 + nx * s, y: (p.y + q.y) / 2 + ny * s };
          const blocks = spans.some(o => o !== e && C.segDist(m, G.nodes[o.a], G.nodes[o.b]) < o.width / 2 + 1);
          if (!blocks && S.waterDist(m) < 1) quad(at(p, s, y - 1.4), at(p, s, y + 1), at(q, s, z + 1), at(q, s, z - 1.4), stone);
        }
      }
      this.upload('city', new Float32Array(v));
      // Water fills the site; beyond it lies open sea or plain land.
      const flat = (E, y, col) => [[-E, -E], [-E, E], [E, E], [-E, -E], [E, E], [E, -E]].flatMap(([x, z]) => [x, y, z, 0, 1, 0, ...col, -1, -1]), sea = [0.5, 0.68, 0.76];
      this.upload('water', new Float32Array([...flat(D, 0, sea), ...flat(6 * D, S.coast ? -0.5 : -1, S.coast ? sea : [0.76, 0.79, 0.62])]));
    }
    startDrive() {
      const { G } = this.city; let best = null, d = 1e9;
      for (const e of G.edges.values()) if (e.type === 'main' && !e.bridge) { const a = G.nodes[e.a], b = G.nodes[e.b], m = Math.abs(Math.hypot(a.x, a.y) - this.city.S.R * 0.45); if (m < d && C.dist(a, b) > 12) { d = m; best = [a, b]; } }
      if (!best) return;
      const [a, b] = Math.hypot(best[0].x, best[0].y) > Math.hypot(best[1].x, best[1].y) ? best : [best[1], best[0]];
      this.drive = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, h: Math.atan2(b.y - a.y, b.x - a.x), v: 0, z: null };
    }
    step(dt, keys) {
      const d = this.drive; if (!d) return;
      const on = (...k) => k.some(x => keys.has(x)) ? 1 : 0, gas = on('w', 'arrowup') - on('s', 'arrowdown'), turn = on('d', 'arrowright') - on('a', 'arrowleft');
      d.v += (gas * 45 - d.v) * Math.min(1, dt * 0.9); d.h += turn * dt * 1.5; d.x += Math.cos(d.h) * d.v * dt; d.y += Math.sin(d.h) * d.v * dt;
      const m = this.city.S.D * 0.97, r = Math.hypot(d.x, d.y); if (r > m) { d.x *= m / r; d.y *= m / r; }
      const z = this.ground(d); d.z = d.z === null ? z : d.z + (z - d.z) * Math.min(1, dt * 8);
    }
    draw() {
      const gl = this.gl; if (!gl || !this.city) return;
      const c = this.canvas, k = window.devicePixelRatio || 1, W = c.clientWidth * k | 0, H = c.clientHeight * k | 0; if (c.width !== W || c.height !== H) { c.width = W; c.height = H; }
      let eye, to;
      if (this.drive) { const d = this.drive, z = d.z === null ? this.ground(d) : d.z; eye = [d.x - Math.cos(d.h) * 6, z + 3.2, d.y - Math.sin(d.h) * 6]; to = [d.x + Math.cos(d.h) * 20, z + 2.6, d.y + Math.sin(d.h) * 20]; }
      else {
        const y = this.ground({ x: this.at[0], y: this.at[1] }), cp = Math.cos(this.pitch) * this.zoom; to = [this.at[0], y, this.at[1]];
        eye = [to[0] + Math.sin(this.yaw) * cp, y + Math.sin(this.pitch) * this.zoom, to[2] + Math.cos(this.yaw) * cp];
        eye[1] = Math.max(eye[1], this.ground({ x: eye[0], y: eye[2] }) + 2);
      }
      const near = this.drive ? 0.5 : Math.max(1, this.zoom / 200);
      gl.viewport(0, 0, W, H); gl.clearColor(0.78, 0.85, 0.9, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); gl.enable(gl.DEPTH_TEST); gl.useProgram(this.prog);
      gl.uniformMatrix4fv(this.u.m, false, mul(persp(this.drive ? 1.15 : 0.8, W / H, near, 12000), look(eye, to))); gl.uniform3fv(this.u.eye, eye); gl.uniform1f(this.u.fog, this.drive ? 0.0006 : 0.00009);
      gl.bindTexture(gl.TEXTURE_2D, this.tex);
      for (const [name, mode] of [['ground', 1], ['water', 2], ['city', 0]]) { const o = this.meshes[name]; gl.uniform1i(this.u.mode, mode); gl.bindVertexArray(o.vao); if (o.indexed) gl.drawElements(gl.TRIANGLES, o.n, gl.UNSIGNED_INT, 0); else gl.drawArrays(gl.TRIANGLES, 0, o.n); }
    }
  };
  // Height on the same triangles the ground mesh draws.
  C.heightAt = function (S, p) { return S.sample(S.height, p); };
})(typeof window !== 'undefined' ? window : globalThis);
