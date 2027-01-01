// Takes the radio into the site: what page/build.sh made of the firmware's core, as files a browser can load one by one, and what runs and draws it in ../page.
//   ../page/build.sh && python3 ../install/build.py && node scripts/take.mjs && node scripts/screens.mjs
// Run it when a new version is out. Everything is taken at once: the player, the program and its words only fit each other, and ../page is already at work on the next version
// while the site shows the one people can have.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { nearest, read } from "../src/scripts/lists.js";

const root = path.join(import.meta.dirname, "../.."), to = path.join(import.meta.dirname, "../src/radio");
const git = (...a) => execFileSync("git", ["-C", root, ...a], { encoding: "utf8" }).trim();
const built = (file, what) => fs.readFileSync(path.join(root, "page/build", file), "utf8").match(what)[1];
const packed = (file, name) => Buffer.from(built(file, new RegExp(`window\\.${name} = "([^"]+)"`)), "base64");

// The parts of the project the program is made of, and those that are taken as they are.
const SOURCES = ["firmware/core", "firmware/languages", "firmware/exam", "page/src", "page/Cargo.lock", "lists/us.pack", "lists/safety.pack"];
const PARTS = ["page/player.js", "page/radio.html", "page/radio.css", "page/beside.js", "page/beside.css", "lists/us.pack", "lists/safety.pack"];
// The pictures of the apps, as the radio has them: a name, a color, and twelve rows of twelve dots.
const icons = [...fs.readFileSync(path.join(root, "firmware/core/src/ui/icons.txt"), "utf8").matchAll(/^(\w+) ([0-9A-F]{6})\n((?:[.x]{12}\n){12})/gm)]
  .map(([, name, color, rows]) => ({ name, color, rows: rows.trim().split("\n") }));
if (icons.length < 15) throw new Error("the drawings of the apps look different: firmware/core/src/ui/icons.txt");
const dirty = git("status", "--porcelain", "--", ...SOURCES, ...PARTS);
if (dirty) throw new Error(`commit these first, so that the site can say what it shows:\n${dirty}`);

const files = {
  "radio.wasm": packed("radio.js", "BEOWULF"),
  "languages.pack": packed("lists.js", "LANGUAGES"),
  "exams.pack": packed("lists.js", "EXAMS"),
  "plain.js": fs.readFileSync(path.join(root, "page/build/plain.js")),
  "icons.json": Buffer.from(JSON.stringify(icons, null, 1) + "\n"),
};
const pack = fs.readFileSync(path.join(root, "lists/us.pack"));
if (!pack.equals(packed("lists.js", "LISTS"))) throw new Error("page/build is older than lists/us.pack: run page/build.sh");
// Police, fire and towns: how many there are each square says of its own (../../docs/LISTS.md).
const near = fs.readFileSync(path.join(root, "lists/safety.pack"));
if (!near.equals(packed("lists.js", "SAFETY"))) throw new Error("page/build is older than lists/safety.pack: run page/build.sh");
const stations = Array.from({ length: near.readUInt16LE(8) }, (_, i) => near.readUInt16LE(near.readUInt32LE(40) + 7 * i + 5)).reduce((a, b) => a + b, 0);
if (!fs.readFileSync(path.join(root, "page/build/player.js")).equals(fs.readFileSync(path.join(root, "page/player.js")))) throw new Error("page/build is older than page/player.js: run page/build.sh");
fs.mkdirSync(to, { recursive: true });
for (const [name, bytes] of Object.entries(files)) fs.writeFileSync(path.join(to, name), bytes);
for (const f of PARTS) fs.copyFileSync(path.join(root, f), path.join(to, path.basename(f)));
// The page that installs it is one file with everything in it, and stays as it is.
fs.mkdirSync(path.join(import.meta.dirname, "../public/installer"), { recursive: true });
fs.copyFileSync(path.join(root, "install/build/index.html"), path.join(import.meta.dirname, "../public/installer/index.html"));

const l = read(new Uint8Array(pack));
// How many repeaters each state has: that of the nearest ZIP code, which is right but for a few at a border.
const states = {};
for (let i = 0; i < l.repeaters.at.length; i++) {
  const [[z]] = nearest(l.zips, l.repeaters.xy[2 * i], l.repeaters.xy[2 * i + 1]);
  states[l.zips.states[z]] = (states[l.zips.states[z]] ?? 0) + 1;
}
// What the file of the license exams says about each of them (firmware/core/src/exam.rs), and how many of the official questions aren't in it, because they need a drawing.
const questions = files["exams.pack"], words = (at, n) => questions.toString("latin1", at, at + n).split("\0")[0];
const exams = Array.from({ length: questions[5] }, (_, i) => {
  const at = 8 + 40 * i, name = words(at + 10, 12), [, month, year] = words(at + 22, 16).match(/-(\d+)\/(\d+)$/);
  return {
    name,
    questions: questions.readUInt16LE(at + 4),
    drawings: fs.readFileSync(path.join(root, `firmware/exam/${name.toLowerCase()}.txt`), "utf8").match(/^\w{5} [A-D] \*$/gm).length,
    asks: questions[at + 1],
    passes: questions[at + 2],
    // The last day of that month.
    until: new Date(Date.UTC(year, month, 0)).toISOString().slice(0, 10),
  };
});
const made = {
  version: fs.readFileSync(path.join(root, "firmware/Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)[1],
  commit: git("log", "-1", "--format=%H", "--", ...SOURCES),
  date: git("log", "-1", "--format=%cs", "--", ...SOURCES),
  lists: {
    date: String(l.date).replace(/^(\d{4})(\d\d)(\d\d)$/, "$1-$2-$3"),
    bytes: l.size,
    zips: l.zips.codes.length,
    repeaters: l.repeaters.at.length,
    airports: l.airports.at.length,
    weather: l.weather.at.length,
    fm: l.music.at.length,
    emergency: pack[6],
    safety: { stations, frequencies: near.readUInt16LE(10), bytes: near.length, date: String(near.readUInt32LE(16)).replace(/^(\d{4})(\d\d)(\d\d)$/, "$1-$2-$3") },
    states: Object.fromEntries(Object.entries(states).sort((a, b) => b[1] - a[1])),
  },
  exams,
  // Their numbers in the radio's program. They stay the same for good.
  languages: JSON.parse(built("lists.js", /LANGUAGE_NUMBERS = (\{[^}]+\})/)),
  sha256: Object.fromEntries(Object.entries(files).map(([n, b]) => [n, createHash("sha256").update(b).digest("hex")])),
};
fs.writeFileSync(path.join(to, "made.json"), JSON.stringify(made, null, 2) + "\n");
console.log(`took the radio of ${made.date}, ${made.commit.slice(0, 7)}, version ${made.version}:`, Object.entries(files).map(([n, b]) => `${n} ${b.length}`).join(", "));
