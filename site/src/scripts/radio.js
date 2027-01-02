// The radio on a page of the site: the firmware's own core, the lists it carries, what's on the air as captions, and its screen once more on small
// displays. ../radio/player.js does the work.
import { mountRadio, sleep } from "../radio/player.js";
import program from "../radio/radio.wasm?url";
import plain from "../radio/plain.js?url";
import languages from "../radio/languages.pack?url";
import exams from "../radio/exams.pack?url";
import pack from "../radio/us.pack?url";
import near from "../radio/safety.pack?url";
import { languages as numbers } from "../radio/made.json";
import { say } from "./say.js";

// Three times, before it gives up: a line may be bad for a moment.
const get = async (address, again = 2) => {
  try {
    return await load(address);
  } catch (error) {
    if (!again) throw Object.assign(error, { lost: true });
    await sleep(1200);
    return get(address, again - 1);
  }
};
const load = async (address) => {
  // All of it is the site's own, so these two change only one thing: every browser, Safari too, takes what the page has preloaded (src/components/Radio.astro) and doesn't load it twice.
  const answer = await fetch(address, { mode: "no-cors", credentials: "include" });
  if (!answer.ok) throw new Error(`${address}: ${answer.status}`);
  return new Uint8Array(await answer.arrayBuffer());
};
// Everything at once, not one after the other.
const bytes = get(program), words = get(languages);
/** The lists, for the radio and for the map. */
export const lists = get(pack);
for (const p of [bytes, words, lists]) p.catch(() => {});

// Browsers that don't run WebAssembly get the same program as plain JavaScript.
async function core() {
  try {
    return native((await WebAssembly.instantiate(await bytes, {})).instance.exports);
  } catch {
    await new Promise((ok, no) => {
      const s = document.createElement("script");
      s.src = plain;
      s.onload = ok;
      s.onerror = () => no(Object.assign(new Error(plain), { lost: true }));
      document.head.append(s);
    });
    return native(globalThis.beowulfRadio());
  }
}

// A new radio asks for the language first. Here its list begins with the page's own, as far as the radio speaks that. And it's a radio of its own in every language, so that nobody
// finds a German one on the English pages.
const code = document.documentElement.lang.slice(0, 2), number = numbers[code] ?? 0, shelf = number ? `beowulf.${code}.` : "beowulf.";
const native = (program) => ({
  ...program,
  turn_on() {
    const settings = new Uint8Array(program.memory.buffer, program.chip_at() + program.settings_at(), 16_384);
    if (number && settings.every((b) => b === 255)) program.language(number);
    program.turn_on();
  },
});

const HOLD = 1150;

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
      // Without them it speaks English, in small letters.
      words: await words.catch(() => null),
      keeps: shelf,
      tongue: number,
      says: tell,
      touched: () => (touched = performance.now()),
      fingers: (key, down) => caps.forEach((c) => (c.dataset.cap === key || (c.dataset.cap === "arrows" && (key === "up" || key === "down"))) && c.classList.toggle("hit", down)),
      friends: (on) => friend?.classList.toggle("hit", on),
      voices: (on) => voice?.classList.toggle("hit", on),
      // The page's own keys stay the page's: arrows and space scroll it, unless one is at the radio.
      listens: () => stage.contains(document.activeElement),
    });
  } catch (error) {
    if (error?.lost) tell(say("The radio didn't get here"), say("Please check your connection, and load the page again."));
    else tell(say("This browser can't run the radio"), say("Please try another one, or a newer one."));
    throw error;
  }
  // Set up by its ZIP code on an earlier page: then the questions behind it aren't asked again.
  if (note() && radio.info()[8] && radio.core.answer_questions(0)) radio.skip(2100);
  document.querySelectorAll("canvas[data-screen]").forEach((c) => radio.showOn(c));
  // The questions of the license exams come afterwards: the radio doesn't wait for what only a few open. The practice looks for them each time.
  radio.questions = get(exams).then((all) => {
    const { memory, chip_at, exams_at } = radio.core, at = chip_at() + exams_at();
    new Uint8Array(memory.buffer, at, all.length).set(all);
  }).catch(() => {});
  // And so does who's around of police, fire and towns: that's half a megabyte, and only one of ten groups.
  radio.around = get(near).then((all) => {
    radio.nearby(all);
    return all;
  }).catch(() => null);
  stage.radio = radio; // for scripts/test.mjs, and for whoever is curious
  return radio;
}

/** Whether it was this page that has answered the first questions, and that it has. */
function note(done) {
  try {
    if (done) localStorage.setItem(shelf + "placed", "1");
    return localStorage.getItem(shelf + "placed") !== null;
  } catch {
    return false;
  }
}

/** Sets the radio up at a ZIP code, by its keys. True if nothing came in between. */
export async function goTo(radio, zip) {
  radio.own();
  if (!radio.on()) {
    radio.knob();
    await sleep(2100);
  }
  const digits = [...String(zip).padStart(5, "0")].map((d) => [d, 90, 150]);
  // Later: the places, behind the lime key held down, and there the new code goes over the old one. From the shop: the first questions, language, use, and then this one.
  if (radio.info()[8]) return radio.steps([["exit", HOLD, 250], ["band", HOLD, 450], ...digits, [() => {}, 0, 250], ["menu", 90, 500]]);
  radio.fresh();
  radio.own();
  note(true);
  await sleep(1900);
  // Everything it can be for: family is ticked already, ham radio and listening aren't.
  const tick = [["down", 90, 170], ["menu", 90, 170]];
  return radio.steps([["menu", 90, 450], ...tick, ...tick, ["band", 90, 450], ...digits, [() => {}, 0, 250], ["menu", 90, 500]]);
}
