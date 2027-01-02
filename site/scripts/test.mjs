// Tries the whole site in a real browser: every page on four screens, light and dark, and what the front page and the page of the keys can do.
//   npx astro build && PLAYWRIGHT=/folder/with/node_modules/ node scripts/test.mjs [FOLDER FOR PICTURES]
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";
// BROWSER=firefox or webkit (the engine of Safari and of every iPhone) for another one than Chromium.
const engine = process.env.BROWSER ?? "chromium", kind = createRequire(process.env.PLAYWRIGHT || import.meta.url)("playwright-core")[engine];
// Firefox can't pretend to be a phone, only to have a small window.
const handheld = (is) => (engine === "firefox" ? { hasTouch: is } : { hasTouch: is, isMobile: is });
const dist = path.join(import.meta.dirname, "../dist"), out = process.argv[2];
const TYPES = { html: "text/html", js: "text/javascript", css: "text/css", wasm: "application/wasm", png: "image/png", svg: "image/svg+xml", woff2: "font/woff2" };
const serve = (more = {}) => new Promise((ok) => {
  const server = http.createServer((q, a) => {
    let f = path.join(dist, decodeURIComponent(q.url.split("?")[0]));
    if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, "index.html");
    const found = fs.existsSync(f);
    if (!found) f = path.join(dist, "404.html");
    a.writeHead(found ? 200 : 404, { "Content-Type": TYPES[f.split(".").pop()] ?? "application/octet-stream", ...more });
    a.end(fs.readFileSync(f));
  }).listen(0, "127.0.0.1", () => ok(server));
});
const site = await serve(), strict = await serve({ "Content-Security-Policy": "script-src 'self' 'unsafe-inline'" });
const base = (s = site) => `http://127.0.0.1:${s.address().port}`;
const browser = await kind.launch();
let bad = 0, good = 0;
const check = (what, ok, more = "") => { ok ? good++ : (bad++, console.log("FAIL  " + what, more)); return ok; };

const open = async (name, address, options = {}, server = site) => {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 }, ...options })).newPage();
  page.on("pageerror", (e) => check(`${name}: no errors`, false, e.message));
  // The strict server forbids WebAssembly on purpose, and Firefox says so.
  page.on("console", (m) => m.type() === "error" && !/404/.test(m.text()) && !(server === strict && /blocked WebAssembly/.test(m.text())) && check(`${name}: nothing in the console`, false, m.text()));
  page.on("request", (r) => { const u = new URL(r.url()); if (u.protocol.startsWith("http") && u.host !== new URL(base(server)).host) check(`${name}: asks nobody else`, false, r.url()); });
  await page.goto(base(server) + address);
  return page;
};
// WebKit without a graphics card paints slowly, and takes its time for everything else meanwhile.
const until = async (f, seconds = 12) => { for (let t = 0; t < seconds * (engine === "webkit" ? 60 : 20); t++) { if (await f()) return true; await new Promise((ok) => setTimeout(ok, 50)); } return false; };
const zip = (p) => p.evaluate(() => document.getElementById("stage").radio?.info()[8] ?? -1);
const caption = (p) => p.evaluate(() => document.querySelector("#stage .caption").textContent);
const on = (p) => until(() => p.evaluate(() => !!document.getElementById("stage").radio));
const shot = (p, name, more = {}) => out && p.screenshot({ path: path.join(out, name + ".png"), ...more });

const PAGES = ["/", "/features/", "/apps/", "/keys/", "/compare/", "/install/", "/about/", "/404.html"];
const SCREENS = { wide: { width: 1600, height: 1000 }, laptop: { width: 1366, height: 660 }, tablet: { width: 1024, height: 768 }, between: { width: 800, height: 1000 }, phone: { width: 390, height: 844 }, small: { width: 340, height: 640 } };

