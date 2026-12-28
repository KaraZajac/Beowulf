// The front page: the radio acts out what one reads, and sets itself up at the visitor's place.
import { lists, goTo, start, still, touched } from "./radio.js";
import { read } from "./lists.js";
import { around, drawMap, find } from "./map.js";
import { EXAMPLES, press } from "../radio/player.js";
import { small } from "./mini.js";
import { say } from "./say.js";

// One more than the player brings along: a ham channel, its options, the extras, and the first of them.
EXAMPLES.band = [say("See the band"), () => [["exit", 1150, 250], ["band"], ["2"], ["1", 90, 1100], ["menu"], ...Array(3).fill(["up", 90, 330]), ["menu"], ["menu"]]];

const $ = (q) => document.querySelector(q), all = (q) => [...document.querySelectorAll(q)];
let zip = 60601, map = null, current = null;

// The radio and its lists take a moment to load. The field works at once, and what's typed meanwhile isn't lost.
const loading = Promise.all([start(), lists.then(read)]);

// ---- Where are you? Five boxes, as on the radio.
const form = $("#zip"), field = $("#zip input"), boxes = all("#zip i"), told = $("#zip output"), near = $("#near");
const show = () => {
  const s = field.value;
  boxes.forEach((b, i) => {
    b.textContent = s[i] ?? "";
    b.classList.toggle("here", document.activeElement === field && i === Math.min(s.length, 4));
  });
};
let asked = 0;
const setUp = async (code, from = "") => {
  const mine = ++asked;
  told.textContent = "";
  if (from !== "map") field.blur();
  const [radio, known] = await loading;
  if (mine !== asked) return; // somebody has typed another one meanwhile
  const i = find(known, code);
  if (i < 0) {
    told.textContent = say("The radio knows no ZIP code that begins with {digits}.", { digits: String(code).padStart(5, "0").slice(0, 3) });
    return;
  }
  zip = known.zips.codes[i];
  const name = String(zip).padStart(5, "0");
  field.value = name;
  show();
  map?.put(zip);
  near.querySelector("h3").textContent = say("Around {zip}, {state}", { zip: name, state: known.zips.states[i] });
  near.querySelector("dl").replaceChildren(...around(known, i).flatMap(([what, it]) => {
    const dt = document.createElement("dt"), dd = document.createElement("dd");
    dt.textContent = what;
    dd.textContent = it;
    return [dt, dd];
  }));
  near.hidden = false;
  current = null;
  goTo(radio, zip);
};
field.addEventListener("input", () => {
  field.value = field.value.replace(/\D/g, "").slice(0, 5);
  told.textContent = "";
  show();
  if (field.value.length === 5) setUp(+field.value);
});
for (const e of ["focus", "blur"]) field.addEventListener(e, show);
form.addEventListener("submit", (e) => {
  e.preventDefault();
  if (field.value.length === 5) setUp(+field.value);
  else {
    told.textContent = say("A ZIP code has five digits.");
    field.focus();
  }
});
// A browser may have filled it in before this script came, or kept it from the last visit.
if (field.value.length === 5) setUp(+field.value);
else show();

const [radio, known] = await loading;

// ---- The map, once somebody gets near it.
const mapBox = $("#map");
new IntersectionObserver(([e], watch) => {
  if (!e.isIntersecting) return;
  watch.disconnect();
  map = drawMap(mapBox, known, { still: still.matches, pick: (code) => setUp(code, "map") });
  if (!near.hidden) map.put(zip);
  all("#layers input").forEach((box) => {
    map.show(box.value, box.checked);
    box.addEventListener("change", () => map.show(box.value, box.checked));
  });
  mapBox.classList.add("drawn");
}, { rootMargin: "600px" }).observe(mapBox);

// ---- The stories. Each one has an example, and the radio plays it when one gets there.
let waits = 0;
const play = async (button) => {
  const name = button.dataset.example, story = button.closest(".story");
  all("[data-example].on").forEach((b) => b.classList.remove("on"));
  button.classList.add("on");
  const through = await radio.play(name, zip);
  if (through && !story?.querySelector(".on:not([data-example=" + name + "])")) button.classList.remove("on");
};
all("[data-example]").forEach((b) => b.addEventListener("click", () => {
  current = b.closest(".story");
  play(b);
}));
press($("#friend"), () => { radio.interrupt(); radio.friend(true); }, () => radio.friend(false));

const middle = new IntersectionObserver((seen) => {
  for (const e of seen) {
    e.target.classList.toggle("now", e.isIntersecting);
    if (!e.isIntersecting || e.target === current) continue;
    current = e.target;
    clearTimeout(waits);
    // Nobody is interrupted who plays with the radio, and whoever scrolls past sees nothing begin.
    waits = setTimeout(() => {
      if (current === e.target && !still.matches && !document.hidden && performance.now() - touched > 20_000 && document.activeElement !== field) play(e.target.querySelector("[data-example]"));
    }, 550);
  }
}, { rootMargin: "-46% 0px -46% 0px" });
all(".story[data-plays]").forEach((s) => middle.observe(s));

small();
