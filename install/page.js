// The page: shows what radio.js is doing, and asks the owner what it wants to know.
//
// This file is part of Beowulf, GPL-3.0.
import {Loader, Trouble, fits} from "./radio.js";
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
new ResizeObserver(() => look()).observe($("#stage"));

/** The radio's screen: dark, factory, board, or one of the pictures taken in the emulator. */
function screen(what) {
  const n = about.pictures.indexOf(what);
  all("[data-shows]").forEach(e => { e.style.display = e.dataset.shows === (n < 0 ? what : "picture") ? "" : "none"; });
  if (n >= 0) $("#frame").setAttribute("viewBox", `0 ${n * 128} 160 128`);
}

// --- the steps ---

const STEPS = ["connect", "copy", "check", "firmware", "lists", "ready"];
const TICK = '<svg fill="none" stroke="var(--good)" stroke-width="6" aria-label="Done"><path d="M3 14l8 8L25 5"/></svg>';
const can = {able: "serial" in navigator, unable: !("serial" in navigator), finished: about.ready, early: !about.ready};
// `radio` is the pretend one, `port` the cable to a real one. `state`: before, flashing (it has no whole firmware now), lists (Beowulf runs), done.
let now = null, radio = null, port = null, copies = null, said = null, files = null, began = 0, work = "", state = "before", onlyCopy = false;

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
  if (now === "connect") return;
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
  if (["chip", "lists", "words"].includes(what)) screen(`percent ${Math.round(share * 20) * 5}`);
}

/** Waits for the owner's answer. */
const answered = () => new Promise(done => { said = done; });

