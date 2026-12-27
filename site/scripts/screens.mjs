// Photographs the radio's screen for the pages: the firmware's own core, run here as fast as the computer can. Its 160 by 128 dots, each one four times as large, so that
// the browser can shrink them without losing any.
//   node scripts/screens.mjs [NAME ...]        after scripts/take.mjs
// Twice: in English, and in Spanish for the Spanish pages (screens/es).
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const here = path.join(import.meta.dirname, "../src/radio"), to = path.join(here, "screens");
const file = (f) => fs.readFileSync(path.join(here, f));
const CODE = { star: 10, hash: 11, menu: 12, exit: 13, up: 14, down: 15, vfo: 16, ab: 17, band: 18, side: 19, torch: 20 };
const program = await WebAssembly.compile(file("radio.wasm")), pack = fs.readFileSync(path.join(here, "../../../lists/us.pack"));

function radio() {
  const r = new WebAssembly.Instance(program, {}).exports;
  const put = (at, b) => new Uint8Array(r.memory.buffer, r.chip_at() + at, b.length).set(b);
  r.chip_at();
  put(r.lists_at(), pack);
  put(r.languages_at(), file("es.lang"));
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
const SCREENS = {
  first: (x) => x.run(2200),
  where: (x) => x.run(2200).steps(["band"], ...digits("98101")),
  near: (x) => x.run(2200).steps(["band"], ...digits("98101"), ["menu", 90, 900]),
  everyone: (x) => x.zip(98101).steps(["band"], ["1"], ["side"]).best([0xb4, 0xbe, 0xff]),
  match: (x) => { x.zip(98101).steps(["band"], ["1"], ["menu"], ["up"], ["menu", 90, 1300]); x.core.friend(14, 7); x.run(3400); x.core.friend(0, 0); return x.run(300); },
  music: (x) => x.zip(98101).steps(["band"], ["5"], ["up"], ["up"]).run(900),
  storm: (x) => { x.zip(98101).steps(["band"], ["1"], ["menu", HOLD], ...again(5, ["down"]), ["menu", 90, 900], ["exit"]); x.core.storm(); return x.until((i) => i[1] === 14).run(1500); },
  repeater: (x) => { x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500]); x.core.somebody_talks(); return x.run(1500); },
  help: (x) => x.zip(98101).steps(["band"], ["8"], ...again(4, ["torch", 90, 180]), ["torch", 90, 1500]),
  alarm: (x) => x.zip(98101).steps(["band"], ["8"], ...again(4, ["torch", 90, 180]), ["torch", 90, 1500], ["menu", 90, 1500]),
  rules: (x) => x.zip(98101).steps(["band"], ["1"], ["5"], ["ptt", 900, 700]),
  ask: (x) => x.zip(98101).steps(["band"], ["1"], ["5"], ["ptt", 900, 700], ["menu", 90, 900]),
  elsewhere: (x) => { x.zip(60601).steps(["exit", HOLD, 3200]); x.core.turn_off(); x.run(300); x.core.drive(53202); x.core.turn_on(); return x.run(14_000); },
  groups: (x) => x.zip(98101).steps(["band", 90, 900]),
  frequency: (x) => x.zip(98101).steps(["band"], ["1"], ["vfo"], ...digits("146520")),
  sense: (x) => x.zip(98101).steps(["band"], ["1"], ["band"], ["0"]).until((i) => i[1] > 0).run(250),
  // The groups, as they look when one gets there. Nobody talks, so that they look alike.
  family: (x) => x.zip(98101).steps(["band"], ["1"], ["1", 90, 200], ["5", 90, 900]),
  ham: (x) => x.zip(98101).steps(["band"], ["2"], ["hash", 90, 900]),
  weather: (x) => x.zip(98101).steps(["star"]).until((i) => i[1] > 0).run(700),
  aircraft: (x) => x.zip(98101).steps(["band"], ["4"], ["hash", 90, 900]),
  boats: (x) => x.zip(98101).steps(["band"], ["6", 90, 900]),
  trains: (x) => x.zip(98101).steps(["band"], ["7", 90, 900]),
  emergency: (x) => x.zip(98101).steps(["band"], ["8"], ["hash", 90, 900]),
  // A repeater, kept: "Keep in Mine" is the last of its options but one.
  mine: (x) => x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500], ["menu"], ["up"], ["up"], ["menu", 90, 2600], ["exit", HOLD, 400], ["band"], ["9", 90, 1200]),
  places: (x) => x.zip(98101).steps(["band", HOLD, 900]),
  options: (x) => x.zip(98101).steps(["band"], ["1"], ["1", 90, 200], ["5", 90, 900], ["menu", 90, 900]),
  settings: (x) => x.zip(98101).steps(["menu", HOLD, 900]),
  code: (x) => x.zip(98101).steps(["band"], ["1"], ["1", 90, 200], ["5", 90, 900], ["menu"], ["menu"], ...again(7, ["up", 90, 120]), [() => {}, 0, 500]),
  two: (x) => x.zip(98101).steps(["band"], ["1"], ["3", 90, 3600], ["9", 90, 1600], ["ab", HOLD, 900]),
  talking: (x) => { x.zip(98101).steps(["band"], ["1"], ["5"], ["ptt", 900, 700], ["menu", 90, 900], ["menu", 90, 900]); x.core.talk(1); return x.run(1500); },
  tones: (x) => { x.zip(98101).steps(["band"], ["2"], ["4", 90, 1500], ["ptt", 90, 1800], ["menu", 90, 900], ["down"], ["menu", 90, 900], ["exit", 90, 900]); x.core.talk(1); x.run(500);
    for (const k of ["1", "4", "6"]) { x.core.key(CODE[k] ?? +k); x.run(220); x.core.key(255); x.run(200); } return x; },
};

// Out of the questions, into the settings, "Language", and then "Set up again": as in src/scripts/radio.js.
const SPANISH = [["exit", HOLD, 200], ["menu", HOLD], ...again(6, ["down"]), ["menu"], ["exit", 90, 2600], ["menu", HOLD], ...again(7, ["down"]), ["menu", 90, 900]];

const only = process.argv.slice(2);
for (const folder of [to, path.join(to, "es")]) {
  fs.mkdirSync(folder, { recursive: true });
  for (const [name, act] of Object.entries(SCREENS)) {
    if (only.length && !only.includes(name)) continue;
    const x = radio();
    if (folder !== to) x.run(2200).steps(...SPANISH);
    act(x);
    fs.writeFileSync(path.join(folder, name + ".png"), x.kept ?? png(x.core));
  }
}
console.log(Object.keys(SCREENS).length, "screens in English and in Spanish in", path.relative(process.cwd(), to));
