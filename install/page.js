// The page: shows what radio.js is doing, and asks the owner what it wants to know.
//
// This file is part of Beowulf, GPL-3.0.
import {Loader, Trouble, checked, fits} from "./radio.js";
import {Cable, Copies, zip} from "./computer.js";
import {Pretend} from "./pretend.js";

const $ = (q, from = document) => from.querySelector(q);
const all = (q, from = document) => [...from.querySelectorAll(q)];
const about = JSON.parse($("#about").textContent);
const pause = ms => new Promise(done => setTimeout(done, ms));

// --- the drawing ---

const KEYS = ["menu", "▲", "▼", "exit", "1", "2", "3", "✱", "4", "5", "6", "0", "7", "8", "9", "#"];
$("#pad").innerHTML = KEYS.map((k, i) => {
  const x = 118 + i % 4 * 66, y = 476 + (i >> 2) * 54, mark = {menu: ["#3ddc5b", "M0 0h4v11h16v5H0zM7 0h13v5H7z"], exit: ["#ff4343", "M16 0h4v16H0v-5h16zM0 0h13v5H0z"]}[k];
  return `<rect class="key" id="key-${i}" x="${x}" y="${y}" width="62" height="43" rx="10"/>` +
    (mark ? `<path d="${mark[1]}" fill="${mark[0]}" transform="translate(${x + 21} ${y + 14})"/>`
      : `<text x="${x + 31}" y="${y + 29}" text-anchor="middle" fill="#f4f4f7" font-family="Red Hat Text" font-weight="600" font-size="21">${k}</text>`);
}).join("");

// What the drawing can show: the part to look at, what's lit, the words beside it, and the plug.
const VIEWS = {
  whole: {box: [52, -20, 440, 770]},
  first: {box: [52, -20, 440, 770], plug: "enters"},
  plug: {box: [232, 120, 250, 290], plug: "loose"},
  eight: {box: [78, 40, 406, 710], lit: ["#key-13", "#knob"], say: ["#say-eight", "#say-on"]},
  sides: {box: [-66, 40, 550, 450], lit: ["#s1", "#s2", "#knob"], say: ["#say-both", "#say-on"]},
  screen: {box: [96, 84, 304, 292]},
};
let view = "whole";

function look(name = view) {
  view = name;
  const {box: [x, y, w, h], lit = [], say = [], plug = ""} = VIEWS[name], {width, height} = $("#stage").getBoundingClientRect(), z = Math.min(width / w, height / h);
  $("#camera").style.transform = `translate(${(width - w * z) / 2 - x * z}px,${(height - h * z) / 2 - y * z}px) scale(${z})`;
  all(".lit").forEach(e => e.classList.remove("lit"));
  lit.forEach(q => $(q).classList.add("lit"));
  all(".say").forEach(e => e.classList.toggle("on", say.includes("#" + e.id)));
  $("#plug").setAttribute("class", unplugged ? "out" : plug);
}
let unplugged = false;
/** Which files have been written so far. The bar goes by that: who has the lists already sees it begin with police and fire. */
const written = new Set();
new ResizeObserver(() => look()).observe($("#stage"));

/** The radio's screen: dark, factory, board, or one of the pictures taken in the emulator. */
function screen(what) {
  const n = about.pictures.indexOf(what);
  all("[data-shows]").forEach(e => { e.style.display = e.dataset.shows === (n < 0 ? what : "picture") ? "" : "none"; });
  if (n >= 0) $("#frame").setAttribute("viewBox", `0 ${n * 128} 160 128`);
}

// --- the steps ---

