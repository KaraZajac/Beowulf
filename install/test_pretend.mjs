// The page's parts without the page: radio.js talks through the browser's kind of serial port (computer.js) to the pretend radio (pretend.js).
//   node test_pretend.mjs        a few seconds
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {Cable, Copies, zip} from "./computer.js";
import {Pretend} from "./pretend.js";
import {Loader, Trouble, checked, fits} from "./radio.js";

const project = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const file = name => new Uint8Array(fs.readFileSync(path.join(project, name)));
const files = {program: file("firmware/build/beowulf.bin"), lists: file("firmware/core/tests/seattle.pack"), safety: file("firmware/core/tests/seattle-safety.pack"), words: file("firmware/build/words.pack"), languages: file("firmware/build/languages.pack"), exams: file("firmware/build/exams.pack"), apps: file("firmware/build/apps.pack")};
const version = /^version = "(.+)"/m.exec(fs.readFileSync(path.join(project, "firmware/Cargo.toml"), "utf8"))[1];
const older = (() => { const b = Buffer.from(files.program), at = b.indexOf(version); b.write("0.0.9", at); return new Uint8Array(Buffer.concat([b, Buffer.alloc(-b.length & 1023)])); })();
let bad = 0;
const expect = (what, ok) => { bad += !ok; console.log((ok ? "ok    " : "FAIL  ") + what); };
const equal = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

/** Somebody who does what they're told, and hears what was said. */
function owner(radio, more = {}) {
  const said = [], done = {};
  return {said, done, answers: {board: "5rhnrf b", "no way back": true, unseen: true, ...more},
    tell(what) { said.push(what); if (what === "hold") setTimeout(() => { radio.turnOff(); radio.turnOn(true); }, 50); },
    ask(what) { said.push(what); return this.answers[what]; },
    progress(what, share) { if (share < (done[what] ?? 0) || share > 1) bad++; done[what] = share; }};
}

async function install(radio, copies, person = owner(radio)) {
  const cable = await Cable.open(radio), loader = new Loader(cable, person, files, copies);
  try {
    await loader.install();
    return person;
  } catch (e) {
    if (!(e instanceof Trouble)) throw e;
    person.trouble = e;
    return person;
  } finally {
    await cable.close();
  }
}

function right(radio, before) {
  const want = checked(files), m = radio.memory;
  return equal(radio.program, want.program) && equal(m.subarray(0x1_0000, 0x1_0000 + want.lists.length), want.lists) && equal(m.subarray(0xC_0000, 0xC_0000 + want.safety.length), want.safety) && equal(m.subarray(0xB_0000, 0xC_0000), want.words) && equal(m.subarray(0x16_0000, 0x16_0000 + want.languages.length), want.languages)
    && equal(m.subarray(0x1B_0000, 0x1B_0000 + want.exams.length), want.exams) && equal(m.subarray(0x1E_8000, 0x1E_8000 + want.apps.length), want.apps)
    // And nothing else: the factory's settings and calibration, what Beowulf itself keeps, and behind each of the files.
    && [[0, 0x1_0000], [0xC_0000 + want.safety.length, 0x16_0000], [0x16_0000 + want.languages.length, 0x1B_0000], [0x1B_0000 + want.exams.length, 0x1E_8000], [0x1E_8000 + want.apps.length, 0x20_0000]].every(([a, b]) => equal(m.subarray(a, b), before.subarray(a, b)));
}

