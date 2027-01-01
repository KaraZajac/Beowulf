// Numbers the pages name. They come from the lists in the radio, not from anybody's memory.
import made from "../radio/made.json";
import screens from "../radio/screens.json";
import { later, ON_RADIOS, RELEASED, UNTRIED } from "./stage.js";

export { made };
/** The address of one of the radio's screens (scripts/screens.mjs). The pages in other languages get theirs from the folder beside it. */
export const screen = (name) => {
  if (!screens.names.includes(name) && !later) throw new Error(`no picture ${name}`);
  return `/screens/en/${name}.png?v=${screens.version}`;
};
export const lists = made.lists;
/** The version on the site is newer than the one that real radios have. */
export const newer = made.version !== ON_RADIOS && !!UNTRIED.size;
/** Or than the release on GitHub. */
export const ahead = made.version !== RELEASED && !!UNTRIED.size;
export const many = (n) => n.toLocaleString("en-US");
export const megabytes = ((lists.bytes + lists.safety.bytes) / 1024 / 1024).toFixed(1); // 1.0
export const day = (iso) => new Date(iso + "T12:00:00Z").toLocaleDateString("en-US", { year: "numeric", month: "long", day: "numeric", timeZone: "UTC" });
export const SOURCE = "https://github.com/KaraZajac/Beowulf";
export const RELEASE = `${SOURCE}/releases/latest`;
