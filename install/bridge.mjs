// radio.js on one end of the cable, and a test in Python with its simulated radio on the other. Used by test_install.py only.
// Every line is a question to Python, or what has become of the last order. Python answers each with a line, and always says what time it is there.
import fs from "node:fs";
import path from "node:path";
import {createInterface} from "node:readline";
import {Bootloader, Factory, Gone, Loader, Trouble, checked} from "./radio.js";

const [folder, backups] = process.argv.slice(2);
const lines = createInterface({input: process.stdin})[Symbol.asyncIterator]();
const hear = async () => { const {value, done} = await lines.next(); if (done) process.exit(); return JSON.parse(value); };
const say = m => process.stdout.write(JSON.stringify(m) + "\n");

let now = 0;
async function call(...m) {
  say(m);
  const a = await hear();
  now = a.now;
  if (a.gone) throw new Gone(a.gone);
  return a.is;
}

const port = {
  write: b => call("write", Buffer.from(b).toString("hex")),
  read: async (n, seconds) => new Uint8Array(Buffer.from(await call("read", n, seconds), "hex")),
  clear: () => call("clear"),
  wait: seconds => call("wait", seconds),
  clock: () => now,
};
const person = {
  tell: (what, data = {}) => { const {bytes, ...rest} = data; return call("tell", what, {...rest, size: bytes?.length}); },
  ask: (what, data = {}) => call("ask", what, data),
  progress: (what, done) => call("progress", what, done),
};
const store = {
  any: () => fs.existsSync(backups) && fs.readdirSync(backups).some(d => d.startsWith("radio-") && fs.readdirSync(path.join(backups, d)).length > 0),
  of: radio => { const d = path.join(backups, `radio-${radio}`); return fs.existsSync(d) ? fs.readdirSync(d).map(name => ({name, bytes: new Uint8Array(fs.readFileSync(path.join(d, name)))})) : []; },
  chip: radio => { const d = path.join(backups, `radio-${radio}`); return fs.existsSync(d) && fs.readdirSync(d).some(f => f.startsWith("memory-chip-")); },
  keep: (radio, name, bytes) => {
    const d = path.join(backups, `radio-${radio}`), {name: stem, ext} = path.parse(name);
    fs.mkdirSync(d, {recursive: true});
    for (let n = 1; ; n++) {
      const to = path.join(d, n === 1 ? name : `${stem}-${n}${ext}`);
      if (!fs.existsSync(to)) return fs.writeFileSync(to, bytes);
      if (fs.readFileSync(to).equals(Buffer.from(bytes))) return;
    }
  },
};
const file = name => { const f = path.join(folder, name); return fs.existsSync(f) ? new Uint8Array(fs.readFileSync(f)) : null; };
const files = {program: file("beowulf.bin"), lists: file("us.pack"), words: file("words.pack"), languages: file("languages.pack"), exams: file("exams.pack"), apps: file("apps.pack")};
const loader = new Loader(port, person, files, store);
const orders = {
  who: () => loader.who(), install: () => loader.install(), backup: () => loader.backup(), stock: () => loader.stock({firmware: file("stock.BF"), letters: file("letters.bin")}), copy: async () => void await loader.copyFactory(),
  checked: () => { checked(files); }, flash: () => new Bootloader(port).there(), factory: () => new Factory(port).there(),
};

for (;;) {
  const m = await hear();
  now = m.now;
  try {
    say(["end", await orders[m.do]() ?? null]);
  } catch (e) {
    if (!(e instanceof Trouble)) throw e;
    say(["trouble", e.constructor.name, e.message, e.kind]);
  }
}
