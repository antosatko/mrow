// What hunts you: four pictures in the dark, and a lamp to find them with.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const PREY = {
    tank: ["The tank", "It lives in the woods, under fir boughs. Its crew sees little, but it hears an engine close by, and it remembers.", "A T-34 turret on a camouflaged tank among pines in morning mist"],
    heli: ["The helicopter", "Only the transmitter calls it. Shoot it down once, and from then on the same call brings one that fights for you.", "A helicopter with a searchlight low over a pine forest at sunset"],
    train: ["The armoured train", "Gun turrets, an assault car, and nowhere it has to stop. It keeps to its rails. You had better not.", "An armoured train coming head on with its lamp lit"],
    wreck: ["The wrecks", "Derelict gunboats off a rare rocky coast. Their crews are long gone. Their guns are not. There is a harpoon at the end of the pier.", "A rusting river gunboat in the swell below a lighthouse"],
  };
  const stage = $("#lamp"), dark = $("#lamp .dark"), lit = $("#lamp .lit"), all = $("#lights");
  let x = 0.5, y = 0.5, tx = 0.5, ty = 0.5, mine = false, near = false;

  function choose(name) {
    const [title, line, alt] = PREY[name];
    dark.src = lit.src = `img/${name}.webp`;
    dark.alt = `${alt} (Blender render)`;
    $("#prey-name").textContent = title;
    $("#prey-line").textContent = line;
    Sound.hunter(name);
  }
  for (const radio of document.querySelectorAll("[name=prey]")) radio.addEventListener("change", () => choose(radio.value));
  function light(on) {
    stage.classList.toggle("bright", on);
    all.setAttribute("aria-pressed", on);
  }
  all.addEventListener("click", () => { light(!stage.classList.contains("bright")); Sound.play("click"); });

  const move = (e) => {
    const box = stage.getBoundingClientRect();
    tx = (e.clientX - box.left) / box.width;
    ty = (e.clientY - box.top) / box.height;
    mine = true;
  };
  stage.addEventListener("pointermove", move);
  stage.addEventListener("pointerdown", move);
  stage.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-0.06, 0], ArrowRight: [0.06, 0], ArrowUp: [0, -0.08], ArrowDown: [0, 0.08] }[e.key];
    if (!by) return;
    e.preventDefault();
    mine = true;
    tx = Math.min(1, Math.max(0, tx + by[0]));
    ty = Math.min(1, Math.max(0, ty + by[1]));
  });
  function frame(now) {
    if (!near) return;
    requestAnimationFrame(frame);
    if (!mine && !calm.matches) {
      tx = 0.5 + 0.34 * Math.sin(now / 2300);
      ty = 0.52 + 0.16 * Math.sin(now / 1500);
    }
    x += (tx - x) * 0.12;
    y += (ty - y) * 0.12;
    stage.style.setProperty("--x", `${x * 100}%`);
    stage.style.setProperty("--y", `${y * 100}%`);
  }
  new IntersectionObserver(([e]) => {
    if (e.isIntersecting === near) return;
    near = e.isIntersecting;
    if (near) requestAnimationFrame(frame);
  }).observe(stage);
  if (calm.matches) light(true);
})();
