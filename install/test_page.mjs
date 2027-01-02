// Tries the whole page in a browser, with a pretend radio at the end of a pretend cable.
//   PLAYWRIGHT=/folder/with/node_modules/ node test_page.mjs [FOLDER FOR PICTURES]
import {execFileSync} from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import {createRequire} from "node:module";
import os from "node:os";
import path from "node:path";
import {pathToFileURL} from "node:url";
import {Pretend} from "./pretend.js";
import {crc32} from "./radio.js";

const pw = createRequire(process.env.PLAYWRIGHT || import.meta.url)("playwright-core");
const APPS = fs.readFileSync(path.join(import.meta.dirname, "../firmware/build/apps.pack")), SAFETY = fs.readFileSync(path.join(import.meta.dirname, "../lists/safety.pack"));
const VERSION = /^version = "(.+)"/m.exec(fs.readFileSync(path.join(import.meta.dirname, "../firmware/Cargo.toml"), "utf8"))[1];
const pictures = process.argv[2], temp = fs.mkdtempSync(path.join(os.tmpdir(), "beowulf-page-"));
const build = (name, ...options) => { const f = path.join(temp, name); execFileSync("python3", [path.join(import.meta.dirname, "build.py"), "--out", f, ...options]); return f; };
const READY = build("ready.html"), EARLY = build("early.html", "--early");
// Something in the place of Baofeng's four files, and somebody in the place of GitHub who gives them away.
const baofengs = new Pretend({pace: 0}).baofengs(), names = {firmware: "Baofeng_UV-5RM_5RHNRF_V0.22.BF", with_b: "Baofeng_UV-5RM_5RHNRF-B_V0.07.BF", letters: "Baofeng_UV-5RM_5RHNRF_V0.22_letters.bin", voices: "Baofeng_UV-5RM_5RHNRF_V0.22_voices.bin"};
for (const [k, b] of Object.entries(baofengs)) fs.writeFileSync(path.join(temp, names[k]), b);
const server = http.createServer((q, a) => {
  const name = path.basename(q.url);
  a.writeHead(Object.values(names).includes(name) ? 200 : 404, {"Access-Control-Allow-Origin": "*"});
  a.end(a.statusCode === 200 ? fs.readFileSync(path.join(temp, name)) : "");
}).listen(0, "127.0.0.1");
await new Promise(done => server.on("listening", done));
const FROM = `http://127.0.0.1:${server.address().port}/stock/`, STOCK = build("stock.html", "--stock", temp, FROM);
const parts = /<script type="module">([\s\S]*?)<\/script>/.exec(fs.readFileSync(READY, "utf8"))[1].split("// ----- page.js -----")[0];
const browser = await pw.chromium.launch();
let bad = 0;
const check = (what, ok, more = "") => { console.log((ok ? "ok    " : "FAIL  ") + what + (ok || !more ? "" : "  " + more)); bad += !ok; };

