// The radio on a page of the site: the firmware's own core, the lists it carries, what's on the air as captions, and its screen once more on small
// displays. ../../../page/player.js does the work.
import { mountRadio, sleep } from "../../../page/player.js";
import program from "../radio/radio.wasm?url";
import plain from "../radio/plain.js?url";
import spanish from "../radio/es.lang?url";
import pack from "../../../lists/us.pack?url";
import { say } from "./say.js";

const get = async (address) => {
  const answer = await fetch(address);
  if (!answer.ok) throw new Error(`${address}: ${answer.status}`);
  return new Uint8Array(await answer.arrayBuffer());
};
// Everything at once, not one after the other.
const bytes = get(program), words = get(spanish);
/** The lists, for the radio and for the map. */
export const lists = get(pack);
for (const p of [bytes, words, lists]) p.catch(() => {});

// Browsers that don't run WebAssembly get the same program as plain JavaScript.
async function core() {
  try {
    return (await WebAssembly.instantiate(await bytes, {})).instance.exports;
  } catch {
    await new Promise((ok, no) => {
      const s = document.createElement("script");
      s.src = plain;
      s.onload = ok;
      s.onerror = no;
      document.head.append(s);
    });
    return globalThis.beowulfRadio();
  }
}

export const still = matchMedia("(prefers-reduced-motion: reduce)");
/** When somebody last pressed a key of the radio themselves. */
export let touched = -Infinity;

/** Turns the radio on. `heard(who, what)` and `keys(key, down)` are optional. */
export async function start({ heard = () => {} } = {}) {
  const stage = document.getElementById("stage"), captions = [...document.querySelectorAll("[data-caption]")], caps = [...document.querySelectorAll("[data-cap]")];
  const friend = document.getElementById("friend"), voice = document.getElementById("voice");
  const tell = (who, what, kind = "off") => {
    for (const c of captions) {
      c.dataset.kind = kind;
      c.querySelector("b").textContent = who;
      c.querySelector("span").textContent = what;
    }
    heard(who, what);
  };
  let radio;
  try {
    radio = await mountRadio(stage.querySelector(".radio"), {
      core,
      lists: await lists,
      words: await words,
      says: tell,
      touched: () => (touched = performance.now()),
      fingers: (key, down) => caps.forEach((c) => (c.dataset.cap === key || (c.dataset.cap === "arrows" && (key === "up" || key === "down"))) && c.classList.toggle("hit", down)),
      friends: (on) => friend?.classList.toggle("hit", on),
      voices: (on) => voice?.classList.toggle("hit", on),
      // The page's own keys stay the page's: arrows and space scroll it, unless one is at the radio.
      listens: () => stage.contains(document.activeElement),
    });
  } catch (error) {
    tell(say("This browser can't run the radio"), say("Please try another one, or a newer one."));
    throw error;
  }
  // On the Spanish pages the radio speaks Spanish, as long as nobody has set it up yet.
  if (document.documentElement.lang === "es" && !radio.info()[8]) hurry(radio, [["exit", 1150, 200], ["menu", 1150], ...Array(6).fill(["down"]), ["menu"], ["exit"]]);
  document.querySelectorAll("canvas[data-screen]").forEach((c) => radio.showOn(c));
  stage.radio = radio; // for scripts/test.mjs, and for whoever is curious
  return radio;
}

/** Steps like those of the examples, but in no time at all. */
function hurry(radio, steps) {
  const pass = (ms) => {
    for (; ms > 0; ms -= 100) radio.core.run(Math.min(ms, 100));
  };
  pass(2200);
  for (const [key, ms = 90, wait = 300] of steps) {
    radio.down(key);
    pass(ms);
    radio.up(key);
    pass(wait);
  }
}

/** Sets the radio up at a ZIP code, by its keys. True if nothing came in between. */
export async function goTo(radio, zip) {
  radio.stop();
  if (!radio.on()) {
    radio.knob();
    await sleep(2100);
  }
  const digits = [...String(zip).padStart(5, "0")].map((d) => [d, 90, 150]);
  // From the shop: the first questions. Later: the places, behind the lime key held down.
  if (radio.info()[8]) return radio.steps([["exit", 1150, 250], ["band", 1150, 450], ["menu", 90, 450], ["exit", 90, 450], ...digits, [() => {}, 0, 250], ["menu", 90, 500]]);
  radio.fresh();
  await sleep(1900);
  return radio.steps([["band", 90, 450], ...digits, [() => {}, 0, 250], ["menu", 90, 500]]);
}