// Two ways through the page, each with its steps: to Beowulf, and back to Baofeng's firmware.
const WAYS = {there: ["connect", "copy", "check", "firmware", "lists", "ready"], back: ["files", "plug-in", "letters", "stock", "home"]};
let way = "there", STEPS = WAYS.there;
const back = () => way === "back";
// What goes into the memory chip after the lists, in this order.
const REST = ["words", "languages", "exams"];
const TITLE = () => back() ? "Back to the factory firmware" : "Put Beowulf on your radio";
const TICK = '<svg fill="none" stroke="currentColor" stroke-width="4" aria-label="Done"><path d="M3 12l5 5L19 5"/></svg>';
const can = {able: "serial" in navigator, unable: !("serial" in navigator), finished: about.ready, early: !about.ready, firefox: "serial" in navigator && /Firefox\//.test(navigator.userAgent)};
// `radio` is the pretend one, `port` the cable to a real one. `state`: before, flashing (it has no whole firmware now), lists (Beowulf runs), done.
// `working`: a run is under way, `ended` is when the last one has let go of the cable, and `leave` ends one that waits for an answer.
let working = false, ended = Promise.resolve(), leave = null;
let hadBeowulf = false, now = null, radio = null, port = null, copies = null, said = null, files = null, stock = null, began = 0, work = "", state = "before", onlyCopy = false;

/** Begins a step, with one of the templates in it. The ones before it are done. */
function go(step, template) {
  const first = now !== step;
  now = step;
  STEPS.forEach((s, i) => {
    const li = $("#" + s), n = i - STEPS.indexOf(step);
    li.className = n < 0 ? "done" : n > 0 ? "later" : "now";
    li.toggleAttribute("aria-current", !n);
    $("b", li).innerHTML = n < 0 ? li.dataset.skipped ? "–" : TICK : i + 1;
    if (n > 0) { $(".what", li).textContent = ""; delete li.dataset.skipped; }
    if (n < 0 && li.dataset.result !== undefined) { $(".what", li).innerHTML = "<p class=soft></p>"; $("p", li).textContent = li.dataset.result; }
  });
  $(`#${step} .what`).replaceChildren(fill(template));
  all(".now .bar").forEach(whole);
  if (first) $("#news").textContent = $(`#${step} h2`).textContent;
  work = "";
  show();
}

/** Moves the page so that the whole step can be seen, or at least its beginning. */
function show() {
  if (now === STEPS[0]) return;
  const li = $("#" + now), {scrollMarginTop, scrollMarginBottom} = getComputedStyle(li), fits = li.offsetHeight + parseFloat(scrollMarginTop) + parseFloat(scrollMarginBottom) <= innerHeight;
  li.scrollIntoView({block: fits ? "nearest" : "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth"});
}

function fill(template) {
  const part = $("#t-" + template).content.cloneNode(true);
  all("[data-if]", part).forEach(e => { if (!{...can, pretending: radio}[e.dataset.if]) e.remove(); });
  all("[data-is]", part).forEach(e => { e.textContent = about[e.dataset.is].toLocaleString("en-US"); });
  // As long as no real radio has it, or if this browser can't: the pretend one first.
  if (!can.able || !about.ready) for (const e of all("[data-do=pretend]", part)) {
    e.className = "go";
    e.parentNode.prepend(e);
    $("[data-do=connect]", e.parentNode)?.setAttribute("class", "plain");
  }
  return part;
}

function result(step, text, skipped = false) {
  const li = $("#" + step);
  li.dataset.result = text;
  if (skipped) li.dataset.skipped = 1; else delete li.dataset.skipped;
}

const minutes = s => s > 90 ? `about ${Math.ceil(s / 60)} minutes left` : s > 5 ? `about ${Math.ceil(s / 5) * 5} seconds left` : "";

/** Gives a bar as many cells as fit, none of them cut off. */
function whole(bar) {
  const {width} = bar.getBoundingClientRect(), cells = Math.max(1, Math.round((width + 3) / 10));
  bar.style.setProperty("--cell", (width + 3) / cells + "px");
  return cells;
}

function progress(what, share) {
  const box = $(`#${now} .what`);
  if (work !== what) {
    work = what;
    began = performance.now();
    if (!$("[role=progressbar]", box)) box.append(fill("bar"));
  }
  const bar = $("[role=progressbar]", box), cells = whole(bar), percent = Math.floor(share * 100);
  bar.firstChild.style.width = `calc(var(--cell) * ${Math.round(share * cells)} - 3px)`;
  bar.setAttribute("aria-valuenow", percent);
  bar.setAttribute("aria-label", $("h2", box.parentNode).textContent);
  $("[data-part=percent]", box).textContent = percent + " %";
  const passed = (performance.now() - began) / 1000;
  $("[data-part=left]", box).textContent = share > 0.04 && passed > 1 ? minutes(passed * (1 - share) / share) : "";
  document.title = `${percent} % · Beowulf`;
  if (["chip", "lists", "rest", "letters"].includes(what)) screen(`percent ${Math.round(share * 20) * 5}`);
}

/** Waits for the owner's answer. If they go somewhere else on this page instead, `leave` ends the whole run. */
const answered = () => new Promise((done, left) => {
  said = answer => { leave = said = null; done(answer); };
  leave = () => { leave = said = null; left(new Left()); };
});
class Left extends Error {}

const FOUND = {factory: "It's on, with the factory firmware.", kestrel: "It's on, with Kestrel or Radio-Mod.", flash: "It's in flash mode."};
const owner = {
  tell(what, d = {}) {
    if (what === "found") {
      hadBeowulf ||= d.who === "beowulf";
      if (d.who !== "flash") state = "before";
      result("connect", FOUND[d.who] ?? `It has Beowulf ${d.version}.`);
      if (d.who === "beowulf") screen("percent 0");
      if (onlyCopy) return go("copy", d.who === "factory" ? "copy" : "copy-chip");
      if (d.who === "kestrel") result("check", "Kestrel runs on it, so it's the right one.", true);
      if (d.who === "factory" || d.who === "kestrel") return go("copy", d.who === "factory" ? "copy" : "copy-chip");
      result("copy", d.who === "beowulf" ? "Your settings and channels stay." : "Not possible in flash mode.", true);
      result("check", d.who === "beowulf" ? "It has Beowulf already, so it's the right one." : "Not possible in flash mode.", true);
      go("firmware", "flash");
    } else if (what === "same") {
      state = "lists";
      result("connect", `It has Beowulf ${d.version} already.`);
      screen("percent 0");
      for (const s of ["copy", "check", "firmware"]) result(s, "Not needed.", true);
      go("lists", "lists");
    } else if (what === "kept") {
      if (now === "copy") result("copy", d.name.startsWith("memory-chip") ? "The whole memory chip is copied." : "Channels, settings and calibration are copied.");
    } else if (what === "back found") {
      if (d.who !== "flash") state = "before";
      if (d.baofeng) can.baofeng = d.baofeng;
      result("plug-in", d.who === "beowulf" ? `It has Beowulf ${d.version}, and Baofeng's ${d.baofeng} fits it.` : FOUND.flash);
      if (d.who === "beowulf") screen("percent 0");
    } else if (what === "starts") {
      go("stock", "starts");
      screen("off");
    } else if (what === "stocked") {
      result("stock", `Baofeng's ${d.baofeng} is on it.`);
      $("#label").textContent = "UV-5RM";
      go("home", "home");
      document.title = "Done · Beowulf";
      state = "done";
      look("screen");
      screen("factory");
    } else if (what === "hold") {
      go(back() ? "stock" : "firmware", "hold");
      look("sides");
      screen("off");
    } else if (what === "flashing") {
      if (back() && $("#letters").dataset.result === undefined) result("letters", "They were back already.", true);
      go(back() ? "stock" : "firmware", "flash");
      look("whole");
      screen("off");
      state = "flashing";
    } else if (what === "installed") {
      result("firmware", `Beowulf ${d.version} is on it.`);
      $("#label").textContent = "BEOWULF";
      state = "lists";
      go("lists", "lists");
      screen("percent 0");
    } else if (what === "chip") {
      go("lists", "chip");
    } else if (what === "up to date") {
      result("lists", "It has all of them already.");
    } else if (what === "done") {
      can.unkept = !radio && copies.unkept;
      can.updated = hadBeowulf;
      can.first = !hadBeowulf;
      go("ready", "ready");
      document.title = "Done · Beowulf";
      state = "done";
      look("screen");
      screen("hello");
      setTimeout(() => { if (now === "ready") screen("question"); }, 2500);
    }
  },
  async ask(what, d = {}) {
    if (what === "board") {
      go("check", "check");
      look("eight");
      screen("board");
      $("#first").textContent = radio ? "5RHNRF" : "?";
      if (matchMedia("(hover: hover)").matches) $("#check input").focus({preventScroll: true});
      const line = await answered();
      result("check", `It says ${line.trim().toUpperCase()}. That's the right one.`);
      look("whole");
      screen("factory");
      return line;
    }
    if (what === "back" || what === "halfway") {
      if (what === "halfway") {
        result("letters", "They're back already.", true);
        // This page has seen itself how it was interrupted, and which radio it is.
        if (state === "flashing") return can.baofeng;
        go("stock", "halfway");
        look("whole");
        return answered();
      }
      go("letters", "sure");
      $("#letters [data-part=baofeng]").textContent = d.baofeng;
      look("whole");
      if (await answered() !== "replace") return false;
      // From here on Beowulf has no lists any more.
      state = "letters";
      go("letters", "letters");
      return true;
    }
    // This page has begun to replace its firmware, and seen how something interrupted that: so it knows which radio it is, and has asked already.
    if (what === "unseen" && state === "flashing") return true;
    go("firmware", what === "unseen" ? "unseen" : "replace");
    look("whole");
    return await answered() === "replace";
  },
  progress(what, share) {
    // The apps are written in a few seconds. Then come the lists, and police and fire, which are nearly as many. They share a bar, and what the radio has already takes none of it.
    if (["apps", "lists", "safety"].includes(what)) {
      if (work === "chip") go("lists", "lists");
      written.add(what);
      const from = {apps: 0, lists: 0.06, safety: written.has("lists") ? 0.55 : written.has("apps") ? 0.06 : 0}[what], to = {apps: 0.06, lists: 0.55, safety: 1}[what];
      if (what !== "apps") result("lists", "Repeaters, airports, police and fire, weather and FM stations are on it.");
      [what, share] = ["lists", from + share * (to - from)];
    }
    // And so do the letters and the voice on the way back.
    if (what === "letters" || what === "voices") {
      written.add(what);
      result("letters", "Baofeng's letters and its voice are where they were.");
      [what, share] = ["letters", what === "letters" ? share * 0.45 : written.has("letters") ? 0.45 + share * 0.55 : share];
    }
    // The large letters, the languages and the license questions come last. That's most of a minute with a bar of its own, or it would look as if everything were over while the radio still needs its cable.
    if (REST.includes(what)) {
      const long = REST.map(k => files[k].length), n = REST.indexOf(what), sum = list => list.reduce((a, b) => a + b, 0);
      if (work !== "rest") go("lists", "rest");
      if ($("#lists").dataset.result === undefined) result("lists", "Its letters, languages and license questions are new.");
      return progress("rest", (sum(long.slice(0, n)) + share * long[n]) / sum(long));
    }
    // At the end of the way back it's only read, to compare.
    if (back() && what === "copy") return;
    progress(what, share);
  },
};

const TITLES = {gone: "The cable is out.", plug: "The plug isn't all the way in.", nobody: "Nobody answers.", silent: "The radio fell silent.", board: "Beowulf doesn't fit this radio.",
  battery: "The battery is too low.", "no way back": "All right, your radio stays as it is.", port: "The cable can't be opened.", calibration: "Something's wrong with the calibration.",
  flash: "The radio is in flash mode.", back: "All right, nothing was changed.", "stock already": "It has the factory firmware already.", "no stock": "This page doesn't know what fits.", kestrel: "It has Kestrel or Radio-Mod.",
  files: "The files can't be fetched.", damaged: "The file isn't what it should be.", starting: "It doesn't answer yet."};
// What it means if the talk breaks off, and what helps.
const BROKEN = {
  before: "Nothing was changed. Is the plug all the way in, and the radio on? Then start again.",
  flashing: "The radio has no whole firmware now, so its screen stays dark. That's no harm. Hold both small buttons on its left side, orange and black, while you turn it on, and start again.",
  lists: "Beowulf is on the radio already, only its lists aren't complete. Start again, and they are.",
  letters: "Beowulf is still on the radio, only its lists are gone. Start again, and it goes on from there.",
};

function trouble(e) {
  // With half a program on it a radio can't answer, whatever the plug is like: only the two buttons help.
  const box = $(`#${now} .what`), broken = ["gone", "silent", "flashing"].includes(e.kind) || e.kind === "nobody" && state === "flashing";
  box.replaceChildren(fill("trouble"));
  if (["no way back", "back", "stock already"].includes(e.kind)) $(".note", box).classList.add("calm");
  $("[data-part=title]", box).textContent = TITLES[e.kind] ?? "That didn't work.";
  $("[data-part=text]", box).textContent = broken ? BROKEN[state] : e.kind === "nobody" ? "Is the radio on, with its normal screen? Is the plug all the way in, without a gap? It takes some force." : e.message;
  // The browser's list shows other things with a plug, too.
  $("[data-part=other]", box).hidden = !!radio || !["nobody", "port", "silent"].includes(e.kind);
  $("[data-do]", box).dataset.do = now === "files" ? "get" : ["board", "no way back", "back", "stock already", "no stock", "kestrel"].includes(e.kind) ? "fresh" : "again";
  unplugged = e.kind === "gone";
  show();
  look(broken && state === "flashing" ? "sides" : broken || ["plug", "nobody"].includes(e.kind) ? "plug" : "whole");
  document.title = TITLE();
}

// --- the work ---

const unpack = async id => {
  const b = Uint8Array.from(atob($("#" + id).textContent), c => c.charCodeAt(0));
  return new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
};

/** Baofeng's two files, from GitHub, and only if they're exactly the ones this page knows. */
async function fetched() {
  const {from, files: list} = about.stock, all = Object.values(list).reduce((n, f) => n + f.size, 0), out = {};
  let have = 0;
  for (const [what, {name, size, sum}] of Object.entries(list)) {
    let answer, b = new Uint8Array(size), at = 0;
    try {
      answer = await fetch(from + name, {credentials: "omit", referrerPolicy: "no-referrer"});
      if (!answer.ok) throw new Error(answer.status);
      for (const reader = answer.body.getReader(); ;) {
        const {done, value} = await reader.read();
        if (done) break;
        if (at + value.length > size) throw new Error("too long");
        b.set(value, at);
        at += value.length;
        progress("files", (have += value.length) / all);
      }
    } catch {
      throw new Trouble("files", "Is this computer on the internet? Nothing was changed on your radio.");
    }
    const is = Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", b)), x => x.toString(16).padStart(2, "0")).join("");
    if (at !== size || is !== sum) throw new Trouble("damaged", "What arrived isn't the file this page knows, so it isn't used. Nothing was changed on your radio.");
    out[what] = b;
  }
  return out;
}

const unpacked = async () => ({program: await unpack("program"), lists: await unpack("pack"), safety: await unpack("safety"), words: await unpack("words"), languages: await unpack("languages"), exams: await unpack("exams"), apps: await unpack("apps")});

function forget() {
  now = null;
  if (state !== "flashing") state = "before";
  unplugged = false;
  written.clear();
  for (const s of STEPS) for (const k of ["result", "skipped"]) delete $("#" + s).dataset[k];
  if (back() && stock) result("files", "Baofeng's firmware, its letters and its voice are here, and nothing in them was changed.");
}

/** Which way: the address says so, so that a link can lead to either. */
function turn() {
  way = location.hash === "#back" ? "back" : "there";
  STEPS = WAYS[way];
  all("li.now").forEach(e => e.classList.remove("now"));  // or the hidden way would have one, too
  all("[data-way]").forEach(e => { e.hidden = e.dataset.way !== way; });
  // What no real radio has been through yet, that's said.
  all("[data-untried]").forEach(e => { e.hidden ||= !about.ready || about.tried.includes(e.dataset.untried); });
  $("#steps").hidden = back();
  $("#steps-back").hidden = !back();
  all("#ways a").forEach(a => a.toggleAttribute("aria-current", a.hash === "#" + way));
}

function fresh() {
  leave?.();
  state = "before";
  turn();
  if (radio) stock = null;  // those were pretend ones
  forget();
  hadBeowulf = false;  // perhaps it's another radio now
  radio = port = null;
  $("#tag").hidden = true;
  $("#label").textContent = "UV-5RM";
  document.title = TITLE();
  if (back() && !stock) go("files", "files");
  else go(back() ? "plug-in" : "connect", back() ? "plug-in" : "connect");
  look("first");
  screen(back() ? "hello" : "factory");
}

async function start() {
  forget();
  // Until a real radio has had Beowulf, real ones are only copied.
  onlyCopy = !about.ready && !radio;
  go(back() ? "plug-in" : "connect", "asking");
  look("whole");
  let cable = null, awake = null, why = null, over;
  const before = ended;
  ended = new Promise(done => { over = done; });
  working = true;
  try {
    await before;
    files ??= await unpacked();
    try {
      cable = await Cable.open(radio ?? port);
    } catch {
      throw new Trouble("port", "Perhaps another program is using it, such as CHIRP: close that, and start again. On Linux your account may lack the right to use it, see below.");
    }
    awake = await navigator.wakeLock?.request("screen").catch(() => null);
    const loader = new Loader(cable, owner, files, copies);
    if (back()) {
      await loader.stock(stock);
    } else if (onlyCopy) {
      await loader.backup();
      go("copy", "copied");
    } else {
      await loader.install();
    }
  } catch (e) {
    if (!(e instanceof Trouble || e instanceof Left)) console.error(e);
    why = e;
  } finally {
    awake?.release();
    await cable?.close();
    working = false;
    over();
  }
  if (why instanceof Left) return;  // the page shows something else by now
  if (why?.kind === "unseen") start();  // the owner has turned it on normally
  else if (why) trouble(why);
}

async function choose(filters) {
  if (radio && back()) return fresh();  // the simulated radio's files aren't Baofeng's
  $("#tag").hidden = true;
  // First of all, and nothing before it takes time: the browser only asks within seconds after a click.
  try {
    port = await navigator.serial.requestPort({filters});
  } catch (e) {
    go(back() ? "plug-in" : "connect", "nothing");
    if (e.name === "SecurityError") {
      $(".now .note").innerHTML = self === top ? "<b>The browser didn't let this page use a cable.</b>It asks you for that. If you said no, choose again." :
        "<b>This page may not use the cable here.</b>Open it in a window of its own, on a computer.";
    }
    return;
  }
  copies = await saved;
  radio = null;
  start();
}

// The chips in programming cables: WCH, Prolific, FTDI, Silicon Labs. And the AIOC, a cable with a sound card in it, which shares its maker's number with many other things. Not in Firefox and its relatives: if they're shut off from the rest of the computer, as in a Flatpak, they see the cable but not whose
// chip is in it, and then the list would be empty.
const CHIPS = can.firefox ? [] : [...[0x1A86, 0x067B, 0x0403, 0x10C4].map(usbVendorId => ({usbVendorId})), {usbVendorId: 0x1209, usbProductId: 0x7388}];
const saved = Copies.open();

const DO = {
  fresh,
  connect: () => choose(CHIPS),
  every: () => choose([]),
  async get() {
    go("files", "asking");
    $("#files p").textContent = "Getting them.";
    $("#files .bar").remove();
    try {
      stock = await fetched();
    } catch (e) {
      return trouble(e);
    }
    forget();
    document.title = TITLE();
    go("plug-in", "plug-in");
    look("first");
  },
  async pretend() {
    const which = Math.floor(Math.random() * 200);
    if (back()) {
      files ??= await unpacked();
      radio = new Pretend({which, ...checked(files)});
      stock = radio.baofengs();
    } else {
      radio = new Pretend({which});
    }
    window.pretend = radio;
    copies = new Copies();
    $("#tag").hidden = false;
    start();
  },
  async again() {
    if (radio) radio.plugIn();
    else {
      // A cable that was out and is in again is a new one for the browser.
      const there = await navigator.serial.getPorts();
      if (!there.includes(port) || port.connected === false) port = there.find(p => p.connected !== false);
      if (!port) return choose(CHIPS);
    }
    start();
  },
  save(button) {
    const name = `beowulf-copy-${copies.last}.zip`, says = $("span", button);
    button.dataset.saved = 1;
    ready();
    if (radio) { says.textContent = "A real copy would be a file now"; return; }
    const a = Object.assign(document.createElement("a"), {download: name, href: URL.createObjectURL(new Blob([zip(copies.of(copies.last))], {type: "application/zip"}))});
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 60_000);
    says.textContent = `Saved as ${name}`;
  },
  replace: () => said?.("replace"),
  v022: () => said?.("V0.22"),
  v007: () => said?.("V0.07"),
  keep: () => said?.("keep"),
  async hands(button) {
    button.disabled = true;
    radio.turnOff();
    await pause(700);
    radio.turnOn(true);
  },
};

