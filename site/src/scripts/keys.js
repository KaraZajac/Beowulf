// The page of the keys: every button presses the real one.
import { start } from "./radio.js";
import { small } from "./mini.js";

const radio = await start();
small();

const ready = async (radio) => {
  radio.stop();
  if (!radio.on()) {
    radio.knob();
    await wait(2100);
  }
  // The questions of the first start are answered, or no key would do what it says here.
  if (radio.core.answer_questions(60601)) await wait(2100);
};
const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));

document.querySelectorAll("[data-press]").forEach((b) => b.addEventListener("click", async () => {
  await ready(radio);
  const key = b.dataset.press, hold = "hold" in b.dataset;
  // Without a repeater's channel, holding VFO/MR has nothing to show.
  if (key === "vfo" && hold) await radio.steps([["exit", 1150, 250], ["band", 90, 300], ["2", 90, 300], ["4", 90, 700]]);
  radio.steps([[key, hold ? (key === "ptt" ? 2200 : 1150) : 90, 300]]);
}));
document.querySelectorAll("[data-group]").forEach((b) => b.addEventListener("click", async () => {
  await ready(radio);
  radio.steps([["exit", 1150, 250], ["band", 90, 500], [b.dataset.group, 90, 300]]);
}));