/** The page with a real radio, as far as it knows: `radio` says what the pretend one at its cable is like. The radio is `real` in there. */
async function open(name, file, {radio = "{pace: 0}", serial = true, slow = 0, keeps = true, ...options} = {}) {
  const context = await browser.newContext({viewport: {width: 1280, height: 860}, ...options}), page = await context.newPage(), asked = [];
  page.setDefaultTimeout(20_000);
  page.on("pageerror", e => check(`${name}: no errors`, false, e.message));
  page.on("console", m => { if (m.type() === "error") check(`${name}: no complaints`, false, m.text()); });
  page.on("request", r => { if (!/^(data|blob):/.test(r.url())) asked.push(r.url()); });
  page.asked = asked;
  if (!keeps) await page.addInitScript(() => { indexedDB.open = () => { throw new DOMException("Not here.", "InvalidStateError"); }; });
  if (slow) await page.addInitScript(`{ const open = indexedDB.open.bind(indexedDB); indexedDB.open = (...a) => { const ask = {}; setTimeout(() => { const real = open(...a); for (const k of ["onupgradeneeded", "onsuccess", "onerror"]) real[k] = e => { ask.result = real.result; ask[k]?.(e); }; }, ${slow}); return ask; }; }`);
  await page.addInitScript(serial ? `{
    ${parts}
    const files = () => [...document.querySelectorAll("script[type='text/plain']")];
    window.T = M;
    window.real = new M["pretend.js"].Pretend(${radio});
    const serial = {requestPort: async o => { window.chosen = o;
      if (!navigator.userActivation.isActive) throw new DOMException("Must be handling a user gesture to show a permission request.", "SecurityError");
      if (window.refuse) throw new DOMException("No port selected by the user.", "NotFoundError"); return real; },
      getPorts: async () => real.lost ? [] : [real], addEventListener() {}};
    Object.defineProperty(navigator, "serial", {value: serial, configurable: true});
  }` : "delete Navigator.prototype.serial");
  const [name_, hash = ""] = file.split("#");
  await page.goto(pathToFileURL(name_).href + (hash && "#" + hash));
  return page;
}
const picture = async (page, name) => { if (pictures) { await page.waitForTimeout(1000); await page.screenshot({path: path.join(pictures, name + ".png")}); } };
const now = page => page.locator(".now").getAttribute("id");
const text = (page, q) => page.locator(q).innerText();
/** What's on the radio now: sums of its parts, to compare. `kept` is what Beowulf itself keeps behind the lists, and what's behind the apps. `safety`: police and fire are there, to the last byte. */
/** What's on the radio, and what runs there. The page is done as soon as the radio restarts, and that takes it a moment. */
const onIt = async page => await page.waitForFunction(() => real.runs !== "starting") && page.evaluate(([long, sum, many, near]) => { const {crc32} = T["radio.js"], m = real.memory, behind = 0x1E_8000 + long; return {program: real.program && crc32(real.program), all: crc32(m), channels: crc32(m.subarray(0, 0x1_0000)),
  lists: String.fromCharCode(...m.subarray(0x1_0000, 0x1_0004)), safety: crc32(m.subarray(0xC_0000, 0xC_0000 + many)) === near, kept: [crc32(m.subarray(0x14_C000, 0x16_0000)), crc32(m.subarray(0x1A_0000, 0x1B_0000)), crc32(m.subarray(behind))].join(), apps: crc32(m.subarray(0x1E_8000, behind)) === sum, wrote: real.wrote.size, runs: real.runs}; }, [APPS.length, crc32(APPS), SAFETY.length, crc32(SAFETY)]);

async function answer(page, line = "5rhnrf b") {
  await page.fill("#check input", line);
  await page.press("#check input", "Enter");
}
async function agree(page) {
  check("the copy has to be saved first", await page.isDisabled("#firmware [data-do=replace]"));
  const [file] = await Promise.all([page.waitForEvent("download"), page.click("#firmware .save")]);
  await page.click("#firmware [data-do=replace]");
  return file;
}
const hold = page => page.waitForSelector("#firmware .bar.waits").then(() => page.evaluate(() => { real.turnOff(); real.turnOn(true); }));