const looks = Object.entries(SCREENS).map(([screen, viewport], i) => async () => {
  for (const [j, address] of PAGES.entries()) {
    const name = `${screen} ${address}`, p = await open(name, address, { viewport, colorScheme: (i + j) % 2 ? "dark" : "light", ...handheld(viewport.width < 900) });
    await p.waitForTimeout(500);
    const w = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
    check(`${name}: nothing sticks out`, w[0] <= w[1], w);
    // Text that is cut off, or that has too little contrast to its ground.
    const poor = await p.evaluate(() => {
      const lum = ([r, g, b]) => { const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
      const rgb = (c) => { const m = c.match(/[\d.]+/g).map(Number); return c.startsWith("color(srgb") ? [m[0] * 255, m[1] * 255, m[2] * 255, m[3] ?? 1] : [...m.slice(0, 3), m[3] ?? 1]; };
      const found = [];
      for (const e of document.querySelectorAll("main *, header *, footer *")) {
        if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) || e.closest(".unseen,.radio,svg,.caption,.skip")) continue;
        if (![...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim())) continue;
        const s = getComputedStyle(e);
        if (e.scrollWidth > e.clientWidth + 2 && s.overflowX !== "visible" && e.clientWidth) found.push("cut off: " + e.textContent.trim().slice(0, 40));
        let g = e, ground = null, picture = false;
        while (g && !ground) { const b = getComputedStyle(g); if (b.backgroundImage !== "none") picture = true; const c = rgb(b.backgroundColor); if (c[3] > 0.95) ground = c; g = g.parentElement; }
        if (picture || !ground) continue;
        const [a, b] = [lum(rgb(s.color)), lum(ground)].sort((x, y) => y - x), c = (a + 0.05) / (b + 0.05), large = parseFloat(s.fontSize) >= 24 || (parseFloat(s.fontSize) >= 18.6 && +s.fontWeight >= 700);
        if (c < (large ? 3 : 4.5)) found.push(`${c.toFixed(1)}: ${e.textContent.trim().slice(0, 40)}`);
      }
      return [...new Set(found)].slice(0, 5);
    });
    check(`${name}: easy to read`, !poor.length, poor);
    // A button whose text takes two lines keeps some room above and below it.
    const tight = await p.evaluate(() => [...document.querySelectorAll("main .button,main .do,.pick span")].filter((b) => {
      if (!b.checkVisibility()) return false;
      const r = document.createRange();
      r.selectNodeContents(b);
      const t = r.getBoundingClientRect(), o = b.getBoundingClientRect();
      return t.top - o.top < 4 || o.bottom - t.bottom < 4;
    }).map((b) => b.textContent.trim().slice(0, 40)));
    check(`${name}: buttons have room for their text`, !tight.length, tight);
    const askew = await p.evaluate(() => [...document.querySelectorAll("main .button")].filter((b) => b.checkVisibility() && b.getBoundingClientRect().left < b.parentElement.getBoundingClientRect().left - 1).map((b) => b.textContent.trim()));
    check(`${name}: buttons stand in line`, !askew.length, askew);
    await shot(p, `${screen}${address.replace(/\W+/g, "-")}`, { fullPage: true });
    await p.context().close();
  }
});

