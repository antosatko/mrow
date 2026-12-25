// The drive on the front page: an endless side-on landscape made from a seed,
// a car on two sprung wheels, the hour of the day, and the camera.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const canvas = $("#drive-canvas"), out = canvas.getContext("2d", { alpha: false });
  const land = document.createElement("canvas"), g = land.getContext("2d");
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const TAU = Math.PI * 2, clamp = (v, a, b) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t;
  const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };

  // Metres each picture covers; they stand on their lower edge, 0.1 m deep.
  const SIZE = {
    tree: [8, 8], ash: [9, 9], pine: [9, 12], birch: [8, 10.5], willow: [9.5, 10.5], dead: [5, 7.5],
    barn: [16, 11], silo: [9, 20], windmill: [5, 10], lighthouse: [12, 26], mast: [14, 44], lodge: [16, 12],
    stand: [5, 8], haystack: [6, 5], reeds: [2.4, 2.2], engine: [20, 5.4], coach: [24, 5.4],
  };
  // Half wheelbase, wheel radius; pull and top speed for this toy.
  const CARS = {
    hatchback: [1.16, 0.31, 7.5, 27], rally: [1.18, 0.32, 10, 34], truck: [1.6, 0.38, 6, 21], buggy: [1.22, 0.4, 12, 31],
  };
  const pictures = {};
  function picture(name) {
    if (!pictures[name]) {
      pictures[name] = new Image();
      pictures[name].src = `img/side/${name}.webp`;
    }
    const p = pictures[name];
    return p.complete && p.naturalWidth ? p : null;
  }

  // The world

  let seed = 0;
  const hash = (n, salt = 0) => {
    let h = Math.imul(n ^ seed, 374761393) + Math.imul(salt + 1, 668265263) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  };
  const wave = (x, salt) => {
    const i = Math.floor(x), t = x - i;
    return lerp(hash(i, salt), hash(i + 1, salt), t * t * (3 - 2 * t)) * 2 - 1;
  };
  const LANDS = {
    meadow: { hills: 1, bump: 0.16, ground: [104, 122, 58], every: 13, grows: ["tree", "ash", "birch"], share: 0.4 },
    forest: { hills: 0.9, bump: 0.2, ground: [66, 88, 48], every: 5.2, grows: ["pine", "pine", "birch", "pine"], share: 0.92 },
    farmland: { hills: 0.5, bump: 0.08, ground: [158, 138, 66], every: 19, grows: ["haystack", "tree", "haystack"], share: 0.45 },
    swamp: { hills: 0.1, bump: 0.12, ground: [70, 74, 44], every: 7, grows: ["willow", "dead", "reeds", "reeds", "dead"], share: 0.85 },
    coast: { hills: 0.7, bump: 0.18, ground: [120, 124, 84], every: 24, grows: ["birch", "ash"], share: 0.3 },
  };
  const KINDS = Object.keys(LANDS), STRETCH = 300;
  // Every five stretches hold all five kinds of land, in an order of their own.
  function kindAt(k) {
    if (k === 0) return "meadow";
    const five = Math.floor(k / 5), left = [...KINDS];
    for (let i = 0; ; i++) {
      const pick = left.splice(Math.floor(hash(five, 40 + i) * left.length), 1)[0];
      if (i === k - five * 5) return pick;
    }
  }
  const landAt = (x) => LANDS[kindAt(Math.floor(x / STRETCH))];
  function blend(x, read) {
    const k = Math.floor(x / STRETCH), t = x - k * STRETCH, here = read(LANDS[kindAt(k)]);
    return t > STRETCH - 60 ? lerp(here, read(LANDS[kindAt(k + 1)]), smooth(STRETCH - 60, STRETCH, t)) : here;
  }
  const share = (x, kind) => blend(x, (l) => (l === LANDS[kind] ? 1 : 0));
  function height(x) {
    const hills = blend(x, (l) => l.hills), bump = blend(x, (l) => l.bump);
    return hills * (5.2 * wave(x / 74, 1) + 2.1 * wave(x / 27, 2)) + bump * wave(x / 5.3, 3) + 0.05 * wave(x / 1.4, 4);
  }

  // The car

  let model = "hatchback", car, camera, hour, distance, world, held = { go: 0, stop: 0 }, touched = false, drops = [];
  function begin(next) {
    seed = next;
    world = seed;
    distance = 0;
    hour = 17.1;
    car = { x: 20, y: height(20) + 1, a: 0, vx: calm.matches ? 0 : 6, vy: 0, w: 0, spin: 0, squash: [0.1, 0.1], air: 0, over: 0, load: 0 };
    camera = { x: car.x, y: car.y };
    $("#seed").textContent = seed;
  }

  const LEG = 0.72; // from the centre of mass to a tyre's foot, sprung out
  function physics(dt) {
    const [axle, , pull, top] = CARS[model];
    const cruise = !touched && !calm.matches;
    const go = held.go || (cruise && car.vx < 7 ? 0.35 : 0), stop = held.stop;
    let ax = 0, ay = -9.8, turn = 0, ground = 0;
    const c = Math.cos(car.a), s = Math.sin(car.a);
    for (const [i, side] of [[0, -axle], [1, axle]]) {
      const rx = side * c + LEG * s, ry = side * s - LEG * c;
      const px = car.x + rx, gy = height(px), sink = gy - (car.y + ry);
      car.squash[i] = lerp(car.squash[i], clamp(sink, 0, 0.34), 0.2);
      if (sink <= 0) continue;
      ground++;
      const slope = (height(px + 0.3) - height(px - 0.3)) / 0.6, n = Math.hypot(slope, 1);
      const nx = -slope / n, ny = 1 / n, tx = ny, ty = -nx;
      const vx = car.vx - car.w * ry, vy = car.vy + car.w * rx;
      const push = Math.max(0, 62 * Math.min(sink, 0.5) + (sink > 0.3 ? 240 * (sink - 0.3) : 0) - 6.5 * (vx * nx + vy * ny));
      const along = vx * tx + vy * ty;
      let force = 0;
      if (go && along < top) force += (pull * go * (1 - 0.6 * clamp(along / top, 0, 1))) / 2;
      if (stop) force -= along > 0.5 ? 6 : along > -8 ? 2.5 : 0;
      force -= along * (held.go || cruise ? 0.03 : 0.09) + clamp(along, -1, 1) * 0.12;
      const fx = nx * push + tx * force, fy = ny * push + ty * force;
      ax += fx;
      ay += fy;
      turn += (rx * fy - ry * fx * 0.55) / 1.5;
    }
    if (!ground) turn += (stop - held.go) * 2.4 - car.w * 0.5;
    const before = car.vy;
    car.vx += ax * dt;
    car.vy += ay * dt;
    car.w = clamp((car.w + turn * dt) * (1 - 0.7 * dt), -7, 7);
    car.x += car.vx * dt;
    car.y += car.vy * dt;
    car.a += car.w * dt;
    if (ground && car.air > 0.45) Sound.play("land", clamp(-before / 9, 0.2, 1));
    car.air = ground ? 0 : car.air + dt;
    car.spin += (car.vx * dt) / CARS[model][1];
    car.load = lerp(car.load, go, 0.02);
    // On its roof: back onto its wheels, as R does in the game.
    const roof = car.y - height(car.x) < 0.75 && Math.cos(car.a) < 0.35;
    if (roof) { car.vx *= 0.98; car.vy = Math.max(car.vy, 0); car.y = Math.max(car.y, height(car.x) + 0.55); }
    car.over = roof ? car.over + dt : 0;
    if (car.over > 0.9) Object.assign(car, { y: height(car.x) + 1.1, a: 0, w: 0, vx: 2, vy: 0, over: 0 });
  }

  // The sky by hour: top, bottom, the light on the land.
  const SKY = [
    [0, [5, 12, 24], [16, 34, 46], [44, 66, 92]], [4.8, [8, 18, 34], [32, 54, 66], [56, 78, 100]],
    [6.2, [70, 104, 140], [244, 176, 128], [226, 186, 170]], [8.5, [92, 158, 200], [206, 226, 222], [255, 250, 240]],
    [15.5, [84, 150, 196], [214, 226, 212], [255, 250, 238]], [18, [74, 124, 160], [246, 206, 142], [255, 228, 190]],
    [19.6, [58, 66, 112], [240, 122, 74], [214, 142, 124]], [20.7, [22, 34, 68], [128, 82, 96], [104, 92, 122]],
    [22, [6, 14, 28], [20, 40, 52], [46, 68, 94]], [24, [5, 12, 24], [16, 34, 46], [44, 66, 92]],
  ];
  function sky(h) {
    let i = 1;
    while (SKY[i][0] < h) i++;
    const t = (h - SKY[i - 1][0]) / (SKY[i][0] - SKY[i - 1][0]);
    return [1, 2, 3].map((k) => SKY[i - 1][k].map((v, j) => lerp(v, SKY[i][k][j], t)));
  }
  const rgb = (c, a = 1) => `rgba(${c.map((v) => v | 0)},${a})`;
  const mix = (a, b, t) => a.map((v, i) => lerp(v, b[i], t));
  const night = () => (hour > 12 ? smooth(19.4, 21, hour) : 1 - smooth(4.8, 6.4, hour));

  // Drawing

  let W = 0, H = 0, M = 40, seen = [], stars = [];
  function resize() {
    const box = canvas.getBoundingClientRect(), dots = Math.min(devicePixelRatio || 1, 1.5);
    W = canvas.width = land.width = Math.max(1, Math.round(box.width * dots));
    H = canvas.height = land.height = Math.max(1, Math.round(box.height * dots));
    M = clamp(box.width / 25, 24, 50) * dots;
    stars = Array.from({ length: 130 }, () => [Math.random(), Math.random() * 0.6, Math.random() * 1.3 + 0.4]);
  }
  const note = (key, x, y, reach) => seen.push([key, x, y, reach]);

  function stamp(name, x, y, scale, flip) {
    const p = picture(name), [w, h] = SIZE[name];
    if (p) {
      g.save();
      g.translate(x, y + 0.1 * scale);
      if (flip) g.scale(-1, 1);
      g.drawImage(p, (-w / 2) * scale, -h * scale, w * scale, h * scale);
      g.restore();
    }
  }

  function ridge(depth, base, rise, colour, salt, dip = 0) {
    g.fillStyle = colour;
    g.beginPath();
    g.moveTo(0, H);
    for (let sx = 0; sx <= W + 8; sx += 8) {
      const x = camera.x * depth + (sx - W / 2) / M;
      let y = 0.6 * wave(x / 26, salt) + 0.28 * wave(x / 9, salt + 1) + 0.07 * wave(x / 2.4, salt + 2);
      if (dip) y -= share(camera.x + (sx - W * 0.42) / M, "coast") * dip;
      g.lineTo(sx, base - y * rise * M);
    }
    g.lineTo(W, H);
    g.fill();
  }

  // The land behind the road, seen at half size, and what stands on it.
  function middle(base, dark) {
    const depth = 0.42, scale = M * 0.46;
    const far = (x) => 1.5 * wave(x / 17, 21) + 0.5 * wave(x / 6, 22);
    const left = camera.x * depth - W / 2 / M, right = left + W / M;
    // Where in the world of the road a spot of this land is passed.
    const road = (x) => camera.x + (x - camera.x * depth) / depth;
    const sea = (x) => share(road(x), "coast");
    const line = base + 0.9 * M;
    if (sea(left) + sea((left + right) / 2) + sea(right) > 0.02) {
      const tone = g.createLinearGradient(0, line - 1.4 * M, 0, H);
      tone.addColorStop(0, "#8fb4b4");
      tone.addColorStop(1, "#1d5560");
      g.fillStyle = tone;
      g.fillRect(0, line - 0.9 * M, W, H);
    }
    const top = (x) => base - (far(x) - 5.5 * sea(x)) * M;
    const spots = [];
    for (let i = Math.floor(left / 1.7) - 4; i < right / 1.7 + 4; i++) {
      const x = i * 1.7 + hash(i, 60) * 1.2, kind = kindAt(Math.floor(road(x) / STRETCH));
      if (sea(x) > 0.15 || hash(i, 61) > LANDS[kind].share * 0.8) continue;
      const grows = LANDS[kind].grows;
      spots.push([grows[Math.floor(hash(i, 62) * grows.length)], x, 0.8 + hash(i, 63) * 0.5]);
    }
    // One landmark for each stretch that has one, on this land.
    for (let k = Math.floor(road(left) / STRETCH) - 1; k <= road(right) / STRETCH + 1; k++) {
      const at = (k + 0.5) * STRETCH, x = at * depth, kind = kindAt(k);
      const mark = { meadow: hash(k, 70) < 0.6 ? "mast" : "windmill", forest: hash(k, 70) < 0.5 ? "lodge" : "stand", coast: "lighthouse" }[kind];
      if (mark) spots.push([mark, x, mark === "mast" ? 0.62 : mark === "lighthouse" ? 0.7 : mark === "stand" || mark === "windmill" ? 1.3 : 1]);
    }
    for (const [name, x, size] of spots) {
      const sx = W / 2 + (x - camera.x * depth) * M;
      const cape = name === "lighthouse";
      let sy = top(x);
      if (cape) {
        sy = line - 2.1 * M;
        g.fillStyle = "#6d6c60";
        g.beginPath();
        g.moveTo(sx - 7 * M, line + 0.2 * M);
        for (const [dx, dy] of [[-5.2, -0.7], [-3.6, -1.5], [-1.8, -2.1], [1.6, -2.15], [2.4, -1.7], [3, -0.6], [3.4, 0.2]]) g.lineTo(sx + dx * M, line + dy * M);
        g.fill();
      }
      stamp(name, sx, sy + 0.1 * M, scale * size, false);
      const tall = SIZE[name][1] * scale * size;
      const key = { mast: "radio-mast", lodge: "lodge", stand: "hunting-stand", lighthouse: "lighthouse" }[name];
      if (key) note(key, sx, sy - tall * 0.5, tall * 0.35);
      if (cape && dark > 0.2) lamps.push([sx, sy - 19.9 * scale * size]);
    }
    g.fillStyle = rgb(mix(blend3(camera.x), [120, 150, 140], 0.35));
    g.beginPath();
    g.moveTo(0, H);
    for (let sx = 0; sx <= W + 6; sx += 6) g.lineTo(sx, top(camera.x * depth + (sx - W / 2) / M));
    g.lineTo(W, H);
    g.fill();
  }
  const blend3 = (x) => [0, 1, 2].map((i) => blend(x, (l) => l.ground[i]));

  // A train on its viaduct, now and then.
  function railway(y, time) {
    const depth = 0.3, scale = M * 0.34, gap = 7 * M;
    g.fillStyle = "#7c7264";
    g.fillRect(0, y, W, 0.42 * M);
    for (let sx = -((camera.x * depth * M) % gap) - gap; sx < W + gap; sx += gap) {
      g.fillRect(sx, y, 0.8 * M, H);
    }
    const run = 330 * M, at = run / 2 - ((time * 9 * M + 40 * M) % run);
    for (let i = 0; i < 5; i++) {
      const name = i ? "coach" : "engine", x = W / 2 - at - (i ? 21.6 + (i - 1) * 23.6 : 0) * scale;
      if (x < -20 * scale || x > W + 20 * scale) continue;
      stamp(name, x, y, scale, false);
      if (i < 2) note("train", x, y - 2 * scale, 4 * scale);
      if (night() > 0.3) lamps.push([x + 9 * scale, y - 2.2 * scale, 0.35]);
    }
  }

  let lamps = [];
  const flies = Array.from({ length: 46 }, () => ({ x: Math.random(), y: Math.random(), p: Math.random() * TAU, s: 0.4 + Math.random() }));

  function word(sun) {
    const size = Math.min(W * 0.37, H * 0.62);
    out.font = `900 ${size}px "Fira Compressed", Impact, sans-serif`;
    out.textAlign = "center";
    out.textBaseline = "alphabetic";
    out.fillStyle = rgb(mix([255, 243, 207], [116, 196, 178], sun), lerp(0.96, 0.5, sun));
    out.fillText("MROW", W / 2, level() - H * 0.1 + (camera.y - car.y) * 0.1 * M);
  }

  function draw(time) {
    const [top, low, light] = sky(hour), dark = night();
    const rain = smooth(0.32, 0.6, wave(car.x / 420, 90)) * smooth(250, 420, car.x);
    const grey = [96, 108, 112].map((v) => v * (1 - 0.75 * dark));
    seen = [];
    lamps = [];

    const paint = out.createLinearGradient(0, 0, 0, H * 0.75);
    paint.addColorStop(0, rgb(mix(top, grey, rain * 0.75)));
    paint.addColorStop(1, rgb(mix(low, grey, rain * 0.6)));
    out.fillStyle = paint;
    out.fillRect(0, 0, W, H);
    if (dark > 0.1) {
      out.fillStyle = `rgba(255,250,230,${dark * 0.8 * (1 - rain)})`;
      for (const [x, y, r] of stars) out.fillRect(x * W, y * H, r * 1.4, r * 1.4);
    }
    // The sun goes over from 6 to 20, the moon the other way round.
    const orb = (from, long) => {
      const t = ((hour - from + 24) % 24) / long;
      return t < 1 ? [W * (0.08 + 0.84 * t), H * (0.62 - 0.5 * Math.sin(Math.PI * t)), t] : null;
    };
    const sun = orb(5.8, 14.2), moon = orb(19.6, 10.2);
    if (sun) {
      const r = 0.95 * M, glow = out.createRadialGradient(sun[0], sun[1], r * 0.4, sun[0], sun[1], r * 9);
      glow.addColorStop(0, `rgba(255,236,190,${0.7 * (1 - rain)})`);
      glow.addColorStop(1, "rgba(255,190,120,0)");
      out.fillStyle = glow;
      out.fillRect(0, 0, W, H);
      out.fillStyle = `rgba(255,246,220,${1 - rain * 0.8})`;
      out.beginPath();
      out.arc(sun[0], sun[1], r, 0, TAU);
      out.fill();
      if ((sun[2] > 0.8 || sun[2] < 0.2) && rain < 0.5) note("low-sun", sun[0], sun[1], r);
    }
    if (moon && dark > 0.2) {
      out.fillStyle = `rgba(236,240,222,${dark * (1 - rain * 0.9)})`;
      out.beginPath();
      out.arc(moon[0], moon[1], 0.8 * M, -1.9, 1.24, true);
      out.arc(moon[0] + 0.39 * M, moon[1] - 0.13 * M, 0.76 * M, 1.72, -2.38);
      out.fill();
      if (rain < 0.5) note("moon", moon[0], moon[1], 0.7 * M);
    }
    word(dark);

    // The land is painted as by day, then takes the light of the hour.
    const base = level(), shift = (camera.y - height(camera.x)) * 0.16 * M;
    g.globalCompositeOperation = "source-over";
    g.clearRect(0, 0, W, H);
    ridge(0.05, base - 3.4 * M + shift, 3.2, "#93b0ac", 10, 1.5);
    ridge(0.13, base - 2 * M + shift, 2.4, "#7d9a88", 14, 2.5);
    railway(base - 2.5 * M + shift, time);
    middle(base - 0.7 * M + shift, dark);
    road(base);
    g.globalCompositeOperation = "source-atop";
    if (rain) { g.fillStyle = rgb([120, 132, 134], rain * 0.35); g.fillRect(0, 0, W, H); }
    out.drawImage(tinted(rgb(mix(light, [150, 160, 164].map((v) => v * (1 - 0.6 * dark)), rain * 0.5))), 0, 0);
    shine(base, dark, time);
    if (rain > 0.02) {
      out.strokeStyle = `rgba(200,220,225,${0.32 * rain})`;
      out.lineWidth = Math.max(1, M / 34);
      out.beginPath();
      for (let i = 0; i < 150 * rain; i++) {
        const x = ((i * 137.5 + time * 260) % 1000) / 1000 * W, y = ((i * 71.3 + time * 1500 + i * i) % 1000) / 1000 * H;
        out.moveTo(x, y);
        out.lineTo(x - 0.12 * M - car.vx * 0.012 * M, y + 0.6 * M);
      }
      out.stroke();
      if (rain > 0.4) note("rain", W / 2, H / 2, 1);
    }
    const kind = kindAt(Math.floor(car.x / STRETCH));
    if (kind === "swamp" || kind === "forest" || kind === "farmland") note(kind, W / 2, H / 2, 1);
  }

  const mask = document.createElement("canvas"), m = mask.getContext("2d");
  // The land in a light. Multiplying also fills what is empty, so the land is
  // cut out again after.
  function tinted(light) {
    if (mask.width !== W || mask.height !== H) { mask.width = W; mask.height = H; }
    m.globalCompositeOperation = "copy";
    m.drawImage(land, 0, 0);
    m.globalCompositeOperation = "multiply";
    m.fillStyle = light;
    m.fillRect(0, 0, W, H);
    m.globalCompositeOperation = "destination-in";
    m.drawImage(land, 0, 0);
    return mask;
  }

  // Where the road runs: higher on tall screens, clear of the text.
  const level = () => H * (W > H ? 0.72 : 0.65);
  const seat = () => W * (W > H ? 0.36 : 0.3);
  const X = (x) => seat() + (x - camera.x) * M, Y = (y, base) => base - (y - camera.y) * M;

  function road(base) {
    const left = camera.x - seat() / M - 2, right = left + W / M + 4;
    for (let i = Math.floor(left / 4) - 3; i < right / 4 + 3; i++) {
      const x = i * 4 + hash(i, 80) * 3, land = landAt(x);
      if (hash(i, 81) > land.share * (4 / land.every) * 1.6) continue;
      const name = land.grows[Math.floor(hash(i, 82) * land.grows.length)];
      stamp(name, X(x), Y(height(x) - 0.15, base), M * (0.72 + hash(i, 83) * 0.35), hash(i, 84) < 0.5);
    }
    for (let k = Math.floor(left / STRETCH) - 1; k <= right / STRETCH + 1; k++) {
      if (kindAt(k) !== "farmland") continue;
      const x = (k + 0.42) * STRETCH;
      stamp("silo", X(x + 12), Y(height(x + 12) - 0.3, base), M * 0.62);
      stamp("barn", X(x), Y(height(x) - 0.4, base), M * 0.8);
      stamp("windmill", X(x - 16), Y(height(x - 16) - 0.2, base), M * 0.95);
      note("farm", X(x), Y(height(x) + 4, base), 5 * M);
    }
    drawCar(base);
    // Ground: a lit edge, then darker the deeper.
    const ground = blend3(camera.x);
    const path = (drop) => {
      g.beginPath();
      g.moveTo(0, H);
      for (let sx = 0; sx <= W + 4; sx += 4) g.lineTo(sx, Y(height(camera.x + (sx - seat()) / M), base) + drop * M);
      g.lineTo(W, H);
      g.fill();
    };
    const deep = g.createLinearGradient(0, base - 2 * M, 0, H);
    deep.addColorStop(0, rgb(mix(ground, [86, 66, 44], 0.55)));
    deep.addColorStop(1, rgb(mix(ground, [34, 28, 24], 0.85)));
    g.fillStyle = rgb(mix(ground, [255, 240, 190], 0.18));
    path(0);
    g.fillStyle = rgb(ground);
    path(0.09);
    g.fillStyle = deep;
    path(0.34);
    // Stones in the cut, so that speed shows.
    for (let i = Math.floor(left / 1.3); i < right / 1.3; i++) {
      const x = i * 1.3 + hash(i, 85), d = 0.7 + hash(i, 86) * 5, r = 0.05 + hash(i, 87) * 0.16;
      g.fillStyle = hash(i, 88) < 0.5 ? "rgba(255,235,200,0.12)" : "rgba(10,8,6,0.22)";
      g.beginPath();
      g.ellipse(X(x), Y(height(x) - d, base), r * 1.7 * M, r * M, 0, 0, TAU);
      g.fill();
    }
    for (let i = Math.floor(left / 2.1); i < right / 2.1; i++) {
      const x = i * 2.1 + hash(i, 95), wet = share(x, "swamp");
      if (hash(i, 96) < wet * 0.6) stamp("reeds", X(x), Y(height(x) - 0.3, base), M * (0.7 + hash(i, 97) * 0.5));
    }
  }

  function drawCar(base) {
    const [axle, radius] = CARS[model], body = picture(model), wheel = picture(`${model}-wheel`);
    g.save();
    g.translate(X(car.x), Y(car.y, base));
    g.rotate(-car.a);
    if (body) g.drawImage(body, -2.8 * M, (LEG - 0.1 - 2.6) * M, 5.6 * M, 2.6 * M);
    if (wheel) {
      for (const [i, side] of [[0, -axle], [1, axle]]) {
        g.save();
        g.translate(side * M, (LEG - car.squash[i] - radius) * M);
        g.rotate(car.spin);
        g.drawImage(wheel, -radius * M, -radius * M, 2 * radius * M, 2 * radius * M);
        g.restore();
      }
    }
    g.restore();
  }

  // Lights over the dark: headlights, lamps, fireflies.
  function shine(base, dark, time) {
    if (dark < 0.05) return;
    out.save();
    out.globalCompositeOperation = "lighter";
    const nose = { hatchback: 1.85, rally: 2, truck: 2.5, buggy: 1.6 }[model];
    out.save();
    out.translate(X(car.x), Y(car.y, base));
    out.rotate(-car.a + 0.05);
    const beam = out.createLinearGradient(nose * M, 0, (nose + 15) * M, 0);
    beam.addColorStop(0, `rgba(255,236,180,${0.5 * dark})`);
    beam.addColorStop(1, "rgba(255,236,180,0)");
    out.fillStyle = beam;
    out.beginPath();
    out.moveTo(nose * M, 0.02 * M);
    out.lineTo((nose + 15) * M, -2.3 * M);
    out.lineTo((nose + 15) * M, 2.4 * M);
    out.lineTo(nose * M, 0.2 * M);
    out.fill();
    dot(-nose * M, 0.02 * M, 0.5 * M, "255,60,40", 0.8 * dark);
    dot(nose * M, 0.08 * M, 0.7 * M, "255,240,200", 0.9 * dark);
    out.restore();
    for (const [x, y, size = 1] of lamps) {
      dot(x, y, 2.2 * M * size, "255,226,150", 0.9 * dark);
      if (size !== 1) continue;
      const a = Math.sin(time * 0.7) * 0.5 + Math.PI;
      const ray = out.createRadialGradient(x, y, 0, x, y, 12 * M);
      ray.addColorStop(0, `rgba(255,232,170,${0.35 * dark})`);
      ray.addColorStop(1, "rgba(255,232,170,0)");
      out.fillStyle = ray;
      out.beginPath();
      out.moveTo(x, y);
      out.arc(x, y, 12 * M, a - 0.07, a + 0.07);
      out.fill();
    }
    const wet = share(car.x, "swamp") * dark;
    if (wet > 0.02) {
      for (const f of flies) {
        const x = (((f.x * W * 1.2 - camera.x * M * (0.5 + f.s * 0.4) + Math.sin(time * f.s + f.p) * M) % (W * 1.2)) + W * 1.2) % (W * 1.2) - W * 0.1;
        const y = base - (0.3 + f.y * 6) * M + Math.sin(time * 1.3 * f.s + f.p * 2) * 0.5 * M;
        dot(x, y, 0.36 * M, "216,242,106", wet * smooth(0.1, 0.9, Math.sin(time * 1.1 * f.s + f.p)));
      }
    }
    out.restore();
  }
  function dot(x, y, r, colour, alpha) {
    if (alpha <= 0) return;
    const glow = out.createRadialGradient(x, y, 0, x, y, r);
    glow.addColorStop(0, `rgba(${colour},${alpha})`);
    glow.addColorStop(0.25, `rgba(${colour},${alpha * 0.4})`);
    glow.addColorStop(1, `rgba(${colour},0)`);
    out.fillStyle = glow;
    out.fillRect(x - r, y - r, r * 2, r * 2);
  }

  // Running

  let before = 0, spare = 0, visible = true, clock = 0, frames = 0;
  function frame(now) {
    requestAnimationFrame(frame);
    if (!visible || document.hidden) { before = now; return; }
    const dt = Math.min(0.1, (now - before) / 1000 || 0);
    before = now;
    clock += calm.matches ? 0 : dt;
    spare += dt;
    const from = car.x;
    while (spare > 1 / 240) { physics(1 / 240); spare -= 1 / 240; }
    const moved = Math.max(0, car.x - from);
    distance += moved;
    hour = (hour + moved / 230 + (calm.matches ? 0 : dt * 0.012)) % 24;
    camera.x = car.x + clamp(car.vx * 0.12, -2, 3.4);
    camera.y = lerp(camera.y, car.y, 1 - Math.exp(-dt * 4));
    draw(clock);
    const speed = clamp(Math.abs(car.vx) / CARS[model][3], 0, 1), gears = speed * 3.2, gear = gears - Math.floor(gears);
    Sound.engine(model, speed < 0.04 ? 0.03 + 0.25 * car.load : 0.14 + 0.5 * gear + speed * 0.3, car.load, 0.55);
    if (frames++ % 12 === 0) {
      const h = Math.floor(hour), minutes = Math.floor((hour - h) * 60);
      $("#clock").textContent = `${String(h).padStart(2, "0")}:${String(minutes).padStart(2, "0")}`;
      $("#gone").textContent = distance < 1000 ? `${Math.round(distance)} m` : `${(distance / 1000).toFixed(1)} km`;
    }
  }

  // Hands

  const hold = (name, value) => {
    if (value) touched = true;
    held[name] = value;
    document.querySelector(`[data-hold=${name}]`).classList.toggle("down", !!value);
  };
  for (const button of document.querySelectorAll("[data-hold]")) {
    const name = button.dataset.hold;
    button.addEventListener("pointerdown", (e) => { button.setPointerCapture(e.pointerId); hold(name, 1); });
    for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) button.addEventListener(end, () => hold(name, 0));
    button.addEventListener("keydown", (e) => { if (e.key === " " || e.key === "Enter") { e.preventDefault(); hold(name, 1); } });
    button.addEventListener("keyup", () => hold(name, 0));
    button.addEventListener("blur", () => hold(name, 0));
    button.addEventListener("contextmenu", (e) => e.preventDefault());
  }
  const KEYS = { ArrowRight: "go", d: "go", D: "go", ArrowLeft: "stop", a: "stop", A: "stop" };
  const busy = (e) => e.ctrlKey || e.metaKey || e.altKey || e.target.closest("input, select, [data-keys]");
  addEventListener("keydown", (e) => {
    if (!visible || busy(e)) return;
    if (KEYS[e.key]) { e.preventDefault(); hold(KEYS[e.key], 1); }
    if ((e.key === "p" || e.key === "P") && !e.repeat) Drive.photo();
  });
  addEventListener("keyup", (e) => KEYS[e.key] && hold(KEYS[e.key], 0));
  addEventListener("blur", () => { hold("go", 0); hold("stop", 0); });
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button) return;
    const name = e.clientX > innerWidth * 0.33 ? "go" : "stop";
    hold(name, 1);
    const up = () => { hold(name, 0); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); };
    addEventListener("pointerup", up);
    addEventListener("pointercancel", up);
  });

  new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (!visible) { hold("go", 0); hold("stop", 0); } }, { threshold: 0.12 }).observe(canvas);
  new ResizeObserver(resize).observe(canvas);

  window.Drive = {
    jump(k, h) { car.x = k * STRETCH + 130; car.y = height(car.x) + 1; car.vx = 12; hour = h; camera.y = car.y; return kindAt(k); }, // TEST
    use(name) { model = name; picture(name); picture(`${name}-wheel`); car.vy = 2; },
    another() { begin(Math.floor(Math.random() * 4294967295)); touched = true; car.vx = 5; },
    // A photograph: the middle of the view, 16 to 9, and what it shows.
    photo() {
      const w = Math.min(W, (H * 0.8 * 16) / 9), h = (w * 9) / 16, x = clamp(seat() + 2 * M - w / 2, 0, W - w), y = clamp(level() - H * 0.2 - h / 2, 0, H - h);
      const found = [...new Set(seen.filter(([, sx, sy, r]) => sx + r * 0.3 > x && sx - r * 0.3 < x + w && sy > y && sy < y + h).map(([key]) => key))];
      const print = (to) => to.getContext("2d").drawImage(canvas, x, y, w, h, 0, 0, to.width, to.height);
      Sound.play("shutter");
      Journal.keep(found, print);
    },
  };

  begin(3008233170);
  resize();
  document.fonts.load('900 40px "Fira Compressed"');
  $("#another").addEventListener("click", Drive.another);
  $("#photo").addEventListener("click", Drive.photo);
  requestAnimationFrame(frame);
})();