/** The page on its way back, with a radio that has had Beowulf from this page. */
async function wayBack(name, options = {}) {
  const page = await open(name, STOCK, options);
  await page.evaluate(async () => {
    const unpack = async id => new Uint8Array(await new Response(new Blob([Uint8Array.from(atob(document.querySelector("#" + id).textContent), c => c.charCodeAt(0))]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
    window.shop = T["radio.js"].crc32(real.memory.subarray(0, 0x14_C000));
    real.program = await unpack("program");
    real.memory.set(await unpack("pack"), 0x1_0000);
    real.memory.set(await unpack("words"), 0xB_0000);
    real.memory.set(await unpack("languages"), 0x16_0000);
    real.memory.set(await unpack("exams"), 0x1B_0000);
    real.memory.set(await unpack("apps"), 0x1E_8000);
    real.turnOn();
  });
  await page.click("#ways a[href='#back']");
  await page.waitForSelector("#files [data-do=get]");
  return page;
}
// All that's the factory's. Behind it are Beowulf's own things, which stay where they are: Baofeng's firmware doesn't look there.
/** The radio has the same Beowulf with another number, 0.0.9. */
const older = page => page.evaluate(async version => {
  const b = Uint8Array.from(atob(document.querySelector("#program").textContent), c => c.charCodeAt(0)), p = new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
  p.set([0x30, 0x2E, 0x30, 0x2E, 0x39], new TextDecoder("latin1").decode(p).indexOf(version));
  real.program = p;
  real.turnOn();
}, VERSION);
/** Everything as it was, and the firmware that's for this board, known by its block of data. */
const blocks = Object.fromEntries(["firmware", "with_b"].map(k => [k, crc32(baofengs[k].subarray(16 + 61_440))]));
const asFromTheShop = (page, which = "firmware") => page.evaluate(sum => real.runs === "factory" && T["radio.js"].crc32(real.memory.subarray(0, 0x14_C000)) === shop && real.block?.length === 4096 && T["radio.js"].crc32(real.block) === sum, blocks[which]);

const tests = {
  async "back to the factory firmware"(name) {
    const page = await wayBack(name);
    check(`${name}: another title`, (await page.locator("h1:visible").innerText()) === "Back to the factory firmware" && (await page.title()) === "Back to the factory firmware");
    check(`${name}: nothing is fetched before somebody wants it`, page.asked.length === 1);
    await page.click("#files [data-do=get]");
    await page.click("#plug-in [data-do=connect]");
    await page.waitForSelector("#letters [data-do=keep]");
    check(`${name}: it asks first`, await page.evaluate(() => real.runs === "beowulf" && !real.wrote.size));
    await picture(page, "back-sure");
    await page.click("#letters [data-do=replace]");
    await page.waitForSelector("#home .save");
    check(`${name}: everything is as it came from the shop, and no buttons were needed`, await asFromTheShop(page));
    check(`${name}: it asked for the four files, and nobody for anything else`, page.asked.length === 5 && page.asked.slice(1).every(u => u.startsWith(FROM)), page.asked.join());
    await picture(page, "back-home");
    // And Beowulf once more, right from there.
    await page.click("#home .save");
    await page.click("#connect [data-do=connect]");
    await page.waitForSelector("#check input");
    await answer(page, "5RHNRF");
    await page.waitForSelector("#firmware .save");
    check(`${name}: with a way back there's nothing to tick`, !(await page.locator("#firmware label.tick").count()) && /at any time/.test(await text(page, "#firmware .what")));
    check(`${name}: but a copy to save`, await page.isDisabled("#firmware [data-do=replace]"));
  },
  async "back, but a file was changed"(name) {
    const page = await wayBack(name), was = await onIt(page);
    // Somebody changes one bit on the way.
    await page.route(FROM + "**", async route => { const r = await route.fetch(), b = await r.body(); b[b.length >> 1] ^= 1; await route.fulfill({response: r, body: b}); });
    await page.click("#files [data-do=get]");
    await page.waitForSelector("#files [role=alert]");
    check(`${name}: it isn't used`, /isn't the file/.test(await text(page, "#files [role=alert]")) && (await onIt(page)).all === was.all && !(await page.locator("#plug-in button").count()));
    await page.unroute(FROM + "**");
    await page.evaluate(() => { window.plain = fetch; window.fetch = async () => { throw new TypeError("Failed to fetch"); }; });
    await page.click("#files [data-do=get]");
    await page.waitForFunction(() => /on the internet/.test(document.querySelector("#files [role=alert]")?.textContent));
    await picture(page, "back-offline");
    await page.evaluate(() => { window.fetch = plain; });
    await page.click("#files [data-do=get]");
    await page.waitForSelector("#plug-in [data-do=connect]");
    check(`${name}: and then it comes after all`, true);
  },
  async "back on the board with a B"(name) {
    const page = await wayBack(name);
    await page.evaluate(() => { real.inside = 0x4829; });
    await page.click("#files [data-do=get]");
    await page.click("#plug-in [data-do=connect]");
    await page.waitForSelector("#letters [data-do=keep]");
    check(`${name}: it sees which firmware fits`, /V0\.07 fits it/.test(await text(page, "#plug-in")) && /V0\.07 goes on/.test(await text(page, "#letters .what")), await text(page, "#letters .what"));
    await picture(page, "back-other-board");
    await page.click("#letters [data-do=replace]");
    await page.waitForSelector("#home .save");
    check(`${name}: and that's the one it gets`, await asFromTheShop(page, "with_b") && /V0\.07 is on it/.test(await text(page, "#stock")));
    // Once more in flash mode, with a page that doesn't know anything about it.
    for (const [which, button] of [["with_b", "v007"], ["firmware", "v022"]]) {
      await page.reload();
      await page.evaluate(() => { const r = window.real; r.block = null; r.turnOn(true); });
      await page.click("#files [data-do=get]");
      await page.click("#plug-in [data-do=connect]");
      await page.waitForSelector("#stock [data-do=keep]");
      if (which === "with_b") await picture(page, "back-halfway");
      await page.click(`#stock [data-do=${button}]`);
      await page.waitForSelector("#home .save");
      check(`${name}: in flash mode its owner says which board it is: ${button}`, await page.evaluate(sum => real.runs === "factory" && T["radio.js"].crc32(real.block) === sum, blocks[which]));
    }
  },
  async "back with a radio chip that nobody knows"(name) {
    const page = await wayBack(name);
    await page.evaluate(() => { real.inside = 0x4810; });
    const was = await onIt(page);
    await page.click("#files [data-do=get]");
    await page.click("#plug-in [data-do=connect]");
    await page.waitForSelector("#plug-in [role=alert]");
    check(`${name}: no`, /0x4810/.test(await text(page, "#plug-in [role=alert]")) && (await onIt(page)).all === was.all && (await onIt(page)).runs === "beowulf");
  },
  async "back, and it stays"(name) {
    const page = await wayBack(name);
    await page.click("#files [data-do=get]");
    await page.click("#plug-in [data-do=connect]");
    await page.click("#letters [data-do=keep]");
    await page.waitForSelector("#letters [role=alert]");
    check(`${name}: nothing was changed`, await page.evaluate(() => real.runs === "beowulf" && !real.wrote.size));
    // And a radio that never had anything else.
    await page.evaluate(() => { real.program = null; real.turnOn(); });
    await page.click("#letters [data-do=fresh]");
    await page.click("#plug-in [data-do=connect]");
    await page.waitForSelector("#plug-in [role=alert]");
    check(`${name}: the factory firmware is on it already`, /already/.test(await text(page, "#plug-in [role=alert]")));
  },
  async "back, and the cable comes out"(name) {
    const page = await wayBack(name);
    await page.click("#files [data-do=get]");
    await page.click("#plug-in [data-do=connect]");
    await page.evaluate(() => { const hear = real.asBeowulf; let n = 0; real.asBeowulf = function () { hear.call(this); if (real.wrote.size > 20 && !n++) real.unplug(); }; });
    await page.click("#letters [data-do=replace]");
    await page.waitForSelector("#letters [role=alert]");
    check(`${name}: in the letters: Beowulf is still there`, /goes on from there/.test(await text(page, "#letters [role=alert]")) && (await onIt(page)).lists !== "BEOL");
    // Once more, and this time it comes out while the firmware is being replaced.
    await page.evaluate(() => { real.plugIn(); real.turnOn(); const hear = real.asBootloader; let n = 0; real.asBootloader = function () { hear.call(this); if (this.half?.next === 30 && !n++) real.unplug(); }; });
    await page.click("#letters [data-do=again]");
    await page.click("#letters [data-do=replace]");
    await page.waitForSelector("#stock [role=alert]");
    check(`${name}: in the firmware: it says what helps`, /both small buttons/.test(await text(page, "#stock [role=alert]")));
    // The page has seen how it was interrupted, so it doesn't ask.
    await page.evaluate(() => { real.plugIn(); real.turnOn(true); });
    await page.click("#stock [data-do=again]");
    await page.waitForSelector("#home .save");
    check(`${name}: and in the end everything is as it came from the shop`, await asFromTheShop(page));
  },
  async "a real radio from the shop"(name) {
    const page = await open(name, READY), before = await onIt(page);
    await page.click("[data-do=connect]");
    check(`${name}: only cables are offered`, (await page.evaluate(() => chosen.filters.length)) === 5);
    await page.waitForSelector("#check input");
    check(`${name}: ready to type`, await page.evaluate(() => document.activeElement.name === "line"));
    check(`${name}: doesn't give away the answer`, (await page.locator("#first").textContent()) === "?");
    await answer(page);
    const file = await agree(page);
    check(`${name}: a file with the copy`, /^beowulf-copy-[0-9a-f]{8}\.zip$/.test(file.suggestedFilename()) && fs.statSync(await file.path()).size > 65_536);
    await hold(page);
    await page.waitForSelector("#ready .save");
    const after = await onIt(page);
    check(`${name}: everything is on it, and nothing else has changed`, after.program && after.lists === "BEOL" && after.safety && !before.safety && after.apps && !before.apps && after.channels === before.channels && after.kept === before.kept, JSON.stringify([before, after]));
    check(`${name}: all steps are ticked`, (await page.locator(".done svg").count()) === 5);
    const [both] = await Promise.all([page.waitForEvent("download"), page.click("#ready .save")]);
    check(`${name}: and a file with all copies`, fs.statSync(await both.path()).size > 2_162_000);
    check(`${name}: nothing was asked of anybody else`, page.asked.length === 1, page.asked.join());
    // The copies stay in the browser: the next time that's known.
    await page.click("[data-do=fresh]");
    await page.click("[data-do=connect]");
    await page.waitForSelector("#ready .save");
    check(`${name}: again, there's nothing to do`, (await text(page, "#lists .what")) === "It has all of them already." && (await onIt(page)).wrote === after.wrote);
  },
  // For each of the two ways, until a real radio has been through it.
  async "nobody has tried it yet"(name) {
    const page = await open(name, READY), tried = await page.evaluate(() => JSON.parse(document.querySelector("#about").textContent).tried);
    for (const [way, what, words] of [["there", "first", /Baofeng's own firmware has only been tried with simulated/], ["back", "back", /way back has only been tried with simulated/], ["there", "first", /has updated two real radios/]]) {
      await page.evaluate(h => { location.hash = h; }, way);
      await page.waitForFunction(w => !document.querySelector(`h1`) || [...document.querySelectorAll("[data-way]")].every(e => e.dataset.way === w || e.hidden), way);
      const says = await page.locator(".early:visible").allInnerTexts();
      check(`${name}, ${way}: it says so, until somebody has`, tried.includes(what) ? !says.length : says.length === 1 && words.test(says[0]), says);
      await picture(page, "untried-" + way);
    }
  },
  async "too early for real radios"(name) {
    const page = await open(name, EARLY), before = await onIt(page);
    check(`${name}: it says so`, (await text(page, "#early")).startsWith("Not ready yet") && !(await page.isVisible("#untried")));
    await page.click("[data-do=connect]");
    await page.waitForSelector("#copy .save");
    const after = await onIt(page);
    check(`${name}: copied, and nothing changed`, after.all === before.all && !after.program && after.runs === "factory" && (await page.locator("#firmware").getAttribute("class")) === "later");
    await picture(page, "copied");
  },
  async "no cable chosen"(name) {
    const page = await open(name, READY);
    await page.evaluate(() => { window.refuse = true; });
    await page.click("[data-do=connect]");
    await page.waitForSelector("#connect .note");
    await picture(page, "nothing");
    await page.evaluate(() => { window.refuse = false; });
    await page.click("[data-do=every]");
    check(`${name}: then every port is offered`, (await page.evaluate(() => chosen.filters.length)) === 0);
    await page.waitForSelector("#check input");
  },
  async "a slow computer"(name) {
    // The place for the copies takes its time. The browser has to be asked before the click is forgotten, five seconds after it.
    const page = await open(name, READY, {slow: 7_000});
    await page.click("[data-do=connect]");
    check(`${name}: the cable is asked for right away`, await page.waitForFunction(() => window.chosen, null, {timeout: 1_000}).then(() => true, () => false));
    check(`${name}: only for cables`, (await page.evaluate(() => chosen.filters.length)) === 5);
    await page.waitForSelector("#check input");
    check(`${name}: and then it goes on`, true);
  },
  async "another browser"(name) {
    const page = await open(name, READY, {serial: false});
    check(`${name}: says which one can`, /Chrome, Edge/.test(await text(page, "#connect .note")) && !(await page.locator("[data-do=connect]").count()));
    await picture(page, "unable");
  },
  async "the cable comes out while flashing"(name) {
    const page = await open(name, READY);
    await page.click("[data-do=connect]");
    await page.waitForSelector("#check input");
    await answer(page);
    await agree(page);
    await page.evaluate(() => { const hear = real.asBootloader; let n = 0; real.asBootloader = function () { hear.call(this); if (++n === 30) real.unplug(); }; });
    await hold(page);
    await page.waitForSelector("#firmware [role=alert]");
    const said = await text(page, "#firmware [role=alert]"), left = await onIt(page);
    check(`${name}: says what helps`, /both small buttons/.test(said) && left.program === null, said + " " + JSON.stringify(left));
    await picture(page, "cable-out");
    // Somebody turns it on without the buttons. Then it can't answer, and the page still says what helps.
    await page.evaluate(() => { real.plugIn(); real.turnOn(); });
    await page.click("[data-do=again]");
    await page.waitForSelector("#connect [role=alert]");
    check(`${name}: and says it again`, /both small buttons/.test(await text(page, "#connect [role=alert]")), await text(page, "#connect [role=alert]"));
    await picture(page, "cable-out-again");
    await page.evaluate(() => real.turnOn(true));
    await page.click("[data-do=again]");
    await page.waitForSelector("#ready .save");
    check(`${name}: and then it goes on`, !!(await onIt(page)).program);
  },
  // The page asks, and its owner goes somewhere else on it. The cable is free again.
  async "the other way instead of an answer"(name) {
    const page = await wayBack(name);
    await page.click("#files [data-do=get]");
    await page.click("#plug-in [data-do=connect]");
    await page.waitForSelector("#letters [data-do=keep]");
    await page.click("#ways a[href='#there']");
    await page.click("#connect [data-do=connect]");
    await page.waitForSelector("#ready .save, #steps [role=alert]");
    check(`${name}: it goes on from there`, (await page.locator("#ready .save").count()) === 1 && !(await page.locator("[role=alert]:visible").count()));
    // While it works on the radio the ways don't change.
    const other = await open(name, READY, {radio: "{pace: 1}"});
    await other.click("[data-do=connect]");
    await other.waitForSelector("#copy .bar");
    await other.evaluate(() => { location.hash = "#back"; });
    await other.waitForSelector("#check input");
    check(`${name}: not in the middle of a copy`, (await now(other)) === "check" && !/back/.test(await other.evaluate(() => location.hash)));
    await other.evaluate(() => { location.hash = "#back"; });
    await other.waitForSelector("#steps-back .now");
    check(`${name}: but at the next question`, (await now(other)) === "files");
  },
  async "the wrong plug"(name) {
    const page = await open(name, READY);
    await page.evaluate(() => real.turnOff());
    await page.click("[data-do=connect]");
    await page.waitForSelector("#connect [role=alert]");
    await page.evaluate(() => { real.turnOn(); window.chosen = null; });
    await page.click("#connect [data-part=other]");
    await page.waitForSelector("#check input");
    check(`${name}: the browser's list comes up again`, await page.evaluate(() => !!chosen));
  },
  async "a browser that keeps nothing"(name) {
    const page = await open(name, READY, {keeps: false});
    await older(page);
    await page.click("[data-do=connect]");
    await page.waitForSelector("#ready .save");
    check(`${name}: it says so`, /couldn't keep the copies/.test(await text(page, "#ready .what")));
    await picture(page, "not-kept");
    const [file] = await Promise.all([page.waitForEvent("download"), page.click("#ready .save")]);
    check(`${name}: the file has them`, fs.statSync(await file.path()).size > 2_000_000);
  },
  async "nobody there"(name) {
    const page = await open(name, READY);
    await page.evaluate(() => real.turnOff());
    await page.click("[data-do=connect]");
    await page.waitForSelector("#connect [role=alert]");
    await picture(page, "nobody");
    await page.evaluate(() => real.turnOn());
    await page.click("[data-do=again]");
    await page.waitForSelector("#check input");
  },
  async "another radio inside"(name) {
    const page = await open(name, READY), before = await onIt(page);
    await page.click("[data-do=connect]");
    await page.waitForSelector("#check input");
    await answer(page, "5RHBK");
    check(`${name}: asks once more`, await page.isVisible("#check .note") && (await now(page)) === "check");
    await page.press("#check input", "Enter");
    await page.waitForSelector("#check [role=alert]");
    check(`${name}: and stops`, (await onIt(page)).all === before.all && /doesn't fit/.test(await text(page, "#check [role=alert]")));
    await page.click("[data-do=fresh]");
    check(`${name}: back at the start`, (await now(page)) === "connect");
  },
  async "the owner says no"(name) {
    const page = await open(name, READY), before = await onIt(page);
    await page.click("[data-do=connect]");
    await page.waitForSelector("#check input");
    await answer(page);
    await page.click("#firmware [data-do=keep]");
    await page.waitForSelector("#firmware [role=alert]");
    check(`${name}: nothing changed`, (await onIt(page)).all === before.all && (await onIt(page)).runs === "factory");
  },
  // What's kept is kept for good: not one over another, and not one that the browser only says it has.
  async "copies of radios"(name) {
    const page = await open(name, READY);
    const tabs = await page.evaluate(async () => {
      const {Copies} = T["computer.js"], one = await Copies.open(), two = await Copies.open(), b = n => new Uint8Array(9).fill(n);
      for (const [tab, n] of [[one, 1], [two, 2], [two, 1], [one, 2]]) await tab.keep("A", "factory.bin", b(n));
      return (await Copies.open()).list.map(c => `${c.name}: ${c.bytes[0]}`).sort().join(", ");
    });
    check(`${name}: two tabs don't overwrite each other's`, tabs === "factory-2.bin: 2, factory.bin: 1", tabs);
    const full = await page.evaluate(async () => {
      const {Copies} = T["computer.js"], add = IDBObjectStore.prototype.add;
      // A full disk: the browser says yes at first, and takes it back at the end.
      IDBObjectStore.prototype.add = function (...a) { const ask = add.apply(this, a); ask.addEventListener("success", () => this.transaction.abort()); return ask; };
      const c = await Copies.open();
      await c.keep("B", "factory.bin", new Uint8Array(5));
      return [!!c.unkept, c.of("B").length, (await Copies.open()).of("B").length].join();
    });
    check(`${name}: a full disk is noticed`, full === "true,1,0", full);
  },
  async "an update"(name) {
    const page = await open(name, READY);
    await older(page);
    await page.click("[data-do=connect]");
    await page.waitForSelector("#firmware [role=progressbar], #lists .what p");
    const warns = await page.evaluate(() => { const e = new Event("beforeunload", {cancelable: true}); dispatchEvent(e); return e.defaultPrevented; });
    check(`${name}: closing the page now would ask first`, warns);
    await page.waitForSelector("#ready .save");
    check(`${name}: it doesn't announce questions that aren't asked`, /still there/.test(await text(page, "#ready .what")) && !/licenses/.test(await text(page, "#ready .what")));
    check(`${name}: without buttons or questions`, (await text(page, "#connect .what")) === "It has Beowulf 0.0.9." && (await text(page, "#firmware .what")) === `Beowulf ${VERSION} is on it.` && (await page.locator(".done svg").count()) === 3);
    await picture(page, "update");
  },
  // There's no copy of such a radio here, and none to be had. The page has seen what was on it, so it doesn't ask.
  async "the cable comes out of an update"(name) {
    const page = await open(name, READY);
    await older(page);
    await page.evaluate(() => { const hear = real.asBootloader; let n = 0; real.asBootloader = function () { hear.call(this); if (this.half?.next === 20 && !n++) real.unplug(); }; });
    await page.click("[data-do=connect]");
    await page.waitForSelector("#firmware [role=alert]");
    check(`${name}: there's half a program on it`, await page.evaluate(() => real.half?.next > 0));
    await page.evaluate(() => { real.plugIn(); real.turnOn(true); });
    await page.click("[data-do=again]");
    await page.waitForSelector("#ready .save, #firmware [data-do=keep]");
    check(`${name}: it just goes on`, (await onIt(page)).runs === "beowulf" && (await page.locator("#ready .save").count()) === 1);
  },
  // In flash mode one radio looks like any other. So the page asks, also when it has copies: they may be another radio's.
  async "flash mode always asks"(name) {
    const page = await open(name, READY);
    await page.evaluate(async () => { const c = await T["computer.js"].Copies.open(); await c.keep("SOMEBODY", "memory-chip-2026-12-31.bin", new Uint8Array(99)); });
    await page.reload();
    await page.evaluate(() => real.turnOn(true));
    await page.click("[data-do=connect]");
    await page.waitForSelector("#firmware [data-do=keep]");
    check(`${name}: it says that it can't see which radio it is`, /can't see which radio/.test(await text(page, "#firmware .what")), await text(page, "#firmware .what"));
    await picture(page, "unseen");
    await page.evaluate(() => real.turnOn());
    await page.click("#firmware [data-do=keep]");
    await page.waitForSelector("#check input");
    check(`${name}: turned on normally, it's copied first`, (await text(page, "#copy .what")).includes("copied"));
  },
  // It was in the middle of getting Beowulf, and this page doesn't know: the button that catches the eye leads on, not in a circle.
  async "flash mode, on without a copy"(name) {
    const page = await open(name, READY);
    await page.evaluate(() => real.turnOn(true));
    await page.click("[data-do=connect]");
    await page.click("#firmware .go");
    await page.waitForSelector("#ready .save");
    check(`${name}: without a copy it goes on`, (await onIt(page)).runs === "beowulf");
  },
};

/** Text that's hard to read: less contrast than 4.5 to what's behind it. */
const pale = page => page.evaluate(() => {
  const canvas = document.createElement("canvas").getContext("2d", {willReadFrequently: true});
  const rgba = c => { canvas.clearRect(0, 0, 1, 1); canvas.fillStyle = c; canvas.fillRect(0, 0, 1, 1); const d = canvas.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const over = (a, b) => a.slice(0, 3).map((x, i) => x * a[3] + b[i] * (1 - a[3])).concat(1);
  const light = c => { const [r, g, b] = c.map(x => (x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const found = [];
  for (const e of document.querySelectorAll("main :not(svg *)")) {
    if (![...e.childNodes].some(n => n.nodeType === 3 && n.data.trim()) || !e.checkVisibility() || e.closest(":disabled,.unseen")) continue;
    let back = [255, 255, 255, 1], seen = 1;
    const line = [];
    for (let p = e; p; p = p.parentElement) line.unshift(p);
    for (const p of line) { back = over(rgba(getComputedStyle(p).backgroundColor), back); seen *= getComputedStyle(p).opacity; }
    const ink = rgba(getComputedStyle(e).color), a = light(over([...ink.slice(0, 3), ink[3] * seen], back)), b = light(back), ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    if (ratio < 4.5) found.push(`${e.textContent.trim().slice(0, 30)}: ${ratio.toFixed(1)}`);
  }
  return found;
});

/** The pretend radio that everybody can try, once through, and whether everything can be read and fits on the screen. */
async function lookAt(name, options) {
  const page = await open(name, EARLY, {serial: false, ...options}), sizes = [];
  const looks = async step => {
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), hard = await pale(page);
    if (wide > 0) sizes.push(`${step} is ${wide} too wide`);
    sizes.push(...hard.map(h => `${step}: ${h}`));
    await picture(page, `${name}-${step}`);
  };
  await looks("1-connect");
  await page.click("[data-do=pretend]");
  await page.waitForSelector("#copy [role=progressbar]");
  await looks("2-copy");
  await page.waitForSelector("#check input");
  await looks("3-check");
  await page.fill("#check input", "5RHBK");
  await page.click("#check .go");
  await looks("3-other");
  await answer(page);
  await page.waitForSelector("#firmware .save");
  await looks("4-replace");
  await page.click("#firmware .save");
  await page.click("#firmware [data-do=replace]");
  await page.waitForSelector("#firmware [data-do=hands]");
  await looks("4-hold");
  await page.click("[data-do=hands]");
  await page.waitForSelector("#firmware [role=progressbar]");
  await looks("4-flash");
  await page.waitForSelector("#lists [role=progressbar]");
  await looks("5-lists");
  await page.waitForSelector("#ready .save", {timeout: 40_000});
  if (pictures) await page.waitForTimeout(2500);
  await looks("6-ready");
  for (const d of await page.locator("details").all()) await d.locator("summary").click();
  await looks("7-help");
  check(`${name}: everything fits and can be read`, !sizes.length, sizes.join("\n      "));
  check(`${name}: nothing was asked of anybody else`, page.asked.length === 1);
}

/** The way back with the pretend radio, once through, and whether everything can be read and fits. */
async function lookBack(name, options) {
  const page = await open(name, STOCK + "#back", options), sizes = [];
  const looks = async step => {
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), hard = await pale(page);
    if (wide > 0) sizes.push(`${step} is ${wide} too wide`);
    sizes.push(...hard.map(h => `${step}: ${h}`));
    await picture(page, `${name}-${step}`);
  };
  await looks("back-1-files");
  await page.click("#files [data-do=pretend]");
  await page.waitForSelector("#letters [data-do=replace]");
  await looks("back-3-sure");
  await page.click("#letters [data-do=replace]");
  await page.waitForSelector("#letters [role=progressbar]");
  await looks("back-3-letters");
  await page.waitForSelector("#stock [role=progressbar]", {timeout: 40_000});
  await looks("back-4-stock");
  await page.waitForSelector("#home .save", {timeout: 40_000});
  await looks("back-5-home");
  check(`${name}, back: everything fits and can be read`, !sizes.length, sizes.join("\n      "));
  check(`${name}, back: a pretend radio takes nobody's files`, page.asked.length === 1);
}

const only = process.env.ONLY;
await Promise.all([
  ...Object.entries(tests).map(([name, test]) => (!only || name.includes(only)) && test(name).catch(e => check(name, false, e.message.split("\n").slice(0, 3).join(" ")))),
  ...Object.entries({"desktop light": {colorScheme: "light"}, "desktop dark": {colorScheme: "dark"}, "phone light": {...pw.devices["Pixel 7"], colorScheme: "light"}, "phone dark": {...pw.devices["iPhone SE"], colorScheme: "dark"},
    "small window": {viewport: {width: 800, height: 700}}})
    .flatMap(([name, options]) => (!only || name.includes(only)) ? [lookAt, lookBack].map(f => f(name.replace(" ", "-"), options).catch(e => check(name, false, e.message.split("\n").slice(0, 3).join(" ")))) : []),
]);
await browser.close();
server.close();
fs.rmSync(temp, {recursive: true});
console.log(bad ? `${bad} FAIL` : "all fine");
process.exit(bad ? 1 : 0);
