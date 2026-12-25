// Every sound of the site, made live with Web Audio. No recordings.
// Nothing sounds before Sound.start(), which only a click calls.
(() => {
  "use strict";
  let ctx, master, room, bus, noiseBuffer, on = false, place = "drive", timer = 0;
  const beds = {};
  const R = Math.random;
  const hz = (midi) => 440 * 2 ** ((midi - 69) / 12);

  function gain(value, to) {
    const g = ctx.createGain();
    g.gain.value = value;
    if (to) g.connect(to);
    return g;
  }
  function filter(type, frequency, q, to) {
    const f = ctx.createBiquadFilter();
    f.type = type;
    f.frequency.value = frequency;
    f.Q.value = q;
    if (to) f.connect(to);
    return f;
  }
  function osc(type, frequency, to, at = ctx.currentTime, stop) {
    const o = ctx.createOscillator();
    o.type = type;
    o.frequency.value = frequency;
    o.connect(to);
    o.start(at);
    if (stop) o.stop(stop);
    return o;
  }
  function noise(to, at = ctx.currentTime, length) {
    const s = ctx.createBufferSource();
    s.buffer = noiseBuffer;
    s.loop = true;
    s.connect(to);
    s.start(at, R() * 2);
    if (length) s.stop(at + length);
    return s;
  }
  function pan(value, to) {
    const p = ctx.createStereoPanner();
    p.pan.value = value;
    p.connect(to);
    return p;
  }
  // A gain that jumps to `peak` and dies away over `length` seconds.
  function hit(peak, length, to, at = ctx.currentTime, attack = 0.002) {
    const g = gain(0, to);
    g.gain.setValueAtTime(0, at);
    g.gain.linearRampToValueAtTime(peak, at + attack);
    g.gain.exponentialRampToValueAtTime(0.0001, at + attack + length);
    return g;
  }

  function build() {
    ctx = new (window.AudioContext || window.webkitAudioContext)();
    master = gain(0);
    const limit = ctx.createDynamicsCompressor();
    limit.threshold.value = -14;
    limit.ratio.value = 8;
    master.connect(limit).connect(ctx.destination);

    noiseBuffer = ctx.createBuffer(1, ctx.sampleRate * 3, ctx.sampleRate);
    const samples = noiseBuffer.getChannelData(0);
    for (let i = 0; i < samples.length; i++) samples[i] = R() * 2 - 1;

    // A wide, dark room: noise that dies away and loses its top as it goes.
    const length = ctx.sampleRate * 3.2, tail = ctx.createBuffer(2, length, ctx.sampleRate);
    for (let c = 0; c < 2; c++) {
      const d = tail.getChannelData(c);
      let low = 0;
      for (let i = 0; i < length; i++) {
        const t = i / length;
        low += (R() * 2 - 1 - low) * (0.6 - 0.5 * t);
        d[i] = low * (1 - t) ** 3;
      }
    }
    room = ctx.createConvolver();
    room.buffer = tail;
    room.connect(gain(0.5, master));

    bus = { sfx: gain(0.9, master), music: gain(0.7, master), engine: gain(0.5, master) };
    bus.music.connect(gain(0.9, room));
    bus.sfx.connect(gain(0.35, room));
    for (const name of ["wind", "swamp", "hunt"]) beds[name] = gain(0, master);
    wind();
    marsh();
    timer = setInterval(tick, 120);
  }

  // Beds

  function wind() {
    for (const [f, side] of [[340, -0.6], [520, 0.6]]) {
      const band = filter("bandpass", f, 0.7, pan(side, gain(0.16, beds.wind)));
      noise(band);
      osc("sine", 0.07 + R() * 0.06, gain(f * 0.4, band.frequency));
    }
  }

  function marsh() {
    noise(filter("lowpass", 190, 0.4, gain(0.16, beds.swamp)));
    // Crickets: two thin tones, chopped.
    for (const [f, rate, side] of [[4350, 17, -0.7], [3920, 14.2, 0.75]]) {
      const chop = gain(0.5), level = gain(0.009, pan(side, beds.swamp));
      chop.connect(level);
      osc("sine", f, chop);
      osc("square", rate, gain(0.5, chop.gain));
      osc("sine", 0.11 + R() * 0.1, gain(0.007, level.gain));
    }
    // The shimmer: near-silent partials that do not agree with each other.
    for (const f of [1187, 1263, 1779, 2111, 2689, 3170]) {
      const level = gain(0.0012, pan(R() * 1.6 - 0.8, beds.swamp));
      level.connect(room);
      const o = osc("sine", f, level);
      osc("sine", 0.05 + R() * 0.13, gain(0.0012, level.gain));
      osc("sine", 0.09 + R() * 0.2, gain(f * 0.006, o.frequency));
    }
  }

  function frog() {
    const t = ctx.currentTime, f = 90 + R() * 60, out = pan(R() * 1.8 - 0.9, beds.swamp);
    out.connect(room);
    for (let i = 0; i < 2 + R() * 4; i++) {
      const at = t + i * 0.19;
      const g = hit(0.14, 0.13, out, at, 0.02), o = osc("sawtooth", f, filter("bandpass", f * 5, 5, g), at, at + 0.2);
      o.frequency.linearRampToValueAtTime(f * 1.25, at + 0.14);
    }
  }

  // Music: two short original pieces, written out as scale steps and played a
  // little differently every time round.

  function pluck(midi, at, level, wobble = 0, soft = 1) {
    const g = hit(level, 1.8 * soft, bus.music, at, 0.004), f = hz(midi) * (1 + wobble * (R() - 0.5));
    const body = osc("sine", f, g, at, at + 3), mod = hit(f * 1.6, 0.35 * soft, body.frequency, at);
    osc("sine", f * (wobble ? 3.51 : 2), mod, at, at + 1);
  }
  function pad(notes, at, length, level, type = "triangle") {
    for (const midi of notes) {
      const g = gain(0, bus.music);
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(level, at + length * 0.4);
      g.gain.linearRampToValueAtTime(0, at + length * 1.15);
      const low = filter("lowpass", 900, 0.5, g);
      for (const cents of [-7, 6]) osc(type, hz(midi) * 2 ** (cents / 1200), low, at, at + length * 1.2);
    }
  }
  const PIECES = {
    // Driving into the evening: D, eight steps to a bar.
    road: {
      step: 0.235, steps: 64,
      play(i, at, round) {
        const chords = [[50, 57, 62, 66], [47, 54, 62, 66], [43, 55, 59, 66], [45, 52, 61, 64]];
        const tune = [74, , , 73, , 69, , , 66, , 69, , , , , , 74, , , 76, , 78, , , 73, , 69, , , , 71, , 71, , 74, , , 78, , , 76, , , 74, , 69, , , 73, , , , 76, , 73, , 69, , , , , , , ];
        const chord = chords[(i >> 4) % 4];
        if (i % 16 === 0) pad(chord.slice(1), at, 3.9, 0.028);
        if (i % 16 === 0 || i % 16 === 10) pluck(chord[0] - 12, at, 0.2, 0, 1.4);
        if (i % 2 === 0 && R() < 0.82) pluck(chord[1 + ((i >> 1) % 3)] + 12, at + R() * 0.012, 0.035);
        if (tune[i] && (round % 3 !== 2 || R() < 0.5)) pluck(tune[i], at + 0.01, 0.1);
      },
    },
    // The thing in the mud: a music box waltz that has been under water.
    mud: {
      step: 0.36, steps: 48,
      play(i, at, round) {
        const roots = [37, 37, 43, 37, 42, 38, 44, 37];
        const tune = [73, , 76, , 79, 78, , , 76, , , , 73, , 74, , 80, 79, , , , , , , 73, , 76, , 82, 81, , 78, , 76, , , 74, , 73, , 72, , 73, , , , , ];
        const root = roots[Math.floor(i / 6) % 8];
        if (i % 6 === 0) {
          pad([root, root + 7], at, 2.6, 0.045, "sawtooth");
          pluck(root + 12, at, 0.12, 0.012, 1.6);
        }
        if (i % 6 === 2 || i % 6 === 4) pluck(root + (i % 12 > 6 ? 27 : 28), at + R() * 0.05, 0.03, 0.02);
        if (tune[i] && !(round % 2 && R() < 0.35)) pluck(tune[i] + (round % 4 === 3 ? 12 : 0), at + R() * 0.04, 0.075, 0.018, 1.3);
      },
    },
  };
  let piece = null, step = 0, next = 0, rounds = 0;

  function tick() {
    if (!on) return;
    if (place === "swamp" && R() < 0.035) frog();
    if (place === "hunt") prowl();
    const wanted = { drive: "road", journal: "road", swamp: "mud" }[place] || null;
    if (wanted !== piece) {
      piece = wanted;
      step = rounds = 0;
      next = ctx.currentTime + 0.9;
    }
    if (!piece) return;
    const p = PIECES[piece];
    // After a stall, such as a hidden tab, go on from now instead of catching up.
    if (next < ctx.currentTime - 0.5) next = ctx.currentTime + 0.1;
    while (next < ctx.currentTime + 0.4) {
      // Each piece rests for as long as it plays every third time round.
      if (rounds % 3 !== 2 || piece === "mud") p.play(step, next, rounds);
      next += p.step;
      if (++step === p.steps) { step = 0; rounds++; }
    }
  }

  // What hunts: a sound for each of the four pictures.

  let hunter = "tank", beat = 0;
  function prowl() {
    const t = ctx.currentTime, out = beds.hunt;
    beat++;
    if (hunter === "tank") {
      osc("sawtooth", 34 + R() * 5, filter("lowpass", 240, 1, hit(0.5, 0.16, out, t, 0.02)), t, t + 0.25);
      if (beat % 2) noise(filter("bandpass", 2100 + R() * 900, 9, hit(0.12, 0.07, out, t + R() * 0.03)), t, 0.2);
    } else if (hunter === "heli") {
      noise(filter("lowpass", 420, 2, hit(0.7, 0.09, out, t, 0.012)), t, 0.2);
      osc("sine", 62, hit(0.4, 0.09, out, t, 0.01), t, t + 0.2);
    } else if (hunter === "train") {
      const k = beat % 9;
      if (k === 0 || k === 2) noise(filter("bandpass", 480, 1.6, hit(1.7, 0.14, out, t)), t, 0.3);
      if (beat % 4 === 0) noise(filter("bandpass", 900, 0.8, hit(0.7, 0.34, out, t, 0.05)), t, 0.6);
      if (beat % 70 === 8) for (const f of [311, 370, 466]) osc("sawtooth", f, filter("lowpass", 1300, 1, hit(0.14, 1.8, out, t, 0.1)), t, t + 2.4);
    } else if (hunter === "wreck") {
      if (beat % 26 === 1) {
        const g = gain(0, out);
        g.gain.linearRampToValueAtTime(0.75, t + 1.3);
        g.gain.linearRampToValueAtTime(0, t + 3.4);
        noise(filter("lowpass", 760, 0.4, g), t, 3.6);
      }
      if (beat % 60 === 20) {
        const o = osc("sawtooth", 74, filter("bandpass", 310, 5, hit(1.3, 2.6, out, t, 0.5)), t, t + 3.4);
        o.frequency.linearRampToValueAtTime(58, t + 3);
      }
    }
  }

  // Engines

  // Idle and top pitch, grit, and how open the exhaust is, for each car.
  const VOICES = {
    hatchback: [46, 190, 0.25, 900], rally: [42, 215, 0.5, 1500],
    truck: [27, 105, 0.6, 620], buggy: [38, 235, 0.75, 1900],
  };
  let engine = null;
  function engineOn() {
    const out = gain(0, bus.engine), low = filter("lowpass", 500, 1.2, out);
    const drive = ctx.createWaveShaper();
    drive.curve = Float32Array.from({ length: 257 }, (_, i) => Math.tanh((i / 128 - 1) * 2.6));
    drive.connect(low);
    const a = osc("sawtooth", 50, gain(0.4, drive)), b = osc("square", 25, gain(0.28, drive)), c = osc("sawtooth", 75, gain(0.16, drive));
    const grit = gain(0, low), hiss = filter("bandpass", 500, 0.8, grit);
    noise(hiss);
    // The unevenness of its firing.
    osc("sine", 11, gain(1.6, a.frequency));
    engine = { out, low, a, b, c, grit };
  }

  // Shots, bangs and the rest

  function burst(level, length, from, to, at = ctx.currentTime, out = bus.sfx) {
    const f = filter("lowpass", from, 0.7, hit(level, length, out, at));
    f.frequency.setValueAtTime(from, at);
    f.frequency.exponentialRampToValueAtTime(to, at + length);
    noise(f, at, length + 0.1);
  }
  function thump(level, length, from, to, at = ctx.currentTime) {
    const o = osc("sine", from, hit(level, length, bus.sfx, at), at, at + length + 0.1);
    o.frequency.exponentialRampToValueAtTime(to, at + length);
  }
  const last = {};
  const EFFECTS = {
    shutter() { burst(0.5, 0.03, 7000, 2500); burst(0.4, 0.05, 5000, 1500, ctx.currentTime + 0.09); },
    found() { [74, 78, 81].forEach((m, i) => pluck(m, ctx.currentTime + 0.12 + i * 0.09, 0.14)); },
    land(v) { thump(0.5 * v, 0.2, 110, 40); burst(0.3 * v, 0.16, 900, 200); },
    shot(kind) {
      const [level, length, from] = { "machine-gun": [0.32, 0.09, 5200], scattergun: [0.6, 0.24, 3800], cannon: [0.9, 0.5, 2400], mortar: [0.6, 0.28, 900] }[kind];
      burst(level, length, from, 160);
      thump(level, length, 150, 42);
    },
    boom(size) { burst(Math.min(1, 0.4 * size), 0.35 + 0.3 * size, 1700, 70); thump(Math.min(1, 0.5 * size), 0.5, 95, 28); },
    zap() { const o = osc("sawtooth", 1900, filter("highpass", 900, 1, hit(0.14, 0.12, bus.sfx)), ctx.currentTime, ctx.currentTime + 0.2); o.frequency.exponentialRampToValueAtTime(240, ctx.currentTime + 0.1); },
    clank() { for (const f of [523, 811, 1377]) osc("sine", f * (0.9 + R() * 0.2), hit(0.05, 0.22, bus.sfx), ctx.currentTime, ctx.currentTime + 0.3); },
    click() { burst(0.16, 0.02, 4200, 2000); },
    hook(i = 0) {
      const t = ctx.currentTime + i * 0.13;
      thump(0.5, 0.12, 190, 70, t);
      const o = osc("sawtooth", 210, filter("bandpass", 1500, 4, hit(0.2, 0.55, bus.sfx, t)), t, t + 0.7);
      o.frequency.exponentialRampToValueAtTime(1700, t + 0.5);
    },
    strain(v) { const f = 130 + 210 * v, t = ctx.currentTime; const o = osc("sawtooth", f, filter("bandpass", f * 3, 11, hit(0.3 * v, 0.5, bus.sfx, t, 0.1)), t, t + 0.8); o.frequency.linearRampToValueAtTime(f * 1.12, t + 0.6); },
    snap() { burst(0.7, 0.08, 9000, 900); const o = osc("sawtooth", 900, hit(0.2, 0.7, bus.sfx), ctx.currentTime, ctx.currentTime + 0.8); o.frequency.exponentialRampToValueAtTime(70, ctx.currentTime + 0.6); },
    // A car horn from far under something.
    ghost() {
      const t = ctx.currentTime;
      for (const f of [196, 233, 277]) {
        const o = osc("sawtooth", f, filter("lowpass", 620, 3, hit(0.17, 3.4, bus.sfx, t, 0.7)), t, t + 4.4);
        o.frequency.setValueAtTime(f * 0.9, t);
        o.frequency.linearRampToValueAtTime(f * 1.02, t + 1);
        o.frequency.linearRampToValueAtTime(f * 0.82, t + 4);
        osc("sine", 5.3, gain(f * 0.012, o.frequency), t, t + 4.4);
      }
    },
  };

  window.Sound = {
    get on() { return on; },
    start() {
      if (!ctx) { build(); engineOn(); }
      ctx.resume();
      on = true;
      master.gain.cancelScheduledValues(ctx.currentTime);
      master.gain.setTargetAtTime(0.8, ctx.currentTime, 0.25);
      this.at(place);
    },
    stop() {
      on = false;
      if (!ctx) return;
      master.gain.cancelScheduledValues(ctx.currentTime);
      master.gain.setTargetAtTime(0, ctx.currentTime, 0.05);
      setTimeout(() => on || ctx.suspend(), 400);
    },
    // Which part of the page is in view: it sets the bed and the music.
    at(name) {
      place = name;
      if (!on) return;
      const mix = { drive: [0.6, 0, 0], journal: [0.35, 0, 0], garage: [0.12, 0, 0], range: [0.4, 0, 0], hunt: [0.35, 0, 0.55], swamp: [0.1, 1, 0], get: [0.6, 0, 0] }[name] || [0.2, 0, 0];
      ["wind", "swamp", "hunt"].forEach((bed, i) => beds[bed].gain.setTargetAtTime(mix[i], ctx.currentTime, 0.7));
      if (name !== "drive" && name !== "garage") this.engine("hatchback", 0, 0, 0);
    },
    hunter(name) { hunter = name; beat = 0; },
    // `rev` and `load` run from 0 to 1.
    engine(car, rev, load, level) {
      if (!on || !engine) return;
      const [idle, top, grit, open] = VOICES[car], f = idle + (top - idle) * rev, t = ctx.currentTime;
      engine.a.frequency.setTargetAtTime(f, t, 0.04);
      engine.b.frequency.setTargetAtTime(f / 2, t, 0.04);
      engine.c.frequency.setTargetAtTime(f * 1.503, t, 0.04);
      engine.low.frequency.setTargetAtTime(220 + open * (0.25 * rev + 0.75 * load), t, 0.05);
      engine.grit.gain.setTargetAtTime(grit * 0.25 * (0.2 + load), t, 0.05);
      engine.out.gain.setTargetAtTime(level * (0.3 + 0.35 * load), t, 0.06);
    },
    play(name, value) {
      if (!on || place === "") return;
      const now = performance.now();
      if (now - (last[name] || 0) < 45 && name !== "hook") return;
      last[name] = now;
      EFFECTS[name](value);
    },
  };
  // Hidden tabs are silent.
  document.addEventListener("visibilitychange", () => {
    if (ctx && on) document.hidden ? ctx.suspend() : ctx.resume();
  });
})();
