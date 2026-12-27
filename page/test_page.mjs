// Tries the page in a browser: every example gets where it should, on a desktop, on a phone and without WebAssembly.
//   PLAYWRIGHT=/folder/with/node_modules/ node test_page.mjs [FOLDER FOR PICTURES]
import { createRequire } from 'module';
import http from 'http';
import fs from 'fs';
import path from 'path';
const pw = createRequire(process.env.PLAYWRIGHT || import.meta.url)('playwright-core');
const B = path.join(import.meta.dirname, 'build'), out = process.argv[2];
let rule = '';
const server = http.createServer((q, a) => {
  const f = path.join(B, q.url === '/' ? 'index.html' : path.basename(q.url));
  if (!fs.existsSync(f)) { a.writeHead(404); return a.end(); }
  a.setHeader('Content-Type', f.endsWith('.js') ? 'text/javascript' : 'text/html');
  if (rule) a.setHeader('Content-Security-Policy', rule);
  a.end(fs.readFileSync(f));
}).listen(0, '127.0.0.1');
await new Promise(ok => server.on('listening', ok));
const browser = await pw.chromium.launch();
let bad = 0;
const check = (what, ok, more = '') => { console.log((ok ? 'ok    ' : 'FAIL  ') + what + (ok ? '' : '  ' + more)); bad += !ok; };

const open = async (name, options) => {
  const page = await (await browser.newContext(options)).newPage();
  page.on('pageerror', e => check(`${name}: no errors`, false, e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  return page;
};
const bubble = p => p.locator('#bubble').innerText();
// Waits until the speech bubble says it.
const says = async (p, what, seconds = 30) => {
  const end = Date.now() + seconds * 1000;
  let heard = '';
  while (Date.now() < end) { heard = await bubble(p); if (what.test(heard)) return true; await p.waitForTimeout(60); }
  return false;
};
const shot = async (p, name, o = {}) => out && p.screenshot({ path: path.join(out, name + '.png'), ...o });
const example = (p, name) => p.getByRole('button', { name, exact: true }).click();

const examples = async (p, on) => {
  await p.waitForTimeout(2500);
  check(`${on}: starts`, await says(p, /quiet/));
  await example(p, 'The weather');
  check(`${on}: the weather`, await says(p, /Weather radio/));
  await shot(p, on + '-weather');
  await example(p, 'Scan for voices');
  check(`${on}: a scan finds a family`, await says(p, /family/i, 40));
  await shot(p, on + '-scan');
  await example(p, 'Talk for the first time');
  check(`${on}: talking on channel 5`, await says(p, /462\.6625 MHz, low power/));
  await shot(p, on + '-talk');
  await p.waitForTimeout(3200);
  await example(p, "Match a friend's radio");
  await p.waitForTimeout(12_000);
  await shot(p, on + '-match');
  // Matched: now the friend is heard.
  const b = await p.locator('#friend').boundingBox();
  await p.locator('#friend').scrollIntoViewIfNeeded();
  await p.locator('#friend').dispatchEvent('pointerdown', { pointerId: 1 }).catch(() => b);
  check(`${on}: the friend's radio is matched`, await says(p, /Your friend/, 6));
  await p.locator('#friend').dispatchEvent('pointerup', { pointerId: 1 });
  await example(p, 'The nearest repeater');
  await p.waitForTimeout(3000);
  await shot(p, on + '-repeater');
  await example(p, 'Everyone at once');
  await p.waitForTimeout(5000);
  await shot(p, on + '-busy');
  await example(p, 'Type a frequency');
  await p.waitForTimeout(8000);
  await shot(p, on + '-frequency');
  await example(p, "What's on the air?");
  check(`${on}: radio sense finds somebody`, await says(p, /“/, 60));
  await shot(p, on + '-sense');
  await example(p, 'A long drive');
  await p.waitForTimeout(15_000);
  await shot(p, on + '-drive');
  await example(p, 'Another language');
  await p.waitForTimeout(9000);
  await shot(p, on + '-spanish');
  // The radio's own words can't be read from here, but the setting is there: its language is Spanish now.
  check(`${on}: Spanish`, await p.evaluate(() => { const s = atob(localStorage.getItem('beowulf.settings')); let last = 0; for (let i = 0; s.charCodeAt(i) === 0xB7; i += 128) last = s.charCodeAt(i + 8); return last }) === 1);
};

const desktop = async () => {
  const p = await open('desktop', { viewport: { width: 1280, height: 900 }, colorScheme: 'light' });
  await examples(p, 'desktop');
  // The radio remembers: the page again, and the same channel and language are there.
  await p.reload();
  await p.waitForTimeout(3500);
  await shot(p, 'desktop-again');
  await p.keyboard.press('*', { delay: 60 });
  check('desktop: keys of the computer', await says(p, /Weather radio/));
  await p.locator('#knob').click();
  check('desktop: off', await says(p, /^Off/));
  await p.locator('#knob').click();
  check('desktop: on again', await says(p, /Weather radio/));
};
const phone = async () => {
  const p = await open('phone', { ...pw.devices['Pixel 7'], colorScheme: 'dark' });
  await examples(p, 'phone');
  const [all, wide] = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
  check('phone: nothing sticks out', all <= wide, `${all} of ${wide}`);
  await shot(p, 'phone-whole', { fullPage: true });
};
await Promise.all([desktop(), phone()]);
rule = "script-src 'self' 'unsafe-inline'";
const plain = await open('plain', { viewport: { width: 1000, height: 800 }, colorScheme: 'dark' });
await examples(plain, 'without WebAssembly');
check('without WebAssembly: it really is the other program', await plain.evaluate(() => typeof beowulfRadio === 'function'));
await browser.close();
server.close();
console.log(bad ? `${bad} failed` : 'all fine');
process.exit(bad ? 1 : 0);