// Side by side: most of the time is spent waiting for a radio that doesn't answer.
await Promise.all([
async () => {
  const radio = new Pretend({pace: 0}), before = radio.memory.slice(), copies = new Copies(), me = await install(radio, copies);
  expect("from the shop: " + (me.trouble?.message ?? me.said.join(", ")), !me.trouble && right(radio, before));
  expect("all parts were counted to the end", ["copy", "firmware", "chip", "lists", "safety", "words", "languages", "exams", "apps"].every(k => me.done[k] === 1));
  expect("three copies of one radio", copies.list.length === 3 && new Set(copies.list.map(c => c.radio)).size === 1 && equal(copies.list[2].bytes.subarray(0xC_0000), before.subarray(0xC_0000)));
  await radio.talk;
  await new Promise(r => setTimeout(r, 100));
  const again = await install(radio, copies);
  expect("again: nothing to do", again.said.join() === "same,up to date,done");

  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "beowulf-zip-"));
  fs.writeFileSync(path.join(folder, "copies.zip"), zip(copies.list));
  const test = execFileSync("python3", ["-I", "-c", "import sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); print(z.testzip(), [(i.filename, i.file_size) for i in z.infolist()])", path.join(folder, "copies.zip")]).toString();
  expect("the file with the copies: " + test.trim(), test.startsWith("None [('factory-") && test.includes("memory-chip-") && test.includes("2097152"));
  fs.rmSync(folder, {recursive: true});
},
async () => {
  const radio = new Pretend({pace: 0, program: older}), before = radio.memory.slice(), me = await install(radio, new Copies());
  expect("an update without the buttons: " + (me.trouble?.message ?? me.said.join(", ")), !me.trouble && right(radio, before) && !me.said.includes("hold"));
},
async () => {
  const radio = new Pretend({pace: 0}), before = radio.memory.slice(), me = await install(radio, new Copies(), owner(radio, {board: "5RHBK"}));
  expect("another radio: " + me.trouble?.kind, me.trouble?.kind === "board" && !radio.program && equal(radio.memory, before));
},
async () => {
  const radio = new Pretend({pace: 0}), copies = new Copies(), me = owner(radio), plain = me.progress;
  me.progress = (what, share) => { plain.call(me, what, share); if (what === "firmware" && share > 0.5) radio.unplug(); };
  await install(radio, copies, me);
  expect("the cable comes out while flashing: " + me.trouble?.message, me.trouble?.kind === "gone" && radio.half);
  radio.plugIn();
  radio.turnOff();
  radio.turnOn();
  expect("half a program does nothing", radio.runs === "nothing");
  const lost = await install(radio, copies);
  expect("so nobody is there", lost.trouble?.kind === "nobody");
  radio.turnOn(true);
  const again = await install(radio, copies);
  expect("in flash mode it goes on: " + (again.trouble?.message ?? again.said.join(", ")), !again.trouble && radio.program && again.said.includes("unseen"));
},
async () => {
  const radio = new Pretend({pace: 0}), me = owner(radio);
  me.tell = what => { me.said.push(what); if (what === "hold") { radio.port = null; radio.out.error(new DOMException("Framing error", "FramingError")); radio.readable = new ReadableStream({start: c => { radio.out = c; }}); radio.turnOn(true); } };
  await install(radio, new Copies(), me);
  expect("noise on the line while the radio is turned off and on: " + (me.trouble?.message ?? "fine"), !me.trouble && radio.program);
},
].map(test => test()));
{
  // A disturbance on the line in the very moment of closing.
  const radio = new Pretend({pace: 0}), cable = await Cable.open(radio), {out} = radio;
  radio.readable = new ReadableStream({start: c => { radio.out = c; }});
  out.error(new DOMException("Break received", "BreakError"));
  await cable.close();
  let again = false;
  try { await Cable.open(radio); again = true; } catch (e) { again = e.message; }
  expect("a port that's closed can be opened again: " + again, again === true);
}
expect("which radio fits", ["5RHNRF", "5rhnrf ver:v0.22", "5RHNRF B", "5rhnrfb", " 5RHNRFB-YP07", "5RH NRF B YP07"].every(fits) && !["5RHNRFC", "5RHBK", "UV-5RM", "", "RHNRFB"].some(fits));
console.log(bad ? `${bad} FAIL` : "all fine");
process.exit(bad ? 1 : 0);
