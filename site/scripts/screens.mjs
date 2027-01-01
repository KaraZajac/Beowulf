// Photographs the radio's screen for the pages: the firmware's own core, run here as fast as the computer can. Its 160 by 128 dots, each one four times as large, so that
// the browser can shrink them without losing any.
//   node scripts/screens.mjs [NAME ...]        after scripts/take.mjs
// In every language that the site and the radio have in common: public/screens/de/first.png is what the German pages show. Which one a page gets is decided when the site's
// languages are made ("pictures" in their site.json); without that it's the English one.
import fs from "node:fs";
import { createHash } from "node:crypto";
import path from "node:path";
import zlib from "node:zlib";
import made from "../src/radio/made.json" with { type: "json" };
import icons from "../src/radio/icons.json" with { type: "json" };

const here = path.join(import.meta.dirname, "../src/radio"), to = path.join(import.meta.dirname, "../public/screens");
const file = (f) => fs.readFileSync(path.join(here, f));
const LANGUAGES = ["en", "es", "fr", "de", "uk", "ru", "zh", "pt", "ja"];
const CODE = { star: 10, hash: 11, menu: 12, exit: 13, up: 14, down: 15, vfo: 16, ab: 17, band: 18, side: 19, torch: 20 };
const program = await WebAssembly.compile(file("radio.wasm")), pack = file("us.pack"), near = file("safety.pack");

function radio(language) {
  const r = new WebAssembly.Instance(program, {}).exports;
  const put = (at, b) => new Uint8Array(r.memory.buffer, r.chip_at() + at, b.length).set(b);
  r.chip_at();
  put(r.lists_at(), pack);
  put(r.safety_at(), near);
  put(r.languages_at(), file("languages.pack"));
  put(r.exams_at(), file("exams.pack"));
  if (language !== "en") r.language(made.languages[language]);
  r.turn_on();
  const x = {
    core: r,
    run(ms) { for (let t = 0; t < ms; t += 16) r.run(16); return x; },
    info: () => new Int32Array(r.memory.buffer, r.info(), 16),
    steps(...all) {
      for (const [k, ms = 90, wait = 620] of all) {
        if (typeof k === "function") { k(); x.run(wait); continue; }
        k === "ptt" ? r.talk(1) : r.key(CODE[k] ?? +k);
        x.run(ms);
        k === "ptt" ? r.talk(0) : r.key(255);
        x.run(wait);
      }
      return x;
    },
    // Until it is so, at most a minute.
    until(what) { for (let t = 0; t < 60_000 && !what(x.info()); t += 100) x.run(100); return x; },
    // The best moment of the next half minute: the one with the most dots of this color in the upper part of the screen.
    best([red, green, blue]) {
      const s = () => new Uint8Array(r.memory.buffer, r.screen(), 160 * 128 * 4);
      let most = -1;
      for (let t = 0; t < 30_000; t += 50) {
        x.run(50);
        let n = 0;
        for (let a = 160 * 16 * 4, b = s(); a < 160 * 78 * 4; a += 4) n += b[a] === red && b[a + 1] === green && b[a + 2] === blue;
        if (n > most) (most = n, x.kept = png(r));
      }
      return x;
    },
    zip(code) { x.run(2200); r.answer_questions(code); return x.run(2200); },
    // So many questions of each license exam are known already: a sector for each, with the sum of its questions and then a bit for every one of them, 0 for those one knows.
    knows(...many) {
      const exams = file("exams.pack");
      many.forEach((n, i) => put(0x1A6000 + 4096 * i, [...exams.subarray(14 + 40 * i, 16 + 40 * i), ...Array.from({ length: n >> 3 }, () => 0), 0xFF << (n & 7) & 0xFF]));
      return x;
    },
  };
  return x;
}

