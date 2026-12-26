// The garage: a turntable of rendered frames, and what each car is good at.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const FRAMES = 24, STATS = ["Power", "Top speed", "Grip", "Handling", "Armor", "Energy", "Gunnery"];
  // From `VehicleSpec`: the lowest and highest level of each stat, points, kg.
  const CARS = {
    hatchback: { name: "Hatchback", ranges: [[3, 8], [4, 8], [4, 8], [6, 10], [2, 6], [3, 8], [5, 10]], points: 17, mass: 1050, line: "Light and nimble, with a sharp aim. Fragile. Every Adventure drive starts in it." },
    rally: { name: "Rally", ranges: [[4, 10], [4, 10], [4, 9], [3, 8], [2, 6], [3, 7], [3, 8]], points: 19, mass: 1250, line: "Fast, grippy, the biggest budget. Keep it off the rocks." },
    truck: { name: "Truck", ranges: [[4, 9], [1, 5], [3, 8], [1, 5], [6, 10], [5, 10], [1, 6]], points: 16, mass: 2100, line: "Shrugs off crashes. Heavy, slow, and entirely fine with that." },
    buggy: { name: "Buggy", ranges: [[6, 10], [5, 9], [4, 8], [5, 9], [1, 3], [2, 6], [3, 7]], points: 16, mass: 720, line: "Quick, and at home off the road. A few hits wreck it." },
  };
  const section = $("#garage"), stage = $("#turntable"), picture = $("#turntable img");
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let car = "hatchback", angle = 2, pull = 0, dragging = null, idle = true, near = false, rev = 0, revving = false;
  const frames = {};

  function load(name) {
    frames[name] ??= Array.from({ length: FRAMES }, (_, i) => {
      const image = new Image();
      image.src = `img/garage/${name}-${String(i).padStart(2, "0")}.webp`;
      return image;
    });
    return frames[name];
  }
  let shown = "";
  function show() {
    const i = ((Math.round(angle) % FRAMES) + FRAMES) % FRAMES, image = load(car)[i];
    if (image.complete && image.naturalWidth && shown !== image.src) picture.src = shown = image.src;
    stage.setAttribute("aria-valuenow", i * 15);
  }

  $("#stats").innerHTML = STATS.map((s, i) => `<div class="stat"><dt>${s}</dt><dd><span class="range" data-stat="${i}"></span><span class="others" data-others="${i}" aria-hidden="true"></span><b data-top="${i}"></b></dd></div>`).join("");
  function choose(name) {
    car = name;
    const c = CARS[name];
    section.dataset.car = name;
    $("#car-name").textContent = c.name;
    $("#car-line").textContent = c.line;
    $("#car-facts").textContent = `${c.mass.toLocaleString("en")} kg, ${c.points} upgrade points to spend`;
    stage.setAttribute("aria-label", `${c.name} on a turntable`);
    STATS.forEach((s, i) => {
      const [low, high] = c.ranges[i];
      const bar = document.querySelector(`[data-stat="${i}"]`);
      bar.style.setProperty("--low", low);
      bar.style.setProperty("--high", high);
      document.querySelector(`[data-top="${i}"]`).textContent = `${low}\u2013${high}`;
      document.querySelector(`[data-others="${i}"]`).innerHTML = Object.keys(CARS).filter((k) => k !== name)
        .map((k) => `<i style="--at:${CARS[k].ranges[i][1]}" title="${CARS[k].name}: up to ${CARS[k].ranges[i][1]}"></i>`).join("");
    });
    if (near) show();
    Sound.play("clank");
  }
  for (const radio of document.querySelectorAll("[name=car]")) radio.addEventListener("change", () => choose(radio.value));

  stage.addEventListener("pointerdown", (e) => { dragging = [e.clientX, angle]; idle = false; pull = 0; stage.setPointerCapture(e.pointerId); });
  stage.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    const next = dragging[1] + (e.clientX - dragging[0]) / 26;
    pull = next - angle;
    angle = next;
  });
  for (const end of ["pointerup", "pointercancel"]) stage.addEventListener(end, () => { dragging = null; });
  stage.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!by) return;
    e.preventDefault();
    idle = false;
    angle += by;
  });

  const throttle = $("#rev");
  const press = (value) => { revving = value; throttle.classList.toggle("down", value); };
  throttle.addEventListener("pointerdown", () => press(true));
  for (const end of ["pointerup", "pointerleave", "pointercancel", "blur", "keyup"]) throttle.addEventListener(end, () => press(false));
  throttle.addEventListener("keydown", (e) => { if (e.key === " " || e.key === "Enter") { e.preventDefault(); press(true); } });
  throttle.addEventListener("contextmenu", (e) => e.preventDefault());

  $("#take").addEventListener("click", () => {
    Drive.use(car);
    $("#drive").scrollIntoView({ behavior: calm.matches ? "auto" : "smooth" });
    $("[data-hold=go]").focus({ preventScroll: true });
  });

  let before = 0;
  function frame(now) {
    if (!near) return;
    requestAnimationFrame(frame);
    const dt = Math.min(0.05, (now - before) / 1000);
    before = now;
    if (idle && !calm.matches) angle += dt * 2.2;
    if (!dragging) { angle += pull; pull *= Math.exp(-dt * 5); }
    rev += ((revving ? 0.96 : 0) - rev) * Math.min(1, dt * (revving ? 3.4 : 2.2));
    const shake = calm.matches ? 0 : rev * 2.4;
    picture.style.transform = shake > 0.05 ? `translate(${(Math.random() - 0.5) * shake}px, ${(Math.random() - 0.5) * shake}px) rotate(${rev * -0.5}deg)` : "";
    $("#needle").style.transform = `rotate(${-120 + rev * 235}deg)`;
    if (section.dataset.live) Sound.engine(car, 0.02 + rev, revving ? 1 : 0.1, revving || rev > 0.04 ? 1 : 0.3);
    show();
  }
  new IntersectionObserver(([e]) => {
    if (e.isIntersecting === near) return;
    near = e.isIntersecting;
    if (near) { load(car); before = performance.now(); requestAnimationFrame(frame); }
  }, { rootMargin: "300px" }).observe(stage);
  window.Garage = { choose };
  choose(car);
})();
