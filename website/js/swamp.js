// The swamp: an hour to choose, fireflies that keep away from your light, four
// hook turrets that do not, and who comes when they have you.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const section = $("#swamp"), stage = $("#swamp-stage"), canvas = $("#swamp-canvas"), g = canvas.getContext("2d");
  const hourBox = $("#hour"), say = $("#say"), step = $("#stop"), turrets = [...document.querySelectorAll("#swamp-stage .turret")];
  const TAU = Math.PI * 2, R = Math.random, clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  // Where the turrets and the wreck stand in the picture, as shares of it.
  const SPOTS = [[0.1097, 0.6075], [0.9267, 0.6162], [0.2229, 0.5844], [0.7634, 0.5821]], WRECK = [0.55, 0.57];
  let W = 1, H = 1, dots = 1, box = { x: 0, y: 0, w: 1, h: 1 }, night = 0, near = false, act = "free", since = 0, ghost = 0;
  let pointer = null, lamp = { x: 0, y: 0, vx: 0, vy: 0 }, dwell = 0, hooks = [], creak = 0;
  const flies = Array.from({ length: 84 }, () => ({ x: R(), y: 0.3 + R() * 0.55, vx: 0, vy: 0, p: R() * TAU, s: 0.5 + R(), z: 0.5 + R() * 0.9 }));

  // `object-fit: cover`, worked out by hand to know where things ended up.
  function resize() {
    const b = canvas.getBoundingClientRect();
    dots = Math.min(devicePixelRatio || 1, 1.5);
    W = b.width; H = b.height;
    canvas.width = W * dots;
    canvas.height = H * dots;
    const k = Math.max(W / 1920, H / 1080);
    box = { w: 1920 * k, h: 1080 * k, x: (W - 1920 * k) * 0.43, y: (H - 1080 * k) * 0.5 };
    turrets.forEach((t, i) => {
      const [x, y] = spot(SPOTS[i]);
      t.style.left = `${clamp(x, 34, W - 34)}px`;
      t.style.top = `${y + (x < 20 || x > W - 20 ? (i > 1 ? -70 : 20) : 0)}px`;
    });
    if (!pointer) [lamp.x, lamp.y] = [W * 0.3, H * 0.8];
  }
  const spot = ([x, y]) => [box.x + x * box.w, box.y + y * box.h];
  const live = (i) => !turrets[i].classList.contains("broken");

  function setHour() {
    const h = +hourBox.value, t = clamp((h - 18) / 2.6, 0, 1);
    night = t * t * (3 - 2 * t);
    stage.style.setProperty("--night", night);
    const label = `${String(Math.floor(h)).padStart(2, "0")}:${String(Math.round((h % 1) * 60)).padStart(2, "0")}`;
    $("#hour-text").textContent = label;
    hourBox.setAttribute("aria-valuetext", label);
    step.disabled = night < 0.6 || act !== "free";
    if (night < 0.5 && act !== "free") release(false);
    if (act === "free") say.textContent = night > 0.6 ? "Something lies in the mud where the fireflies gather. Take your light closer." : "By day it is only a swamp. Wait for dusk.";
  }

  function hook() {
    if (act !== "free" || night < 0.6) return;
    act = "hooked";
    since = 0;
    step.disabled = true;
    turrets.forEach((t) => { t.hidden = false; t.classList.remove("broken"); });
    hooks = SPOTS.map((s, i) => ({ t: -i * 0.13 }));
    for (let i = 0; i < 4; i++) Sound.play("hook", i);
    say.textContent = "Hooked. Break the four turrets to get free.";
    // Touch and keys have no lamp to lead there, so it goes by itself.
    if (!pointer) [lamp.x, lamp.y] = spot([0.5, 0.66]);
  }
  function release(broke) {
    act = broke ? "after" : "free";
    since = 0;
    turrets.forEach((t) => { t.hidden = true; });
    if (broke) {
      Sound.play("snap");
      say.textContent = "Free. What it wants, and whether you help, is between you and the ghost.";
      if (turrets.includes(document.activeElement)) hourBox.focus();
    }
  }
  turrets.forEach((t, i) => t.addEventListener("click", () => {
    if (!live(i)) return;
    t.classList.add("broken");
    Sound.play("snap");
    const [x, y] = spot(SPOTS[i]);
    for (let k = 0; k < 14; k++) sparks.push({ x, y, vx: (R() - 0.5) * 420, vy: -R() * 320, left: 0.7 });
    if (turrets.every((_, k) => !live(k))) release(true);
    else if (document.activeElement === t || document.activeElement === document.body) turrets.find((_, k) => live(k)).focus({ preventScroll: true });
  }));
  let sparks = [];

  function update(dt, now) {
    since += dt;
    const [cx, cy] = spot(WRECK), held = act === "hooked";
    const goal = pointer || (held ? { x: cx - W * 0.05 + Math.sin(now / 700) * 26, y: cy + H * 0.12 } : null);
    if (goal) {
      let ax = (goal.x - lamp.x) * 60, ay = (goal.y - lamp.y) * 60;
      const count = turrets.filter((_, i) => live(i)).length;
      if (held && since > 0.6) {
        const pull = 26 * count;
        ax += (cx - lamp.x) * pull;
        ay += (cy + 40 - lamp.y) * pull;
      }
      lamp.vx = (lamp.vx + ax * dt) * Math.exp(-dt * 13);
      lamp.vy = (lamp.vy + ay * dt) * Math.exp(-dt * 13);
      lamp.x += lamp.vx * dt;
      lamp.y += lamp.vy * dt;
      const strain = held ? clamp(Math.hypot(goal.x - lamp.x, goal.y - lamp.y) / 260, 0, 1) : 0;
      if (strain > 0.3 && (creak -= dt) < 0) { creak = 0.5 + R() * 0.4; Sound.play("strain", strain); }
    }
    if (act === "free") {
      const close = pointer && night > 0.6 && Math.hypot((lamp.x - cx) / (box.w * 0.13), (lamp.y - cy) / (box.h * 0.15)) < 1;
      dwell = close ? dwell + dt : Math.max(0, dwell - dt * 2);
      if (dwell > 0.9) { dwell = 0; hook(); }
    }
    if (held) {
      if (since > 1.6 && since - dt <= 1.6) { Sound.play("ghost"); say.textContent = "\u201cYou stopped. Nobody ever stops.\u201d"; }
      if (since > 6 && since - dt <= 6) say.textContent = "\u201cDo not pull so hard. I only want to talk.\u201d";
      if (since > 11 && since - dt <= 11) say.textContent = "Break the four turrets to get free.";
    }
    if (act === "after" && since > 9) { act = "free"; setHour(); }
    ghost += ((held && since > 1.6 ? 1 : 0) - ghost) * Math.min(1, dt * 1.3);
    stage.style.setProperty("--ghost", ghost < 0.004 ? 0 : ghost * (calm.matches ? 1 : 0.93 + 0.07 * Math.sin(now / 90) * Math.sin(now / 410)));
    for (const h of hooks) h.t += dt;

    for (const f of flies) {
      const x = f.x * W, y = f.y * H, d = Math.hypot(x - lamp.x, y - lamp.y);
      f.vx += Math.sin(now / 900 * f.s + f.p) * 26 * dt;
      f.vy += Math.cos(now / 700 * f.s + f.p * 2) * 22 * dt;
      // They gather over the wreck, and scatter from a light.
      f.vx += clamp((cx - x) * 0.04, -9, 9) * dt;
      f.vy += clamp((cy - H * 0.07 - y) * 0.06, -9, 9) * dt;
      if (pointer && d < 150) { const p = ((150 - d) / 150) * 900 * dt; f.vx += ((x - lamp.x) / (d || 1)) * p; f.vy += ((y - lamp.y) / (d || 1)) * p; }
      const slow = Math.exp(-dt * 1.6);
      f.vx *= slow; f.vy *= slow;
      f.x += (f.vx * dt) / W; f.y += (f.vy * dt) / H;
      if (f.x < -0.05) f.x = 1.05; else if (f.x > 1.05) f.x = -0.05;
      f.y = clamp(f.y, 0.12, 0.93);
    }
    for (const s of sparks) { s.left -= dt; s.vy += 700 * dt; s.x += s.vx * dt; s.y += s.vy * dt; }
    sparks = sparks.filter((s) => s.left > 0);
  }

  function glow(x, y, r, colour, a) {
    if (a < 0.01) return;
    const c = g.createRadialGradient(x, y, 0, x, y, r);
    c.addColorStop(0, `rgba(${colour},${a})`);
    c.addColorStop(0.2, `rgba(${colour},${a * 0.45})`);
    c.addColorStop(1, `rgba(${colour},0)`);
    g.fillStyle = c;
    g.fillRect(x - r, y - r, r * 2, r * 2);
  }
  function paint(now) {
    g.setTransform(dots, 0, 0, dots, 0, 0);
    g.clearRect(0, 0, W, H);
    g.globalCompositeOperation = "lighter";
    for (const f of flies) {
      const on = clamp(Math.sin(now / 1000 * f.s * 1.3 + f.p) * 1.4, 0, 1);
      glow(f.x * W, f.y * H, 15 * f.z, "216,242,106", night * on * 0.95);
    }
    if (pointer || act === "hooked") {
      glow(lamp.x, lamp.y, 190, "255,241,201", 0.2 * night);
      glow(lamp.x, lamp.y, 26, "255,247,220", 0.95 * night);
    }
    if (act === "hooked") {
      g.lineCap = "round";
      hooks.forEach((h, i) => {
        if (!live(i) || h.t < 0) return;
        const [x, y] = spot(SPOTS[i]), t = clamp(h.t / 0.45, 0, 1), ex = x + (lamp.x - x) * t, ey = y + (lamp.y - y) * t - Math.sin(t * Math.PI) * 50;
        const slack = t < 1 ? 0 : Math.max(0, 60 - since * 60) + 5 * Math.sin(now / 60 + i) * (calm.matches ? 0 : 0.5);
        const line = (width, colour) => {
          g.strokeStyle = colour;
          g.lineWidth = width;
          g.beginPath();
          g.moveTo(x, y);
          g.quadraticCurveTo((x + ex) / 2, (y + ey) / 2 + slack, ex, ey);
          g.stroke();
        };
        line(9, "rgba(80,190,255,.16)");
        line(2.2, "rgba(190,240,255,.95)");
        glow(ex, ey, 18, "143,227,255", 0.9);
      });
    }
    for (const s of sparks) glow(s.x, s.y, 8, "255,214,140", s.left);
    g.globalCompositeOperation = "source-over";
  }

  let before = 0;
  function frame(now) {
    if (!near) return;
    requestAnimationFrame(frame);
    const dt = Math.min(0.04, (now - before) / 1000 || 0);
    before = now;
    update(dt, now);
    paint(now);
  }
  const move = (e) => {
    const b = stage.getBoundingClientRect(), first = !pointer;
    pointer = { x: e.clientX - b.left, y: e.clientY - b.top };
    if (first && act === "free") Object.assign(lamp, pointer);
  };
  stage.addEventListener("pointermove", move);
  stage.addEventListener("pointerdown", move);
  stage.addEventListener("pointerleave", () => { pointer = null; });
  stage.addEventListener("pointerup", (e) => { if (e.pointerType !== "mouse") pointer = null; });
  stage.addEventListener("pointercancel", () => { pointer = null; });
  hourBox.addEventListener("input", setHour);
  step.addEventListener("click", () => { hook(); turrets[0].focus({ preventScroll: true }); });
  new IntersectionObserver(([e]) => {
    if (e.isIntersecting === near) return;
    near = e.isIntersecting;
    if (near) { before = performance.now(); requestAnimationFrame(frame); }
  }).observe(section);
  new ResizeObserver(resize).observe(canvas);
  resize();
  setHour();
})();
