// The page in this computer's own Firefox, without a window and with a profile of its own: once all the way through, and once with the cable coming out.
//   node test_firefox.mjs [FIREFOX]
import {execFileSync, spawn} from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

const temp = fs.mkdtempSync(path.join(os.tmpdir(), "beowulf-firefox-")), file = path.join(temp, "page.html");
execFileSync("python3", [path.join(import.meta.dirname, "build.py"), "--preview", "--out", file]);
const html = fs.readFileSync(file, "utf8"), [, code] = /<script type="module">([\s\S]*?)<\/script>/.exec(html);

// Runs in the page: a radio at a cable, and somebody who presses what has to be pressed.
const cable = `<script>{ ${code.split("// ----- page.js -----")[0]}
  window.real = new M["pretend.js"].Pretend({pace: 0});
  window.sum = M["radio.js"].crc32;
  Object.defineProperty(navigator, "serial", {configurable: true, value: {requestPort: async o => { window.chosen = o; return real; }, getPorts: async () => real.lost ? [] : [real], addEventListener() {}}});
}</script>`;
const somebody = `<script type="module">
  const told = [], say = (what, ok) => told.push([what, !!ok]);
  const until = async (what, seconds = 15) => { for (let i = 0; i < seconds * 20; i++) { const e = document.querySelector(what); if (e?.checkVisibility()) return e; await new Promise(r => setTimeout(r, 50)); } throw new Error("never came: " + what); };
  const press = async what => (await until(what)).click();
  const through = async () => {
    const line = await until("#check input");
    line.value = "5rhnrf b";
    await press("#check .go");
    await press("#firmware .save");
    await press("#firmware label.tick");
    await press("#firmware [data-do=replace]");
    await until("#firmware .bar.waits");
    real.turnOff();
    real.turnOn(true);
  };
  addEventListener("error", e => say("no errors: " + e.message));
  try {
    const before = sum(real.memory.subarray(0, 0x10000));
    await press("[data-do=connect]");
    await through();
    await until("#ready .save");
    say("every port is offered: a browser that's shut off from the computer doesn't know which one is a cable", chosen.filters.length === 0);
    say("all the way through", real.program && String.fromCharCode(...real.memory.subarray(0x10000, 0x10004)) === "BEOL" && sum(real.memory.subarray(0, 0x10000)) === before);
    await press("[data-do=fresh]");
    real.program = null;
    real.turnOn();
    const hear = real.asBootloader;
    let n = 0;
    real.asBootloader = function () { hear.call(this); if (++n === 30) real.unplug(); };
    await press("[data-do=connect]");
    await through();
    const note = await until("#firmware [role=alert]");
    say("the cable comes out while flashing: it says what helps", /both small buttons/.test(note.textContent) && !real.program);
    real.plugIn();
    real.turnOn(true);
    await press("[data-do=again]");
    await until("#ready .save");
    say("and then it goes on", real.program);
  } catch (e) { say(e.message); }
  await fetch("/told", {method: "POST", body: JSON.stringify({told, browser: navigator.userAgent})});
</script>`;
const page = html.replace('<script type="module">', () => cable + '<script type="module">').replace("</body>", () => somebody + "</body>");

let firefox, bad = 1;
const done = () => {
  firefox.kill();
  setTimeout(() => { fs.rmSync(temp, {recursive: true, force: true, maxRetries: 5, retryDelay: 200}); process.exit(bad ? 1 : 0); }, 500);
};
const server = http.createServer((q, a) => {
  if (q.method === "POST") {
    let body = "";
    q.on("data", d => { body += d; }).on("end", () => {
      a.end();
      const {told, browser} = JSON.parse(body);
      for (const [what, ok] of told) console.log((ok ? "ok    " : "FAIL  ") + what);
      bad = told.filter(([, ok]) => !ok).length;
      console.log(bad ? `${bad} FAIL` : `all fine in ${browser.split(" ").at(-1)}`);
      done();
    });
  } else {
    a.setHeader("Content-Type", "text/html; charset=utf-8");
    a.end(q.url === "/" ? page : "");
  }
}).listen(0, "127.0.0.1", () => {
  fs.mkdirSync(path.join(temp, "profile"));
  // The copies it saves: not among the owner's own downloads.
  fs.writeFileSync(path.join(temp, "profile/user.js"), `user_pref("browser.download.folderList", 2);\nuser_pref("browser.download.dir", ${JSON.stringify(temp)});\n`);
  firefox = spawn(process.argv[2] || "firefox", ["--headless", "--no-remote", "--profile", path.join(temp, "profile"), `http://127.0.0.1:${server.address().port}/`], {stdio: "ignore"});
  firefox.on("error", e => { console.log("no Firefox here: " + e.message); process.exit(1); });
});
setTimeout(() => { console.log("FAIL  nothing was heard from the page for a minute"); done(); }, 60_000);