const FOUND = {factory: "It's on, with the factory firmware.", kestrel: "It's on, with Kestrel or Radio-Mod.", flash: "It's in flash mode."};
const owner = {
  tell(what, d = {}) {
    if (what === "found") {
      result("connect", FOUND[d.who] ?? `It has Beowulf ${d.version}.`);
      if (d.who === "beowulf") screen("percent 0");
      if (onlyCopy) return go("copy", d.who === "factory" ? "copy" : "copy-chip");
      if (d.who === "kestrel") result("check", "Kestrel runs on it, so it's the right one.", true);
      if (d.who === "factory" || d.who === "kestrel") return go("copy", d.who === "factory" ? "copy" : "copy-chip");
      result("copy", d.who === "beowulf" ? "Your settings and channels stay." : "Not possible in flash mode.", true);
      result("check", d.who === "beowulf" ? "It has Beowulf already, so it's the right one." : "Not possible in flash mode.", true);
      go("firmware", "flash");
    } else if (what === "same") {
      result("connect", `It has Beowulf ${d.version} already.`);
      screen("percent 0");
      for (const s of ["copy", "check", "firmware"]) result(s, "Not needed.", true);
      go("lists", "lists");
    } else if (what === "kept") {
      if (now === "copy") result("copy", d.name.startsWith("memory-chip") ? "The whole memory chip is copied." : "Channels, settings and calibration are copied.");
    } else if (what === "hold") {
      go("firmware", "hold");
      look("sides");
      screen("off");
    } else if (what === "flashing") {
      go("firmware", "flash");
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
    can.plain = d.plain;
    go("firmware", what === "no copy" ? "uncopied" : "replace");
    look("whole");
    return await answered() === "replace";
  },
  progress(what, share) {
    if (what === "lists" && work === "chip") { go("lists", "lists"); }
    // The languages and the large letters are a few small blocks after the lists: no bar of their own.
    if (what === "words") return;
    if (what === "lists") result("lists", "Repeaters, airports, weather and FM stations are on it.");
    progress(what, share);
  },
};

const TITLES = {gone: "The cable is out.", plug: "The plug isn't all the way in.", nobody: "Nobody answers.", silent: "The radio fell silent.", board: "Beowulf doesn't fit this radio.",
  battery: "The battery is too low.", "no way back": "All right, your radio stays as it is.", port: "The cable can't be opened.", calibration: "Something's wrong with the calibration.",
  flash: "The radio is in flash mode."};
// What it means if the talk breaks off, and what helps.
const BROKEN = {
  before: "Nothing was changed. Is the plug all the way in, and the radio on? Then start again.",
  flashing: "The radio has no whole firmware now, so its screen stays dark. That's no harm. Hold both small buttons on its left side, orange and black, while you turn it on, and start again.",
  lists: "Beowulf is on the radio already, only its lists aren't complete. Start again, and they are.",
};

function trouble(e) {
  const box = $(`#${now} .what`), broken = ["gone", "silent", "flashing"].includes(e.kind);
  box.replaceChildren(fill("trouble"));
  if (e.kind === "no way back") $(".note", box).classList.add("calm");
  $("[data-part=title]", box).textContent = TITLES[e.kind] ?? "That didn't work.";
  $("[data-part=text]", box).textContent = broken ? BROKEN[state] : e.kind === "nobody" ? "Is the radio on, with its normal screen? Is the plug all the way in, without a gap? It takes some force." : e.message;
  $("[data-do]", box).dataset.do = ["board", "no way back"].includes(e.kind) ? "fresh" : "again";
  unplugged = e.kind === "gone";
  show();
  look(broken && state === "flashing" ? "sides" : broken || ["plug", "nobody"].includes(e.kind) ? "plug" : "whole");
  document.title = "Put Beowulf on your radio";
}

// --- the work ---

const unpack = async id => {
  const b = Uint8Array.from(atob($("#" + id).textContent), c => c.charCodeAt(0));
  return new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
};

function forget() {
  now = null;
  state = "before";
  unplugged = false;
  for (const s of STEPS) for (const k of ["result", "skipped"]) delete $("#" + s).dataset[k];
}

function fresh() {
  forget();
  radio = port = null;
  $("#tag").hidden = true;
  $("#label").textContent = "UV-5RM";
  document.title = "Put Beowulf on your radio";
  go("connect", "connect");
  look("first");
  screen("factory");
}

async function start() {
  forget();
  // Until a real radio has had Beowulf, real ones are only copied.
  onlyCopy = !about.ready && !radio;
  go("connect", "asking");
  look("whole");
  let cable = null, awake = null, why = null;
  try {
    files ??= {program: await unpack("program"), lists: await unpack("pack"), words: await unpack("words")};
    try {
      cable = await Cable.open(radio ?? port);
    } catch {
      throw new Trouble("port", "Perhaps another program is using it, such as CHIRP: close that, and start again. On Linux your account may lack the right to use it, see below.");
    }
    awake = await navigator.wakeLock?.request("screen").catch(() => null);
    const loader = new Loader(cable, owner, files, copies);
    if (onlyCopy) {
      await loader.backup();
      go("copy", "copied");
    } else {
      await loader.install();
    }
  } catch (e) {
    if (!(e instanceof Trouble)) console.error(e);
    why = e;
  } finally {
    awake?.release();
    await cable?.close();
  }
  if (why?.kind === "no copy") start();  // the owner has turned it on normally
  else if (why) trouble(why);
}

async function choose(filters) {
  $("#tag").hidden = true;
  copies = await saved;
  try {
    port = await navigator.serial.requestPort({filters});
  } catch (e) {
    go("connect", "nothing");
    if (e.name === "SecurityError") {
      $("#connect .note").innerHTML = self === top ? "<b>The browser didn't let this page use a cable.</b>It asks you for that. If you said no, choose again." :
        "<b>This page may not use the cable here.</b>Open it in a window of its own, on a computer.";
    }
    return;
  }
  radio = null;
  start();
}

// The chips in programming cables: WCH, Prolific, FTDI, Silicon Labs.
const CHIPS = [0x1A86, 0x067B, 0x0403, 0x10C4].map(usbVendorId => ({usbVendorId}));
const saved = Copies.open();

const DO = {
  fresh,
  connect: () => choose(CHIPS),
  every: () => choose([]),
  pretend() {
    window.pretend = radio = new Pretend({which: Math.floor(Math.random() * 200)});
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
  know: () => ready(),
  replace: () => said?.("replace"),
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
  if (b?.classList.contains("go")) b.disabled = !($("#firmware .save")?.dataset.saved && $("#firmware [data-do=know]").checked);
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
addEventListener("beforeunload", e => { if ((state === "flashing" || state === "lists") && !$(".now [role=alert]")) e.preventDefault(); });

$("#early").hidden = about.ready;
$("#footer").textContent = `Beowulf ${about.version}, free software under the GPL 3. Lists of ${about.date}: repeaters from HearHam and from the clubs that run them, airports from the FAA, FM stations from the FCC, weather stations from the National Weather Service.`;
fresh();