const K = 4;
function png(r) {
  const w = 160 * K, h = 128 * K, s = new Uint8Array(r.memory.buffer, r.screen(), 160 * 128 * 4), raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0, o = 0; y < h; y++) {
    o++;
    for (let x = 0; x < w; x++) { const a = (Math.floor(y / K) * 160 + Math.floor(x / K)) * 4; raw[o++] = s[a]; raw[o++] = s[a + 1]; raw[o++] = s[a + 2]; }
  }
  const part = (name, data) => {
    const body = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0); body.copy(out, 4); out.writeUInt32BE(zlib.crc32(body), body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13); head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 2;
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), part("IHDR", head), part("IDAT", zlib.deflateSync(raw, { level: 9 })), part("IEND", Buffer.alloc(0))]);
}

const HOLD = 1150, digits = (s) => [...s].map((d) => [d, 90, 170]), again = (n, s) => Array(n).fill(s);
// The orange key, and down to an app. On a ham channel, unless another one was chosen before.
const app = (x, name) => x.steps(["vfo", 90, 500], ...again(icons.findIndex((i) => i.name === name), ["down", 90, 330]));
const extra = (x, name) => app(x.steps(["band"], ["2"], ["1", 90, 1500]), name);
const HAM = [["band"], ["2"], ["1", 90, 1500], ["ptt", 90, 1800], ["menu", 90, 900], ["down"], ["menu", 90, 900], ["exit", 90, 900]];
// A letter with the number keys, as on an old telephone, and a call sign that nobody can have: after the digit it begins with X.
const press = (key, times) => [...again(times - 1, [key, 90, 160]), [key, 90, 1300]];
const CALL = [["menu", HOLD], ...again(3, ["up"]), ["menu", 90, 900], ...press("9", 1), ...press("7", 5), ...press("9", 2), ...press("9", 3), ...press("9", 4), ["menu", 90, 900], ["exit", HOLD, 400]];
const SCREENS = {
  first: (x) => x.run(2200),
  uses: (x) => x.run(2200).steps(["menu", 90, 900]),
  where: (x) => x.run(2200).steps(["menu"], ["band"], ...digits("98101")),
  near: (x) => x.run(2200).steps(["menu"], ["band"], ...digits("98101"), ["menu", 90, 900]),
  everyone: (x) => x.zip(98101).steps(["band"], ["1"], ["side"]).best([0xb4, 0xbe, 0xff]),
  match: (x) => { x.zip(98101).steps(["band"], ["1"], ["menu"], ["up"], ["menu", 90, 1300]); x.core.friend(14, 7); x.run(3400); x.core.friend(0, 0); return x.run(300); },
  music: (x) => x.zip(98101).steps(["band"], ["5"], ["up"], ["up"]).run(900),
  storm: (x) => { x.zip(98101).steps(["band"], ["1"], ["menu", HOLD], ...again(5, ["up"]), ["menu", 90, 900], ["exit"]); x.core.storm(); return x.until((i) => i[1] === 14).run(1500); },
  repeater: (x) => { x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500]); x.core.somebody_talks(); return x.run(1500); },
  help: (x) => x.zip(98101).steps(["band"], ["8"], ...again(4, ["torch", 90, 180]), ["torch", 90, 1500]),
  alarm: (x) => x.zip(98101).steps(["band"], ["8"], ...again(4, ["torch", 90, 180]), ["torch", 90, 1500], ["menu", 90, 1500]),
  rules: (x) => x.zip(98101).steps(["band"], ["1"], ["5"], ["ptt", 900, 700]),
  ask: (x) => x.zip(98101).steps(["band"], ["1"], ["5"], ["ptt", 900, 700], ["menu", 90, 900]),
  elsewhere: (x) => { x.zip(60601).steps(["exit", HOLD, 3200]); x.core.turn_off(); x.run(300); x.core.drive(53202); x.core.turn_on(); return x.run(14_000); },
  groups: (x) => x.zip(98101).steps(["band", 90, 900]),
  frequency: (x) => x.zip(98101).steps(["band"], ["1"], ["vfo", HOLD], ...digits("146520")),
  // Somebody whom no list knows, and which tone they have.
  tone: (x) => x.zip(98101).steps(["band"], ["1"], ["vfo", HOLD], ...digits("146595")).until((i) => i[1] > 0).run(1500),
  // Digital voices: one that everybody may hear, and one that's encrypted. Both are made up, in ../page/src/lib.rs.
  digital: (x) => x.zip(98101).steps(["band"], ["1"], ["vfo", HOLD], ...digits("860625")).until((i) => i[1] > 0).run(700),
  secret: (x) => x.zip(98101).steps(["band"], ["1"], ["vfo", HOLD], ...digits("860550")).until((i) => i[1] > 0).run(700),
  sense: (x) => x.zip(98101).steps(["band"], ["1"], ["band"], ["0"]).until((i) => i[1] > 0).run(250),
  // The groups, as they look when one gets there. Nobody talks, so that they look alike.
  family: (x) => x.zip(98101).steps(["band"], ["1"], ["1", 90, 200], ["5", 90, 900]),
  ham: (x) => x.zip(98101).steps(["band"], ["2"], ["hash", 90, 900]),
  weather: (x) => x.zip(98101).steps(["star"]).until((i) => i[1] > 0).run(700),
  aircraft: (x) => x.zip(98101).steps(["band"], ["4"], ["hash", 90, 900]),
  boats: (x) => x.zip(98101).steps(["band"], ["6", 90, 900]),
  trains: (x) => x.zip(98101).steps(["band"], ["7", 90, 900]),
  // The list, and one of them with dozens of channels, while the radio looks through them.
  police: (x) => x.zip(98101).steps(["band"], ["8"], ["hash", 90, 900]),
  station: (x) => x.zip(98101).steps(["band"], ["8"], ["up"], ["up", 90, 1700]),
  // A repeater, kept: "Keep in Mine" is the last of its options but one.
  mine: (x) => x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500], ["menu"], ["up"], ["up"], ["menu", 90, 2600], ["exit", HOLD, 400], ["band"], ["9", 90, 1200]),
  places: (x) => x.zip(98101).steps(["band", HOLD, 900]),
  // What's fetched from the memory chip.
  apps: (x) => x.zip(98101).steps(["band"], ["2"], ["1", 90, 1500], ["vfo", 90, 900]),
  // The first of the fifteen has happened: somebody was heard at the weather station. The mark is at the next one.
  steps: (x) => extra(x.zip(98101), "steps").steps(["menu", 90, 900], ["menu", 90, 900], ["menu", 90, 6000], ["menu", 90, 900]),
  words: (x) => extra(x.zip(98101).steps(...HAM, ...CALL), "phrases").steps(["menu", 90, 900], ["menu", 90, 900], ["menu", 90, 900]),
  lingo: (x) => extra(x.zip(98101), "lingo").steps(["menu", 90, 700], ["7", 90, 400], ["7", 90, 400], ...again(7, ["down", 90, 170]), ["menu", 90, 700]),
  spelling: (x) => extra(x.zip(98101), "spell").steps(["menu", 90, 900], ["5", 90, 160], ["5", 90, 1300], ["2", 90, 1300], ["8", 90, 1300], ["3", 90, 160], ["3", 90, 1500]),
  band: (x) => extra(x.zip(98101), "band").steps(["menu", 90, 700]).best([0xa4, 0xe2, 0xa4]),
  calls: (x) => extra(x.zip(98101).steps(["band"], ["1"], ["up", HOLD, 45_000], ["exit", HOLD, 400]), "calls").steps(["menu", 90, 900]),
  mychannels: (x) => { x.zip(98101); for (const n of ["4", "6", "8"]) x.steps(["band"], ["2"], [n, 90, 1500], ["menu"], ["up"], ["up"], ["menu", 90, 2600], ["exit", HOLD, 400]); return extra(x, "edit").steps(["menu", 90, 900], ["menu", 90, 900]); },
  message: (x) => extra(x.zip(98101).steps(...HAM), "texts").steps(["menu", 90, 900], ...again(4, ["7", 90, 160]), ["2", 90, 330], ["6", 90, 1300], ["menu", 90, 1300], ["menu", 90, 900], ...again(4, ["down", 90, 500]), ["menu", 90, 9000]),
  morse: (x) => extra(x.zip(98101), "sideband").steps(["menu", 90, 1100], ["menu", 90, 44_000]),
  // Somebody has hidden a transmitter: ten seconds they turn around, then they walk to it.
  find: (x) => { extra(x.zip(98101), "finder").steps(["menu", 90, 1100]); x.core.hide(); return x.run(21_000); },
  hide: (x) => extra(x.zip(98101).steps(...HAM, ...CALL), "hide").steps(["menu", 90, 1100], ["menu", 90, 2200]),
  // Two letters are new, and then the first questions.
  learn: (x) => extra(x.zip(98101), "learn").steps(["menu", 90, 2600], ...again(4, ["2", 90, 3000])),
  // First which exam, and behind each one how much of it one knows. Then a question: which one depends on the moment, and at this one it's short enough to be seen with all of its answers.
  exams: (x) => extra(x.zip(98101).knows(312, 87, 0), "exam").steps(["menu", 90, 900]),
  practice: (x) => extra(x.zip(98101), "exam").steps(["menu", 90, 1476], ["menu", 90, 3500]),
  quiet: (x) => app(x.zip(98101).steps(["band"], ["1"], ["5", 90, 1100]), "quiet").steps(["menu", 90, 75_000]),
  share: (x) => app(x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500]), "share").steps(["menu", 90, 1500]),
  options: (x) => x.zip(98101).steps(["band"], ["1"], ["1", 90, 200], ["5", 90, 900], ["menu", 90, 900]),
  settings: (x) => x.zip(98101).steps(["menu", HOLD, 900]),
  code: (x) => x.zip(98101).steps(["band"], ["1"], ["1", 90, 200], ["5", 90, 900], ["menu"], ["menu"], ...again(7, ["up", 90, 120]), [() => {}, 0, 500]),
  // Six channels on the list behind the blue key: two families, a calling channel, two repeaters and the weather. Red closes what the radio says about each one.
  favorites: (x) => {
    x.zip(98101);
    for (const [group, ...number] of [["1", "1", "5"], ["1", "7"], ["2", "1"], ["2", "4"], ["2", "6"], ["3"]])
      x.steps(["band"], [group, 90, 900], ...number.map((k, i) => [k, 90, i + 1 < number.length ? 160 : 1500]), ["ab", HOLD, 700], ["exit", 90, 400]);
    return x.steps(["ab", 90, 900], ["down", 90, 500], ["down", 90, 500], ["down", 90, 900]);
  },
  talking: (x) => { x.zip(98101).steps(["band"], ["1"], ["5"], ["ptt", 900, 700], ["menu", 90, 900], ["menu", 90, 900]); x.core.talk(1); return x.run(1500); },
  tones: (x) => { x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500], ["ptt", 90, 1800], ["menu", 90, 900], ["down"], ["menu", 90, 900], ["exit", 90, 900]); x.core.talk(1); x.run(500);
    for (const k of ["1", "4", "6"]) { x.core.key(CODE[k] ?? +k); x.run(220); x.core.key(255); x.run(200); } return x; },
};

const only = process.argv.slice(2), sum = createHash("sha256");
if (!only.length) fs.rmSync(to, { recursive: true, force: true });
for (const language of LANGUAGES) {
  fs.mkdirSync(path.join(to, language), { recursive: true });
  for (const [name, act] of Object.entries(SCREENS)) {
    const f = path.join(to, language, name + ".png");
    if (!only.length || only.includes(name)) {
      const x = radio(language);
      act(x);
      fs.writeFileSync(f, x.kept ?? png(x.core));
    }
    sum.update(fs.readFileSync(f));
  }
}
// The pictures keep their names when they change, so their addresses carry this.
fs.writeFileSync(path.join(here, "screens.json"), JSON.stringify({ version: sum.digest("hex").slice(0, 8), names: Object.keys(SCREENS) }, null, 2) + "\n");
console.log(Object.keys(SCREENS).length, "screens in", LANGUAGES.length, "languages in", path.relative(process.cwd(), to));
