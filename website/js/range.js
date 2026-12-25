// The gun range: sockets that open sockets, as in the game, on a small flat
// firing range.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const TAU = Math.PI * 2, R = Math.random, DEPTH = 3;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  // speed, seconds between shots, scatter, pull of gravity, muzzle from the
  // pivot, pivot from the base (m), rounds per shot, blast.
  const GUNS = {
    "machine-gun": { name: "Machine gun", speed: 52, every: 0.1, spread: 0.02, drop: 3, muzzle: 1.25, pivot: [0, 0.32], wide: [2.6, 1.3], pellets: 1, size: 0.05, push: 2.4 },
    scattergun: { name: "Scattergun", speed: 44, every: 0.62, spread: 0.13, drop: 6, muzzle: 0.98, pivot: [0, 0.32], wide: [2.6, 1.3], pellets: 8, size: 0.05, push: 2.2 },
    cannon: { name: "Cannon", speed: 40, every: 1, spread: 0.004, drop: 5, muzzle: 1.95, pivot: [0.35, 0.22], wide: [5, 1.8], pellets: 1, size: 0.11, push: 7, blast: 2.3 },
    mortar: { name: "Mortar", speed: 17.5, every: 0.95, spread: 0.02, drop: 9.8, muzzle: 0.98, pivot: [-0.15, 0.14], wide: [2.6, 1.8], pellets: 1, size: 0.13, push: 6, blast: 2.9, lob: true },
  };
  const FITS = {
    Barrel: ["Splitter", "Rapid cycle", "Choke"],
    Round: ["Heavy rounds", "Giant rounds", "Ricochet", "Piercing", "Guided"],
    Trail: ["Incendiary", "Bomblets", "Static field"],
    Hit: ["Explosive", "Shrapnel", "Cluster", "Chain arc", "Shockwave", "Incendiary", "Delayed charge"],
    Blast: ["Shrapnel", "Cluster", "Chain arc", "Shockwave", "Incendiary", "Delayed charge"],
  };
  const OPENS = { Explosive: "Blast", Shrapnel: "Hit", Cluster: "Hit", Bomblets: "Hit", "Chain arc": "Hit", "Delayed charge": "Hit" };
  let gun = "machine-gun", build = [];
  const socket = (kind) => ({ kind, fit: "", below: null });
  const sockets = (kind) => ["Barrel", "Round", "Trail", "Hit", ...(GUNS[kind].blast ? ["Blast"] : [])].map(socket);

  // The tree of sockets

  const tree = $("#sockets");
  function branch(list, depth, path) {
    const ul = document.createElement("ul");
    list.forEach((s, i) => {
      const li = document.createElement("li"), label = document.createElement("label"), name = document.createElement("span"), select = document.createElement("select");
      name.textContent = s.kind === "Hit" || s.kind === "Blast" ? `On ${s.kind.toLowerCase()}` : s.kind;
      select.dataset.path = `${path}${i}`;
      select.append(new Option("Empty", ""), ...FITS[s.kind].map((u) => new Option(u, u)));
      select.value = s.fit;
      li.classList.toggle("fitted", !!s.fit);
      select.addEventListener("change", () => { fit(s, select.value, depth); Sound.play("clank"); draw(select.dataset.path); });
      label.append(name, select);
      li.append(label);
      if (s.below) li.append(branch([s.below], depth + 1, `${path}${i}.`));
      ul.append(li);
    });
    return ul;
  }
  function fit(s, upgrade, depth) {
    s.fit = upgrade;
    s.below = OPENS[upgrade] && depth < DEPTH ? socket(OPENS[upgrade]) : null;
  }
  function draw(focus) {
    tree.replaceChildren(branch(build, 1, ""));
    if (focus) tree.querySelector(`[data-path="${focus}"]`)?.focus();
  }
  function arm(name, empty) {
    gun = name;
    build = sockets(name);
    if (!empty) {
      const wanted = { "machine-gun": ["", "Ricochet", "", "Chain arc"], scattergun: ["", "", "", "Cluster"], cannon: ["Splitter", "", "Bomblets", "", "Shrapnel"], mortar: ["", "Giant rounds", "", "", "Cluster"] }[name];
      build.forEach((s, i) => wanted[i] && fit(s, wanted[i], 1));
    }
    image(name);
    draw();
  }
  function surprise() {
    const names = Object.keys(GUNS);
    gun = names[Math.floor(R() * names.length)];
    document.querySelector(`[name=gun][value=${gun}]`).checked = true;
    build = sockets(gun);
    const fill = (s, depth) => {
      const list = FITS[s.kind];
      fit(s, list[Math.floor(R() * list.length)], depth);
      if (s.below) fill(s.below, depth + 1);
    };
    build.forEach((s) => fill(s, 1));
    image(gun);
    draw();
    Sound.play("clank");
  }
  const fitted = (kind) => build.find((s) => s.kind === kind)?.fit;
  const steps = (kind) => build.filter((s) => s.kind === kind && s.fit);

  // The range, in metres; the ground is at 0 and up is positive.

  const canvas = $("#range-canvas"), g = canvas.getContext("2d");
  const pictures = {};
  function image(name) {
    if (!pictures[name]) { pictures[name] = new Image(); pictures[name].src = `img/side/${name}.webp`; }
    return pictures[name];
  }
  let W = 1, H = 1, M = 30, wide = 26, aim = 0.06, rounds = [], things = [], bits = [], arcs = [], fires = [], later = [], flash = 0, wait = 0, held = false, kick = 0, quiet = 0, jolt = 0;
  const HOME = 2.3, STAND = 1.25;
  function resize() {
    const box = canvas.getBoundingClientRect(), dots = Math.min(devicePixelRatio || 1, 1.5);
    W = canvas.width = Math.max(1, box.width * dots);
    H = canvas.height = Math.max(1, box.height * dots);
    wide = box.width < 640 ? 13 : 19;
    M = W / wide;
    stack();
  }
  function stack() {
    things = [];
    const put = (kind, x, y) => things.push({ kind, x, y, vx: 0, vy: 0, a: 0, w: 0, r: kind === "crate" ? 0.24 : 0.46, still: true, hp: kind === "crate" ? 3 : 4, hot: 0 });
    const mid = wide * 0.72;
    for (let row = 0; row < 3; row++) for (let i = 0; i < 3 - row; i++) put(row === 1 ? "crate" : "barrel", mid + (i - (2 - row) / 2) * 1.12, [0.46, 1.15, 1.84][row]);
    if (wide > 15) {
      for (let i = 0; i < 3; i++) put("barrel", wide * 0.5 + i * 0.96, 0.46);
      put("crate", wide * 0.5 + 0.48, 1.15);
      put("crate", wide * 0.93, 0.24);
      put("crate", wide * 0.93, 0.7);
      put("barrel", wide * 0.93, 1.38);
    }
  }
  const pivot = () => [HOME + GUNS[gun].pivot[0], STAND + GUNS[gun].pivot[1]];
  const angle = () => (GUNS[gun].lob ? Math.min(1.25, Math.max(0.5, aim + 0.62)) : aim);

  function wake(t, vx, vy) {
    t.still = false;
    t.vx += vx;
    t.vy += vy;
    t.w += (R() - 0.5) * 7 - vx * 0.3;
    // What stood on it comes down too.
    for (const o of things) if (o.still && o.y > t.y + 0.3 && Math.abs(o.x - t.x) < 1.1) { o.still = false; o.w = (R() - 0.5) * 2; }
  }
  function hurt(t, amount) {
    t.hp -= amount;
    if (t.hp > 0 || t.gone) return;
    t.gone = true;
    if (t.kind === "barrel") later.push({ in: 0.06, run: () => blast(t.x, t.y, 2.2, []) });
    else for (let i = 0; i < 7; i++) bit(t.x, t.y, 5, "#a5773f", 0.13, 1.1, 9);
  }
  function bit(x, y, speed, colour, size, life, drop = 0) {
    if (bits.length > 420) return;
    const a = R() * TAU, v = speed * (0.3 + R() * 0.7);
    bits.push({ x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v + 1, colour, size, life, left: life, drop });
  }
  function round(x, y, a, speed, o) {
    if (rounds.length > 260) return;
    rounds.push({ x, y, vx: Math.cos(a) * speed, vy: Math.sin(a) * speed, drop: 9.8, size: 0.05, push: 1.6, harm: 1, hit: [], blast: 0, blasts: [], bounce: 0, pierce: 0, trail: "", trailBelow: [], age: 0, shed: 0, past: new Set(), ...o });
  }
  function blast(x, y, r, then) {
    bits.push({ x, y, vx: 0, vy: 0, ring: r, colour: "#ffd27a", size: r, life: 0.34, left: 0.34, drop: 0 });
    for (let i = 0; i < 6 + r * 4; i++) bit(x, y, r * 4, R() < 0.5 ? "#ffb347" : "#ff6a3c", 0.12 + R() * 0.16, 0.5);
    for (let i = 0; i < 4; i++) bit(x, y, r, "#3a2c26", 0.4, 1.1, -1.5);
    for (const t of things) {
      const dx = t.x - x, dy = t.y - y, d = Math.hypot(dx, dy);
      if (d < r + t.r) { const f = (1 - d / (r + t.r)) * 11 + 2; wake(t, (dx / (d || 1)) * f, (dy / (d || 1)) * f + 3); hurt(t, 3 * (1 - d / (r + t.r)) + 0.5); }
    }
    jolt = Math.min(1, jolt + r * 0.14);
    Sound.play("boom", r / 2.2);
    run(then, x, y);
  }
  // Runs what is fitted where something lands or bursts.
  function run(list, x, y) {
    for (const s of list) {
      const then = s.below?.fit ? [s.below] : [];
      if (s.fit === "Explosive") blast(x, y, 1.6, then);
      else if (s.fit === "Shrapnel") for (let i = 0; i < 8; i++) round(x, y + 0.1, R() * Math.PI, 17, { size: 0.035, hit: then, push: 1.2, harm: 0.6, colour: "#ffe3a0" });
      else if (s.fit === "Cluster") for (let i = 0; i < 4; i++) round(x, y + 0.15, 0.7 + R() * 1.7, 8, { size: 0.08, blast: 0.9, blasts: then, colour: "#ff9d5c" });
      else if (s.fit === "Chain arc") {
        let from = [x, y];
        const near = things.filter((t) => !t.gone && Math.hypot(t.x - x, t.y - y) < 5).sort((a, b) => Math.hypot(a.x - x, a.y - y) - Math.hypot(b.x - x, b.y - y)).slice(0, 3);
        for (const t of near) { arcs.push({ from, to: [t.x, t.y], left: 0.18 }); from = [t.x, t.y]; wake(t, (R() - 0.5) * 3, 2.5); hurt(t, 1); run(then, t.x, t.y + 0.3); }
        if (near.length) Sound.play("zap");
      } else if (s.fit === "Shockwave") {
        bits.push({ x, y, ring: 4, colour: "#d9f1ff", size: 4, life: 0.4, left: 0.4, vx: 0, vy: 0, drop: 0 });
        for (const t of things) { const dx = t.x - x, d = Math.hypot(dx, t.y - y); if (d < 4) wake(t, Math.sign(dx || 1) * (5 - d) * 1.6, 7 - d); }
      } else if (s.fit === "Incendiary") burn(x, y);
      else if (s.fit === "Delayed charge") later.push({ in: 0.8, x, y, run: () => blast(x, y, 1.9, then) });
    }
  }
  const burn = (x, y) => fires.length < 40 && fires.push({ x, y: Math.max(0.05, y - 0.3), left: 3 });

  function fire() {
    const spec = GUNS[gun], barrel = fitted("Barrel"), kind = fitted("Round"), trail = build.find((s) => s.kind === "Trail");
    const [px, py] = pivot(), a = angle(), x = px + Math.cos(a) * spec.muzzle, y = py + Math.sin(a) * spec.muzzle;
    const count = spec.pellets * (barrel === "Splitter" ? 3 : 1), fan = barrel === "Splitter" ? 0.09 : 0;
    const heavy = kind === "Heavy rounds", giant = kind === "Giant rounds", weak = barrel === "Splitter" ? 0.6 : 1;
    for (let i = 0; i < count; i++) {
      const spread = spec.spread * (barrel === "Choke" ? 0.35 : 1);
      const turn = fan ? ((i % 3) - 1) * fan : 0;
      round(x, y, a + turn + (R() - 0.5) * 2 * spread, spec.speed * (heavy ? 0.85 : 1) * (0.96 + R() * 0.08), {
        size: spec.size * (giant ? 2.6 : heavy ? 1.4 : 1), push: spec.push * (giant ? 2.2 : heavy ? 1.7 : 1) * weak, harm: (spec.blast ? 3 : 1) * (giant || heavy ? 1.6 : 1) * weak,
        drop: spec.drop, hit: steps("Hit"), blast: (spec.blast || 0) * (giant ? 1.35 : 1) * (weak < 1 ? 0.75 : 1), blasts: steps("Blast"),
        bounce: kind === "Ricochet" ? 3 : 0, pierce: kind === "Piercing" ? 3 : 0, guided: kind === "Guided", trail: trail.fit, trailBelow: trail.below?.fit ? [trail.below] : [],
      });
    }
    flash = 0.06;
    kick = 1;
    wait = spec.every * (barrel === "Rapid cycle" ? 0.6 : 1);
    for (let i = 0; i < 5; i++) bit(x, y, 4, "#ffe0a0", 0.07, 0.16);
    Sound.play("shot", gun);
  }

  function update(dt) {
    wait -= dt;
    flash -= dt;
    kick *= Math.exp(-dt * 13);
    jolt *= Math.exp(-dt * 6);
    if (held && wait <= 0) fire();
    for (const l of [...later]) if ((l.in -= dt) <= 0) { later.splice(later.indexOf(l), 1); l.run(); }
    const landing = [];
    for (const r of rounds) {
      r.age += dt;
      r.vy -= r.drop * dt;
      if (r.guided && r.age > 0.05) {
        const goal = things.filter((t) => !t.gone && t.x > r.x).sort((a, b) => Math.abs(a.y - r.y) + a.x - Math.abs(b.y - r.y) - b.x)[0];
        if (goal) { const v = Math.hypot(r.vx, r.vy), want = Math.atan2(goal.y - r.y, goal.x - r.x), is = Math.atan2(r.vy, r.vx), a = is + Math.max(-4 * dt, Math.min(4 * dt, want - is)); r.vx = Math.cos(a) * v; r.vy = Math.sin(a) * v; }
      }
      const parts = Math.max(1, Math.ceil((Math.hypot(r.vx, r.vy) * dt) / 0.3));
      for (let i = 0; i < parts && !r.gone; i++) {
        r.x += (r.vx * dt) / parts;
        r.y += (r.vy * dt) / parts;
        const t = things.find((o) => !o.gone && !r.past.has(o) && Math.hypot(o.x - r.x, o.y - r.y) < Math.max(o.r, 0.4) + r.size);
        if (t) {
          r.past.add(t);
          const v = Math.hypot(r.vx, r.vy) || 1;
          wake(t, (r.vx / v) * r.push, (r.vy / v) * r.push + r.push * 0.3);
          hurt(t, r.harm);
          for (let k = 0; k < 3; k++) bit(r.x, r.y, 5, "#ffd9a0", 0.05, 0.25, 9);
          landing.push(r.hit, r.x, r.y);
          if (r.pierce-- > 0) continue;
          if (r.bounce-- > 0) { r.vx *= -0.6; r.vy = Math.abs(r.vy) * 0.5 + 4 * R(); r.past.clear(); r.past.add(t); continue; }
          r.gone = true;
        } else if (r.y < 0) {
          r.y = 0.02;
          landing.push(r.hit, r.x, 0.05);
          if (r.bounce-- > 0) { r.vy = Math.abs(r.vy) * 0.75; continue; }
          for (let k = 0; k < 3; k++) bit(r.x, 0.05, 3, "#4b3428", 0.08, 0.4, 9);
          r.gone = true;
        }
      }
      if (r.gone && r.blast) blast(r.x, r.y, r.blast, r.blasts);
      if (r.x > wide + 2 || r.x < -2 || r.age > 5) r.gone = true;
      if (r.trail && (r.shed += dt) > 0.085) {
        r.shed = 0;
        if (r.trail === "Incendiary") { bit(r.x, r.y, 0.8, "#ff8a3c", 0.09, 0.7, 4); if (R() < 0.12) burn(r.x, 0.3); }
        if (r.trail === "Bomblets" && R() < 0.6) round(r.x, r.y, -1.3, 3, { size: 0.07, blast: 0.8, blasts: r.trailBelow, colour: "#ff9d5c" });
        if (r.trail === "Static field") { const t = things.find((o) => !o.gone && Math.hypot(o.x - r.x, o.y - r.y) < 2.4); if (t) { arcs.push({ from: [r.x, r.y], to: [t.x, t.y], left: 0.12 }); wake(t, 0.5, 1); hurt(t, 0.4); Sound.play("zap"); } }
      }
    }
    // Late, so that what these throw does not grow the list being walked.
    for (let i = 0; i < landing.length; i += 3) run(landing[i], landing[i + 1], landing[i + 2]);
    rounds = rounds.filter((r) => !r.gone);
    for (const t of things) {
      if (t.still || t.gone) continue;
      t.vy -= 9.8 * dt;
      t.x += t.vx * dt;
      t.y += t.vy * dt;
      t.a += t.w * dt;
      if (t.y < t.r) { t.y = t.r; if (t.vy < -2) Sound.play("clank"); t.vy = Math.abs(t.vy) > 1.4 ? -t.vy * 0.36 : 0; t.vx *= 0.82; t.w = -t.vx / t.r; }
      if (t.x < 5) { t.x = 5; t.vx = Math.abs(t.vx) * 0.5; }
    }
    things = things.filter((t) => !t.gone && t.x < wide + 1.5);
    for (const f of fires) { f.left -= dt; if (R() < dt * 16) bit(f.x + (R() - 0.5) * 0.5, f.y, 0.7, R() < 0.5 ? "#ff9a3c" : "#ffd36b", 0.12, 0.6, -3); for (const t of things) if (Math.hypot(t.x - f.x, t.y - f.y) < 0.9) hurt(t, dt * 1.4); }
    fires = fires.filter((f) => f.left > 0);
    for (const b of bits) { b.left -= dt; b.vy -= b.drop * dt; b.x += b.vx * dt; b.y += b.vy * dt; if (b.y < 0 && b.drop > 0) { b.y = 0; b.vx *= 0.5; b.vy = 0; } }
    bits = bits.filter((b) => b.left > 0);
    for (const a of arcs) a.left -= dt;
    arcs = arcs.filter((a) => a.left > 0);
    quiet = things.length < (wide > 15 ? 4 : 2) && !rounds.length && !later.length ? quiet + dt : 0;
    if (quiet > 1.2) stack();
  }

  function paint() {
    const base = H * 0.86, X = (x) => x * M, Y = (y) => base - y * M;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, W, H);
    if (!calm.matches && jolt > 0.02) g.translate((R() - 0.5) * jolt * 14, (R() - 0.5) * jolt * 14);
    g.fillStyle = "#3b1a12";
    g.fillRect(-20, base, W + 40, H);
    g.fillStyle = "#c9743f";
    g.fillRect(-20, base, W + 40, Math.max(2, 0.07 * M));
    // Its stand, and the gun, whose picture is of it lying level.
    g.fillStyle = "#26110c";
    g.fillRect(X(HOME - 0.75), Y(STAND), 1.5 * M, STAND * M);
    const spec = GUNS[gun], [w, h] = spec.wide, p = image(gun), a = angle(), [px, py] = pivot();
    if (p.complete && p.naturalWidth) {
      g.save();
      g.translate(X(px), Y(py));
      g.rotate(-(spec.lob ? a - 0.84 : a) * (spec.lob ? 1 : 0.9));
      g.drawImage(p, (-w / 2 - spec.pivot[0] - kick * 0.12) * M, (-h + 0.1 + spec.pivot[1]) * M, w * M, h * M);
      g.restore();
    }
    // Where it points.
    if (!held) {
      g.fillStyle = "rgba(255,241,201,.55)";
      let x = px + Math.cos(a) * spec.muzzle, y = py + Math.sin(a) * spec.muzzle, vy = Math.sin(a) * spec.speed;
      for (let i = 0; i < 60 && y > 0; i++) {
        const dt = 0.9 / spec.speed;
        x += Math.cos(a) * spec.speed * dt; vy -= spec.drop * dt; y += vy * dt;
        if (i % 2) g.fillRect(X(x), Y(y), 0.07 * M, 0.07 * M);
      }
    }
    for (const t of things) {
      const s = image(t.kind), [tw, th] = t.kind === "crate" ? [1.6, 1.3] : [1, 1.1];
      if (!s.complete || !s.naturalWidth) continue;
      g.save();
      g.translate(X(t.x), Y(t.y));
      g.rotate(-t.a);
      g.drawImage(s, (-tw / 2) * M, (t.r + 0.1 - th) * M, tw * M, th * M);
      g.restore();
    }
    for (const l of later) if (l.x) { g.fillStyle = Math.sin(l.in * 50) > 0 ? "#ff5038" : "#5a1a10"; g.beginPath(); g.arc(X(l.x), Y(l.y), 0.12 * M, 0, TAU); g.fill(); }
    for (const b of bits) {
      const t = b.left / b.life;
      g.globalAlpha = t;
      if (b.ring) {
        g.strokeStyle = b.colour;
        g.lineWidth = 0.35 * M * t;
        g.beginPath();
        g.arc(X(b.x), Y(b.y), b.ring * M * (1 - t * t), 0, TAU);
        g.stroke();
      } else {
        g.fillStyle = b.colour;
        g.beginPath();
        g.arc(X(b.x), Y(b.y), b.size * M * (0.5 + 0.5 * t), 0, TAU);
        g.fill();
      }
    }
    g.globalAlpha = 1;
    g.lineCap = "round";
    for (const r of rounds) {
      g.strokeStyle = r.colour || "#fff1c9";
      g.lineWidth = r.size * 2 * M;
      g.beginPath();
      g.moveTo(X(r.x), Y(r.y));
      g.lineTo(X(r.x - r.vx * 0.013), Y(r.y - r.vy * 0.013));
      g.stroke();
    }
    g.strokeStyle = "#c6f1ff";
    for (const c of arcs) {
      g.lineWidth = 0.06 * M;
      g.beginPath();
      g.moveTo(X(c.from[0]), Y(c.from[1]));
      for (let i = 1; i < 6; i++) g.lineTo(X(c.from[0] + ((c.to[0] - c.from[0]) * i) / 6 + (R() - 0.5) * 0.5), Y(c.from[1] + ((c.to[1] - c.from[1]) * i) / 6 + (R() - 0.5) * 0.5));
      g.lineTo(X(c.to[0]), Y(c.to[1]));
      g.stroke();
    }
    if (flash > 0) { g.fillStyle = "rgba(255,230,160,.9)"; g.beginPath(); g.arc(X(px + Math.cos(a) * (spec.muzzle + 0.15)), Y(py + Math.sin(a) * (spec.muzzle + 0.15)), 0.28 * M, 0, TAU); g.fill(); }
  }

  // Hands

  const button = $("#fire");
  function point(e) {
    const box = canvas.getBoundingClientRect(), [px, py] = pivot(), k = wide / box.width;
    const x = (e.clientX - box.left) * k - px, y = (box.height * 0.86 - (e.clientY - box.top)) * k - py;
    aim = Math.max(-0.3, Math.min(1.1, Math.atan2(y, Math.max(0.8, x))));
  }
  const trigger = (value) => { held = value; button.classList.toggle("down", value); };
  canvas.addEventListener("pointermove", point);
  canvas.addEventListener("pointerdown", (e) => { if (e.button) return; point(e); trigger(true); canvas.setPointerCapture(e.pointerId); });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => trigger(false));
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowUp: 0.04, ArrowDown: -0.04 }[e.key];
    if (by) { e.preventDefault(); aim = Math.max(-0.3, Math.min(1.1, aim + by)); }
    if (e.key === " ") { e.preventDefault(); trigger(true); }
  });
  canvas.addEventListener("keyup", (e) => e.key === " " && trigger(false));
  button.addEventListener("pointerdown", () => trigger(true));
  for (const end of ["pointerup", "pointerleave", "pointercancel", "blur", "keyup"]) button.addEventListener(end, () => trigger(false));
  button.addEventListener("keydown", (e) => { if (e.key === " " || e.key === "Enter") { e.preventDefault(); trigger(true); } });
  button.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener("blur", () => trigger(false));
  for (const radio of document.querySelectorAll("[name=gun]")) radio.addEventListener("change", () => { arm(radio.value); Sound.play("clank"); });
  $("#surprise").addEventListener("click", surprise);
  $("#strip").addEventListener("click", () => { arm(gun, true); Sound.play("clank"); });

  let near = false, before = 0;
  function frame(now) {
    if (!near) { trigger(false); return; }
    requestAnimationFrame(frame);
    const dt = Math.min(0.033, (now - before) / 1000 || 0);
    before = now;
    update(dt);
    paint();
  }
  new IntersectionObserver(([e]) => {
    if (e.isIntersecting === near) return;
    near = e.isIntersecting;
    if (near) { image("crate"); image("barrel"); image(gun); before = performance.now(); requestAnimationFrame(frame); }
  }, { rootMargin: "150px" }).observe(canvas);
  new ResizeObserver(resize).observe(canvas);
  arm(gun);
})();
