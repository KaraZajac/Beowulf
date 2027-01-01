// The computer's side of the install page: the serial port, a place for the copies, and a file to save them in.
//
// This file is part of Beowulf, GPL-3.0.
import {Gone, crc32, join} from "./radio.js";

/** A serial port of the browser, the way radio.js wants the cable. */
export class Cable {
  static async open(port) {
    await port.open({baudRate: 115_200, bufferSize: 16_384});
    return new Cable(port);
  }

  constructor(port) {
    Object.assign(this, {port, pieces: [], have: 0, over: false, wake: () => {}, writer: port.writable.getWriter()});
    this.listening = this.listen();
  }

  /** Collects what comes. A disturbance on the line, as when the radio is turned off, ends the browser's stream, and there's a new one; without a new one the
   *  cable is gone. */
  async listen() {
    while (!this.over && this.port.readable) {
      const reader = this.reader = this.port.readable.getReader();
      try {
        for (;;) {
          const {value, done} = await reader.read();
          if (done) break;
          this.pieces.push(value);
          this.have += value.length;
          this.wake();
        }
      } catch { /* see above */ } finally { reader.releaseLock(); }
    }
    this.over = true;
    this.wake();
  }

  async write(bytes) {
    if (this.over) throw new Gone();
    try {
      await this.writer.write(bytes);
    } catch (e) {
      throw new Gone(e.message);
    }
  }

  async read(n, seconds) {
    const end = performance.now() + seconds * 1000;
    while (this.have < n) {
      if (this.over) throw new Gone();
      const left = end - performance.now();
      if (left <= 0) break;
      await new Promise(done => {
        const timer = setTimeout(done, left);
        this.wake = () => { clearTimeout(timer); done(); };
      });
    }
    const all = join(...this.pieces), out = all.slice(0, n);
    this.pieces = all.length > n ? [all.subarray(n)] : [];
    this.have = all.length - out.length;
    return out;
  }

  clear() { this.pieces = []; this.have = 0; }
  wait(seconds) { return new Promise(done => setTimeout(done, seconds * 1000)); }
  clock() { return performance.now() / 1000; }

  /** Each part by itself: if one fails because the cable is gone, the others still have to happen, or the port can't be opened again. */
  async close() {
    this.over = true;
    for (const part of [() => this.reader?.cancel(), () => this.listening, () => this.writer.releaseLock(), () => this.port.close()]) {
      try { await part(); } catch { /* gone already */ }
    }
  }
}

/** The copies of radios. They stay in this browser until its data is cleared, so the page also gives them away as a file. */
export class Copies {
  constructor(db = null) { this.db = db; this.list = []; }

  /** In the browser's own database, or just in memory if it has none. */
  static async open() {
    try {
      const ask = indexedDB.open("beowulf", 1);
      ask.onupgradeneeded = () => ask.result.createObjectStore("copies", {keyPath: ["radio", "name"]});
      const copies = new Copies(await answer(ask));
      copies.list = await answer(copies.table("readonly").getAll());
      return copies;
    } catch {
      return new Copies();
    }
  }

  table(mode) { return this.db.transaction("copies", mode).objectStore("copies"); }
  of(radio) { return this.list.filter(c => c.radio === radio); }
  /** Whether there's one of the whole memory chip. `last` is the radio that was asked about. */
  chip(radio) { this.last = radio; return this.of(radio).some(c => c.name.startsWith("memory-chip-")); }

  /** Never over another one. */
  async keep(radio, name, bytes) {
    this.last = radio;
    const [, stem, ending] = /^(.*)(\.\w+)$/.exec(name);
    for (let n = 1; ;) {
      const to = n > 1 ? `${stem}-${n}${ending}` : name, there = this.of(radio).find(c => c.name === to);
      if (there && there.bytes.length === bytes.length && crc32(there.bytes) === crc32(bytes)) return;
      if (there) { n++; continue; }
      const copy = {radio, name: to, bytes: Uint8Array.from(bytes)};
      try {
        await this.add(copy);
      } catch (e) {
        if (e?.name === "ConstraintError") {
          // Another tab has kept one with this name meanwhile. That one stays, and this one gets another name.
          this.list = await answer(this.table("readonly").getAll());
          continue;
        }
        // Without a database, or if it's full, only until the page is closed.
        this.unkept = true;
      }
      this.list.push(copy);
      return;
    }
  }

  /** It's kept once the whole transaction is through: a full disk shows only then. */
  add(copy) {
    return new Promise((yes, no) => {
      const all = this.db.transaction("copies", "readwrite", {durability: "strict"});
      let why = null;
      all.oncomplete = () => yes();
      all.onabort = () => no(why ?? all.error ?? new Error("not kept"));
      all.objectStore("copies").add(copy).onerror = e => { why = e.target.error; };
    });
  }
}

const answer = ask => new Promise((yes, no) => { ask.onsuccess = () => yes(ask.result); ask.onerror = ask.onblocked = () => no(ask.error); });

/** A zip file, not squeezed: files is [{name, bytes}]. */
export function zip(files, when = new Date()) {
  const le = (n, v) => Array.from({length: n}, (_, i) => v >>> i * 8 & 255);
  const time = when.getHours() << 11 | when.getMinutes() << 5 | when.getSeconds() >> 1, day = when.getFullYear() - 1980 << 9 | when.getMonth() + 1 << 5 | when.getDate();
  const parts = [], index = [];
  let at = 0;
  for (const {name, bytes} of files) {
    const about = join(le(2, 20), le(2, 0x800), le(2, 0), le(2, time), le(2, day), le(4, crc32(bytes)), le(4, bytes.length), le(4, bytes.length), le(2, name.length), le(2, 0));
    parts.push(join([0x50, 0x4B, 3, 4], about, name), bytes);
    index.push(join([0x50, 0x4B, 1, 2], le(2, 20), about, le(2, 0), le(2, 0), le(2, 0), le(4, 0), le(4, at), name));
    at += 30 + name.length + bytes.length;
  }
  const list = join(...index);
  return join(...parts, list, [0x50, 0x4B, 5, 6], le(4, 0), le(2, files.length), le(2, files.length), le(4, list.length), le(4, at), le(2, 0));
}
