// The sound switch, the journal, and which part of the page is in view.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);

  const ENTRIES = [
    ["low-sun", "Low sun", "Look toward the sun early or late in the day."],
    ["farm", "Farm", "A barn and a silo beside the road."],
    ["train", "Train", "They run between the towns. Wait a while."],
    ["radio-mast", "Radio mast", "On the highest hill around, thin against the sky."],
    ["moon", "Moon", "Look up on a clear night."],
    ["swamp", "Swamp", "Flat land of mud, reeds and dark pools."],
    ["lighthouse", "Lighthouse", "On a headland. It is lit at night."],
    ["forest", "Deep forest", "Where the trees stand close on all sides."],
    ["lodge", "Forest lodge", "Its door to the open land."],
    ["hunting-stand", "Hunting stand", "At the edge of a wood, looking out."],
    ["farmland", "Farmland", "Large fields between hills."],
    ["rain", "Rain", "Under grey clouds."],
  ];
  const NAMES = Object.fromEntries(ENTRIES), filled = new Set(), toast = $("#toast");
  $("#cards").innerHTML = ENTRIES.map(([key, name, hint], i) => `<li class="card" id="card-${key}" style="--lean:${[-1.6, 0.9, -0.5, 1.8, -1.1, 0.4][i % 6]}deg"><canvas width="480" height="270" role="img" aria-label="Empty"></canvas><h3>${name}</h3><p>${hint}</p></li>`).join("");
  let hush = 0;
  function tell(text) {
    toast.textContent = text;
    toast.classList.add("up");
    clearTimeout(hush);
    hush = setTimeout(() => toast.classList.remove("up"), 3600);
  }
  window.Journal = {
    keep(found, print) {
      const flash = $("#flash");
      flash.classList.remove("go");
      void flash.offsetWidth;
      flash.classList.add("go");
      const fresh = found.filter((key) => !filled.has(key));
      // New entries take the photo; else it replaces its main subject's.
      for (const key of fresh.length ? fresh : found.slice(-1)) {
        const card = $(`#card-${key}`), paper = card.querySelector("canvas");
        print(paper);
        paper.setAttribute("aria-label", `Your photo: ${NAMES[key]}`);
        card.classList.add("found");
        if (!filled.has(key)) $("#cards").prepend(card);
        filled.add(key);
      }
      $("#count").textContent = `${filled.size} of ${ENTRIES.length} found`;
      if (fresh.length) { Sound.play("found"); tell(`In the journal: ${fresh.map((k) => NAMES[k].toLowerCase()).join(", ")}`); }
      else tell(found.length ? `A new photo of the ${NAMES[found.at(-1)].toLowerCase()}` : "Nice view, but nothing for the journal");
    },
  };

  const switches = document.querySelectorAll("[data-sound]");
  for (const s of switches) {
    s.addEventListener("click", () => {
      Sound.on ? Sound.stop() : Sound.start();
      for (const other of switches) {
        other.setAttribute("aria-pressed", Sound.on);
        other.querySelector("span").textContent = Sound.on ? "Sound on" : "Sound off";
      }
      document.documentElement.classList.toggle("sounding", Sound.on);
    });
  }

  // The part that crosses the middle of the window sets the sound.
  const parts = document.querySelectorAll("[data-place]");
  const watch = new IntersectionObserver((list) => {
    for (const e of list) {
      if (e.isIntersecting) { e.target.dataset.live = "1"; Sound.at(e.target.dataset.place); } else delete e.target.dataset.live;
    }
  }, { rootMargin: "-49% 0px -49% 0px" });
  for (const part of parts) watch.observe(part);
})();