function ready() {
  const b = $("#firmware [data-do=replace]");
  if (b?.classList.contains("go")) b.disabled = !$("#firmware .save")?.dataset.saved;
}

document.addEventListener("click", e => {
  const b = e.target.closest("button[data-do],input[data-do]");
  if (b) DO[b.dataset.do]?.(b);
});
document.addEventListener("submit", e => {
  e.preventDefault();
  const line = new FormData(e.target).get("line"), other = $("[data-part=other]", e.target);
  if (!line.trim()) return $("input", e.target).focus();
  // Somebody may have mistyped it: ask once more before that's the end.
  if (!fits(line) && other.hidden) { other.hidden = false; $(".go", e.target).textContent = "Yes, that's what it says"; return; }
  said?.(line);
});
document.addEventListener("input", e => {
  const other = e.target.name === "line" && $("[data-part=other]", e.target.form);
  if (other) { other.hidden = true; $(".go", e.target.form).textContent = "That's what it says"; }
});
const busy = () => ["flashing", "lists", "letters"].includes(state) && !$(".now [role=alert]");
addEventListener("beforeunload", e => { if (busy()) e.preventDefault(); });
// The other way, but never while something is under way, unless that only waits for an answer.
addEventListener("hashchange", () => { if (working && !leave) history.replaceState(null, "", "#" + way); else { fresh(); scrollTo({top: 0}); } });

$("#early").hidden = about.ready;
$("#footer").textContent = `Beowulf ${about.version}, free software under the GPL 3. Lists of ${about.date}: repeaters from HearHam and from the clubs that run them, airports from the FAA, FM stations from the FCC, weather stations from the National Weather Service.`;
fresh();