const tests = [
  async function place() {
    const p = await open("a ZIP code", "/");
    check("the radio starts", await on(p));
    await p.fill("#zip input", "98101");
    check("a ZIP code sets the radio up", await until(async () => (await zip(p)) === 98101), await zip(p));
    check("and the page says what's near", /Magnolia, less than a mile away.*Kenmore Air, 1 mile north.*Seattle, 11 miles southeast.*41/s.test(await p.innerText("#near")), await p.innerText("#near"));
    await p.waitForTimeout(900);
    await shot(p, "test-place");
    // Another one, on a radio that's set up already.
    await p.fill("#zip input", "33040");
    check("another one, too", await until(async () => (await zip(p)) === 33040, 16), await zip(p));
    await p.fill("#zip input", "00000");
    check("one that nobody has", /knows no ZIP code that begins with 000/.test(await p.innerText("#zip output")));
    await p.fill("#zip input", "12");
    await p.click("#zip button");
    check("too few digits", /five digits/.test(await p.innerText("#zip output")));
    await p.locator("#map").scrollIntoViewIfNeeded();
    await until(() => p.evaluate(() => document.getElementById("map").classList.contains("drawn")));
    const b = await p.locator("#map canvas").nth(1).boundingBox();
    // Denver, somewhere near the middle of the west.
    await p.mouse.move(b.x + b.width * 0.345, b.y + b.height * 0.42);
    await p.waitForTimeout(100);
    await shot(p, "test-finger");
    await p.mouse.click(b.x + b.width * 0.345, b.y + b.height * 0.42);
    check("a finger on the map sets it up there", await until(async () => /^8[0-2]/.test(String(await zip(p))), 16), await zip(p));
    check("and the field shows it", (await p.inputValue("#zip input")) === String(await zip(p)));
    const before = await p.evaluate(() => document.querySelector("#map canvas").toDataURL().length);
    await p.locator("#layers label", { hasText: "Airports" }).click();
    check("another layer on the map", (await p.evaluate(() => document.querySelector("#map canvas").toDataURL().length)) !== before);
    const green = () => p.evaluate(() => { const c = document.querySelector("#map canvas"), b = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < b.length; i += 4) n += b[i + 1] > b[i] + 40 && b[i + 1] > b[i + 2] + 15; return n; });
    check("police, fire and towns aren't on it before somebody wants them", (await green()) === 0);
    await p.locator("#layers label", { hasText: "Police" }).click();
    check("and then they are, all over the country", await until(async () => (await green()) > 5_000), await green());
    await p.waitForTimeout(500);
    await shot(p, "test-map");
    await p.reload();
    await on(p);
    check("the radio remembers", await until(async () => /^8[0-2]/.test(String(await zip(p)))), await zip(p));
  },
  async function early() {
    // On a slow line: typed before the radio is there.
    const c = await browser.newContext({ viewport: { width: 1280, height: 860 } }), p = await c.newPage();
    p.on("pageerror", (e) => check("typing early: no errors", false, e.message));
    // The large files only come when this test says so, however busy the computer is.
    let arrive;
    const line = new Promise((ok) => (arrive = ok));
    await p.route(/\.(pack|wasm)$/, async (r) => { await line; await r.continue(); });
    await p.goto(base() + "/", { waitUntil: "domcontentloaded" });
    await p.waitForTimeout(400);
    await p.locator("#zip input").pressSequentially("98101", { delay: 40 });
    check("the boxes show what's typed at once", (await p.locator("#zip .boxes").innerText()).replace(/\s/g, "") === "98101", await p.locator("#zip .boxes").innerText());
    check("the radio isn't there yet", !(await p.evaluate(() => document.getElementById("stage").radio)));
    arrive();
    check("and sets itself up when it is", await until(async () => (await zip(p)) === 98101, 14), await zip(p));
  },
  // In three windows at the same time, because every example takes as long as on the radio. WebKit is slow enough with one.
  ...Array.from({ length: engine === "webkit" ? 1 : 3 }, (_, part, parts = engine === "webkit" ? 1 : 3) => async function stories() {
    const p = await open("the stories", "/", { reducedMotion: "reduce" });
    await on(p);
    const EXPECT = { everyone: null, digital: /A fire department, in P25/, secret: /An encrypted call/, match: null, music: /An FM station|Somebody's family/, storm: /a warning/, nearest: null, direct: /without the repeater/, tones: /Touch tone 1/, message: /Your friend writes back/, morse: /A beacon, far away/, band: null, hunt: /hidden a transmitter/, learn: null, exam: "answered", share: null, help: /The alarm/, talk: /You're on the air/, drive: /A long drive later/, language: null, steps: null, lingo: null, words: /You're on the air/, spelling: null, two: /Somebody's family/, calls: null };
    for (const [name, what] of Object.entries(EXPECT).filter((_, i) => i % parts === part)) {
      await p.locator(`[data-example=${name}]`).click();
      if (what === "answered") {
        // The right answer is green, once the example is through. Without the file of questions there would be none.
        await until(async () => !(await p.locator("[data-example=exam].on").count()), 40);
        const green = await p.evaluate(() => {
          const c = document.querySelector("#stage canvas"), k = c.width / 160, d = c.getContext("2d").getImageData(0, 16 * k, c.width, 94 * k).data;
          let n = 0;
          for (let i = 0; i < d.length; i += 4) n += d[i + 1] > 200 && d[i] < 190 && d[i + 2] < 190;
          return n / k / k;
        });
        check("a question of the license exam is asked and answered", green > 20, green);
        // Whoever goes on from here is practicing, and finds that again next time. The exams stand behind the first 4,096 bytes, which are for Morse.
        await p.locator(".radio [data-k=menu]").click();
        await p.reload();
        await on(p);
        check("and the browser keeps what one has learned", await p.evaluate(() => atob(localStorage.getItem("beowulf.learned") ?? "").length > 4096));
      } else if (what) check(`example ${name}`, await until(async () => what.test(await caption(p)), 40), await caption(p));
      // Whoever presses the friend's button ends the example, so this one has to be through first: its button is no longer lit.
      else if (name === "match") check("the example with the friend comes to its end", await until(async () => !(await p.locator("[data-example=match].on").count()), 25));
      else await p.waitForTimeout(4500);
      await shot(p, "test-" + name);
      if (name === "match") {
        await p.locator("#friend").hover();
        await p.mouse.down();
        check("the friend is heard afterwards", await until(async () => /Your friend/.test(await caption(p)), 6), await caption(p));
        await p.mouse.up();
      }
    }
  }),
  async function scrolling() {
    const p = await open("scrolling", "/");
    await on(p);
    await p.waitForTimeout(500);
    const playing = () => p.evaluate(() => document.querySelector("[data-example].on")?.dataset.example ?? "");
    await p.locator(".story h2", { hasText: "It wakes up" }).evaluate((e) => e.scrollIntoView({ block: "center", behavior: "instant" }));
    check("the radio acts out what one gets to", await until(async () => (await playing()) === "storm", 3), await playing());
    // Pressing a key oneself ends that, and nothing begins by itself for a while.
    await p.locator(".radio [data-k=exit]").click();
    await p.locator(".story h2", { hasText: "The hams around you" }).evaluate((e) => e.scrollIntoView({ block: "center", behavior: "instant" }));
    await p.waitForTimeout(1300);
    check("nobody is interrupted at the keys", (await playing()) !== "nearest", await playing());
    // The computer's keys: the page's own, unless one is at the radio.
    await p.locator("h1").click();
    const y = await p.evaluate(() => { document.activeElement.blur(); return scrollY; }), z = await zip(p);
    await p.keyboard.press("PageDown");
    await p.waitForTimeout(700);
    check("page down scrolls the page", (await p.evaluate(() => scrollY)) > y);
    const q = await open("less motion", "/", { reducedMotion: "reduce" });
    await on(q);
    await q.locator(".story h2", { hasText: "It wakes up" }).evaluate((e) => e.scrollIntoView({ block: "center", behavior: "instant" }));
    await q.waitForTimeout(1300);
    check("nothing begins by itself for whoever wants less motion", !(await q.evaluate(() => document.querySelector("[data-example].on"))));
    check("no key was pressed behind one's back", z === 0 || z === 60601, z);
  },
  async function keys() {
    const p = await open("the keys", "/keys/");
    await on(p);
    const look = () => p.evaluate(() => document.querySelector("#stage canvas").toDataURL());
    await p.locator("[data-group='3']").click();
    check("the group Weather", await until(async () => /Weather radio/.test(await caption(p)), 14), await caption(p));
    for (const [key, hold] of [["band", 0], ["band", 1], ["menu", 0], ["menu", 1], ["vfo", 0], ["vfo", 1], ["ab", 0], ["ab", 1], ["side", 0], ["4", 1], ["0", 1], ["star", 1]]) {
      await p.evaluate(() => document.getElementById("stage").radio.steps([["exit", 1150, 300]]));
      await p.waitForTimeout(1700);
      const before = await look();
      await p.locator(`[data-press="${key}"]${hold ? "[data-hold]" : ":not([data-hold])"}`).first().click();
      check(`${hold ? "holding" : "tapping"} ${key} shows something`, await until(async () => (await look()) !== before, 3));
    }
    // The last one has locked the keys. The same again opens them.
    await p.waitForTimeout(1900);
    await p.locator('[data-press="star"][data-hold]').click();
    await p.waitForTimeout(1900);
    // From a key of the radio on, the keyboard is the radio's.
    await p.locator(".radio [data-k=exit]").click();
    await p.keyboard.press("*");
    check("the keyboard works the radio", await until(async () => /Weather radio/.test(await caption(p)), 6), await caption(p));
  },
  // Every app stands on its page with its picture, and a button opens it on the radio beside it. Three of them do, and what's on the screen then is what the picture of that app shows.
  async function apps() {
    const p = await open("the apps", "/apps/", { reducedMotion: "reduce" });
    await on(p);
    const { APPS } = await import("../src/lib/apps.js"), ids = await p.locator(".apps li").evaluateAll((all) => all.map((l) => l.id));
    check("every app of the radio is on the page", APPS.length === ids.length && APPS.every((a) => ids.includes(a.id)), ids);
    check("each with its picture and a button", (await p.locator(".apps li .app-icon").count()) === ids.length && (await p.locator(".apps li [data-example]").count()) === ids.length);
    // How much of the upper half is alike.
    const like = (name) => p.evaluate(async (name) => {
      const small = (source) => { const c = document.createElement("canvas"); c.width = 160; c.height = 128; const x = c.getContext("2d", { willReadFrequently: true }); x.drawImage(source, 0, 0, 160, 128); return x.getImageData(0, 0, 160, 64).data; };
      const i = new Image();
      i.src = `/screens/en/${name}.png`;
      await i.decode();
      const a = small(i), b = small(document.querySelector("#stage canvas"));
      let far = 0;
      for (let n = 0; n < a.length; n += 4) far += Math.abs(a[n] - b[n]) > 60;
      return far / 160 / 64;
    }, name);
    let begins = 1;
    check("the radio begins with its apps", await until(async () => (begins = await like("apps")) < 0.02, 10), begins);
    for (const [example, shows] of [["lingo", "lingo"], ["spelling", "spelling"], ["exam", "practice"]]) {
      await p.locator(`[data-example=${example}]`).click();
      check(`${example}: its button shows that it's at work`, await until(() => p.locator(`[data-example=${example}].on`).count(), 2));
      if (example === "exam") { check("the exams are there", await until(async () => !(await p.locator("[data-example=exam].on").count()), 40)); continue; }
      let far = 1;
      check(`the radio opens ${example}`, await until(async () => (far = await like(shows)) < 0.02, 30), far);
    }
  },
  async function phone() {
    const p = await open("a phone", "/", { viewport: SCREENS.phone, ...handheld(true), deviceScaleFactor: 2 });
    await on(p);
    check("the menu is folded up", !(await p.locator("#menu a").first().isVisible()));
    await p.click("#menu-button");
    check("and opens", await p.locator("#menu a").first().isVisible());
    await shot(p, "test-menu");
    await p.keyboard.press("Escape");
    check("and closes", !(await p.locator("#menu a").first().isVisible()));
    check("no small screen beside the large one", !(await p.locator(".mini").isVisible()));
    await p.locator(".story h2", { hasText: "Music" }).evaluate((e) => e.scrollIntoView({ block: "center", behavior: "instant" }));
    check("the small screen comes along", await until(() => p.locator(".mini").isVisible(), 3));
    await p.waitForTimeout(800);
    check("and shows the same", await p.evaluate(() => { const c = document.querySelector(".mini canvas"), d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) n += d[i] > 100; return n > 200; }));
  },
  async function chart() {
    const p = await open("the chart on a phone", "/compare/", { viewport: SCREENS.phone, ...handheld(true) });
    await p.waitForTimeout(400);
    check("a button of the chart is one button", (await p.locator(".pick label").count()) === 6 && !(await p.locator(".pick span *").count()));
    await p.locator(".pick label", { hasText: "UV-PRO" }).click();
    check("and shows its radio", /UV-PRO/.test((await p.locator(".beside thead .on").innerText()).replace(/\s+/g, " ")), await p.locator(".beside thead .on").innerText());
    check("names of radios don't break in two", (await p.locator(".sources .nb").count()) > 0 || (await p.locator("main .nb").count()) > 0);
  },
  async function theme() {
    const p = await open("light and dark", "/about/", { colorScheme: "light" }), ground = () => p.evaluate(() => getComputedStyle(document.body).backgroundColor);
    const light = await ground();
    await p.click("#theme");
    const dark = await ground();
    check("the button makes it dark", dark !== light);
    await p.reload();
    check("and the next page remembers", (await ground()) === dark);
  },
  async function tongues() {
    // The pages in other languages are made on the server. Here it's enough that the page says which one it is: the radio has to begin in it, just like its picture.
    const same = (p, lang) => p.evaluate(async (lang) => {
      const small = (source) => { const c = document.createElement("canvas"); c.width = 160; c.height = 128; const x = c.getContext("2d", { willReadFrequently: true }); x.drawImage(source, 0, 0, 160, 128); return x.getImageData(0, 0, 160, 128).data; };
      const i = new Image();
      i.src = `/screens/${lang}/first.png`;
      await i.decode();
      const a = small(i), b = small(document.querySelector("#stage canvas"));
      let far = 0;
      for (let n = 0; n < a.length; n += 4) far += Math.abs(a[n] - b[n]) > 60;
      return far / 160 / 128;
    }, lang);
    await Promise.all([["en", "en"], ["es", "es"], ["fr", "fr"], ["de", "de"], ["uk", "uk"], ["ru", "ru"], ["zh", "zh-Hans"], ["pt", "pt-BR"], ["ja", "ja"], ["en", "vi"], ["en", "ar"]].map(async ([speaks, lang]) => {
      const c = await browser.newContext({ viewport: { width: 1280, height: 860 } }), p = await c.newPage();
      p.on("pageerror", (e) => check(`${lang}: no errors`, false, e.message));
      let now = lang;
      await p.route((u) => u.pathname === "/", async (r) => { const a = await r.fetch(); await r.fulfill({ response: a, body: (await a.text()).replace(/<html lang="en"/, `<html lang="${now}"`) }); });
      await p.goto(base() + "/");
      await on(p);
      let far = 1;
      await until(async () => (far = await same(p, speaks)) < 0.02, 8);
      check(`${lang}: the radio begins in it, just like its picture`, far < 0.02, far.toFixed(3));
      if (lang !== "de") return c.close();
      await p.fill("#zip input", "98101");
      check("de: a ZIP code sets it up", await until(async () => (await zip(p)) === 98101, 16), await zip(p));
      await p.waitForTimeout(5000);
      check("de: and it's still German", await p.evaluate(() => { const r = document.getElementById("stage").radio.core; return Object.keys(localStorage).some((k) => k.startsWith("beowulf.de.")) && !!r.language; }));
      now = "en";
      await p.goto(base() + "/");
      await on(p);
      check("the English page has a radio of its own", (await zip(p)) === 0, await zip(p));
      await c.close();
    }));
  },
  async function plain() {
    const p = await open("without WebAssembly", "/", {}, strict);
    check("the radio starts without WebAssembly", await until(() => p.evaluate(() => typeof beowulfRadio === "function" && !!document.getElementById("stage").radio), 20));
    await p.fill("#zip input", "60601");
    check("and finds a place", await until(async () => (await zip(p)) === 60601, 14), await zip(p));
  },
  async function scriptless() {
    const p = await open("without scripts", "/", { javaScriptEnabled: false });
    const plays = await p.locator(".story[data-plays]").count();
    check("without scripts there are pictures of the screens", plays >= 8 && (await p.locator(".story img.shot").count()) === plays);
    check("and the menu", await p.locator("#menu a").first().isVisible());
    check("and no field that does nothing", !(await p.locator("#zip").isVisible()));
    await shot(p, "test-scriptless", { fullPage: true });
  },
  async function features() {
    const p = await open("the features", "/features/");
    for (const part of await p.locator(".index a").evaluateAll((all) => all.map((a) => a.getAttribute("href")))) check(`the part ${part} is there`, (await p.locator(`section${part} h2`).count()) === 1);
    const bare = await p.evaluate(async () => {
      for (const i of document.images) i.loading = "eager";
      await Promise.all([...document.images].map((i) => i.decode().catch(() => {})));
      return [...document.images].filter((i) => !i.naturalWidth || !i.alt).map((i) => i.src);
    });
    check("every picture is there, and in words, too", !bare.length, bare);
    // The note beside whatever only a simulated radio has shown: the same functions as in src/lib/stage.js.
    const { UNTRIED } = await import("../src/lib/stage.js");
    check("every untried function has its note", (await p.locator(".untried").count()) >= UNTRIED.size, await p.locator(".untried").count());
  },
  async function links() {
    const seen = new Set(), queue = ["/"];
    while (queue.length) {
      const address = queue.pop();
      if (seen.has(address)) continue;
      seen.add(address);
      const [file, part] = address.replace(/\?[^#]*/, "").split("#"), f = path.join(dist, file.endsWith("/") ? file + "index.html" : file);
      if (!check(`the link ${address} leads somewhere`, fs.existsSync(f))) continue;
      const html = fs.readFileSync(f, "utf8");
      // The installer's two ways are in its address, too.
      if (part) check(`${address} is there`, html.includes(file === "/installer/" ? `href="#${part}"` : `id="${part}"`));
      if (f.endsWith(".html") && !file.startsWith("/installer")) for (const [, to] of html.matchAll(/(?:href|src)="([^"]+)"/g)) if (to.startsWith("/") && !to.startsWith("//")) queue.push(to);
    }
    check("all pages are linked", PAGES.slice(0, -1).every((a) => seen.has(a)) && seen.has("/installer/"));
  },
  async function installer() {
    const p = await open("the installer", "/installer/");
    check("the installer opens", /Put Beowulf/.test(await p.innerText("h1")));
    check("and writes to real radios", !(await p.locator("#early").isVisible()));
    // A note of its own for each way, as long as no real radio has been through that one.
    const { UNTRIED } = await import("../src/lib/stage.js"), note = async () => (await p.locator(".early:visible").allInnerTexts()).some((t) => /simulated radios/.test(t));
    check("and says what hasn't been tried on a real one", (await note()) === UNTRIED.has("first"), await note());
    await p.goto(p.url() + "#back");
    check("and has a way back", /Back to the factory/.test(await p.locator("h1:visible").innerText()));
    check("which has a note of its own", (await note()) === UNTRIED.has("stock"), await note());
  },
];
const only = process.env.ONLY?.split(",");
const all = [...looks.map((f, i) => [`looks-${Object.keys(SCREENS)[i]}`, f]), ...tests.map((f) => [f.name, f])].filter(([n]) => !only || only.includes(n));
// A few at a time: the radio runs in real time, and a computer that's too busy would be slower than that.
const work = all.slice();
await Promise.all(Array.from({ length: engine === "webkit" ? 3 : 8 }, async () => { while (work.length) { const [name, f] = work.shift(); await f().catch((e) => check(name, false, e.message.split("\n")[0])); } }));
await browser.close();
site.close();
strict.close();
console.log(bad ? `${bad} of ${good + bad} failed` : `all ${good} fine`);
process.exit(bad ? 1 : 0);
