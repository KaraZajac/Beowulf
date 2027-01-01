// Tries the page in a browser: every example gets where it should, on a desktop, on a phone and without WebAssembly.
//   PLAYWRIGHT=/folder/with/node_modules/ node test_page.mjs [FOLDER FOR PICTURES]
// The examples run on a clock of their own, as fast as the computer can: minutes of radio take seconds, and nothing depends on how busy it is. The
// pages with the chart, and one example there, run in real time.
import { createRequire } from 'module';
import http from 'http';
import fs from 'fs';
import path from 'path';
const pw = createRequire(process.env.PLAYWRIGHT || import.meta.url)('playwright-core');
const B = path.join(import.meta.dirname, 'build'), out = process.argv[2];
// The same page twice: the second time the browser isn't allowed to run WebAssembly.
const serve = async rule => {
  const server = http.createServer((q, a) => {
    const f = path.join(B, q.url === '/' ? 'index.html' : path.basename(q.url));
    if (!fs.existsSync(f)) { a.writeHead(404); return a.end(); }
    a.setHeader('Content-Type', f.endsWith('.js') ? 'text/javascript' : 'text/html');
    if (rule) a.setHeader('Content-Security-Policy', rule);
    a.end(fs.readFileSync(f));
  }).listen(0, '127.0.0.1');
  await new Promise(ok => server.on('listening', ok));
  return server;
};
const any = await serve(''), strict = await serve("script-src 'self' 'unsafe-inline'");
const browser = await pw.chromium.launch();
let bad = 0;
const check = (what, ok, more = '') => { console.log((ok ? 'ok    ' : 'FAIL  ') + what + (ok ? '' : '  ' + more)); bad += !ok; };

const quick = new WeakSet();
const open = async (name, options, server = any, own = false) => {
  const page = await (await browser.newContext(options)).newPage();
  page.on('pageerror', e => check(`${name}: no errors`, false, e.message));
  if (own) { quick.add(page); await page.clock.install({ time: 0 }); }
  // Another tab saves while this one is still loading its radio.
  await page.addInitScript(() => document.addEventListener('readystatechange', () => dispatchEvent(new StorageEvent('storage', { key: 'beowulf.settings' }))));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  // Far ahead: loading may take a while on a busy computer, and there is no way back.
  if (own) await page.clock.pauseAt(60_000);
  return page;
};
const wait = (p, ms) => quick.has(p) ? p.clock.runFor(ms) : p.waitForTimeout(ms);
const bubble = p => p.locator('#bubble').innerText();
// Waits until the speech bubble says it.
const says = async (p, what, seconds = 30) => {
  for (let t = 0; t < seconds * 1000; t += 60) { if (what.test(await bubble(p))) return true; await wait(p, 60); }
  return false;
};
const shot = async (p, name, o = {}) => out && p.screenshot({ path: path.join(out, name + '.png'), ...o });
// Is there a blue key in the bottom line of its display? Only the small list has one there.
const blue = p => p.evaluate(() => {
  const c = document.querySelector('#screen'), high = c.height >> 3, d = c.getContext('2d').getImageData(0, c.height - high, c.width, high).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) n += d[i] < 90 && d[i + 1] < 160 && d[i + 2] > 190;
  return n > 40;
});
// The page goes by the order of the radio's own list. It stands in one place, beside the pictures of the apps.
{
  const mine = fs.readFileSync(path.join(import.meta.dirname, 'player.js'), 'utf8').match(/const APPS='([a-z ]+)'/)[1];
  const radios = [...fs.readFileSync(path.join(import.meta.dirname, '../firmware/core/src/ui/icons.txt'), 'utf8').matchAll(/^(\w+) [0-9A-F]{6}$/gm)].map(m => m[1]).join(' ');
  check('the apps are in the order of the radio', mine === radios, mine);
}
const example = (p, name) => p.getByRole('button', { name, exact: true }).click();

// The examples in three parts, each in a browser window of its own, all at the same time.
const PARTS = [
  async (p, on) => {
    await example(p, 'The weather');
    check(`${on}: the weather`, await says(p, /Weather radio/));
    await shot(p, on + '-weather');
    for (const k of ['b', '5']) { await p.keyboard.press(k); await wait(p, 200); }
    check(`${on}: music right after it`, await says(p, /An FM station/, 5));
    await example(p, 'Scan for voices');
    check(`${on}: a scan finds a family`, await says(p, /family/i, 40));
    await shot(p, on + '-scan');
    await example(p, 'Talk for the first time');
    check(`${on}: talking on channel 5`, await says(p, /462\.6625 MHz, low power/));
    await shot(p, on + '-talk');
    await wait(p, 3200);
    await example(p, "Match a friend's radio");
    await wait(p, 12_000);
    await shot(p, on + '-match');
    // Matched: now the friend is heard.
    await p.locator('#friend').scrollIntoViewIfNeeded();
    await p.locator('#friend').dispatchEvent('pointerdown', { pointerId: 1 });
    check(`${on}: the friend's radio is matched`, await says(p, /Your friend/, 6));
    await p.locator('#friend').dispatchEvent('pointerup', { pointerId: 1 });
    await example(p, 'Call for help');
    await wait(p, 5000);
    await shot(p, on + '-emergency');
    check(`${on}: the alarm`, await says(p, /SOS/, 9));
    // The light blinks along: once and three times as long. It doesn't for whoever wants less motion, as here.
    check(`${on}: and the light`, await p.locator('#lamp.on').count() === 1);
    await shot(p, on + '-alarm');
    check(`${on}: talking to the rescuers`, await says(p, /155\.160 MHz, high power, tone 127\.3/, 14));
    check(`${on}: they answer`, await says(p, /They heard you/, 8));
    await shot(p, on + '-help');
    // Turned off and on again, that's over.
    for (const ms of [500, 3000]) { await p.locator('#knob').dispatchEvent('click'); await wait(p, ms); }
    await p.keyboard.down(' ');
    check(`${on}: only until it's turned off`, !await says(p, /on the air/, 2));
    await p.keyboard.up(' ');
  },
  // The apps that have no part above or below. Each one is opened by going down so many lines of the radio's own list.
  async (p, on) => {
    for (const [name, ms, file] of [['What does QSL mean?', 10_500, 'lingo'], ['See the band', 7000, 'band'], ['Who was on the air?', 17_500, 'calls'], ['Your own channels', 10_000, 'channels'], ['A quiet channel', 12_000, 'quiet']]) {
      await example(p, name);
      await wait(p, ms);
      await shot(p, `${on}-${file}`);
    }
    await example(p, 'Hide a radio');
    check(`${on}: a hidden radio sends`, await says(p, /on the air/i, 40));
    await wait(p, 1500);
    await shot(p, on + '-hide');
  },
  async (p, on) => {
    await example(p, 'The nearest repeater');
    await wait(p, 3000);
    await shot(p, on + '-repeater');
    await example(p, 'Hear them directly');
    check(`${on}: hams on the repeater`, await says(p, /Hams on the repeater/, 9));
    check(`${on}: one of them without it`, await says(p, /without the repeater/, 6));
    await wait(p, 600);
    await shot(p, on + '-direct');
    check(`${on}: and through it again`, await says(p, /Hams on the repeater/, 8));
    await example(p, 'Dial with touch tones');
    for (const k of '146#') check(`${on}: touch tone ${k}`, await says(p, new RegExp(`Touch tone ${k}\\.`), 16));
    await shot(p, on + '-tones');
    await wait(p, 1500);
    check(`${on}: the button is up again`, !/on the air/.test(await bubble(p)));
    await example(p, 'Send a message');
    check(`${on}: a message goes out`, await says(p, /146\.520 MHz, high power/, 30));
    check(`${on}: the friend writes back`, await says(p, /Your friend writes back/, 9));
    await wait(p, 300);
    await shot(p, on + '-message');
    await example(p, 'Read Morse');
    check(`${on}: a beacon`, await says(p, /A beacon/, 14));
    await wait(p, 27_000);
    await shot(p, on + '-morse');
    await example(p, 'Find a transmitter');
    check(`${on}: somebody turns around`, await says(p, /hidden a transmitter/, 14));
    await wait(p, 9_500);
    await shot(p, on + '-hunt');
    check(`${on}: and walks to it`, await says(p, /That way/, 6));
    await wait(p, 14_000);
    await shot(p, on + '-found');
    await example(p, 'Learn Morse');
    // The page's clock is the test's, but the one for sound goes on by itself. So it's noted when the page asks for a tone.
    await p.evaluate(() => { window.asked = []; const was = AudioParam.prototype.setTargetAtTime;
      AudioParam.prototype.setTargetAtTime = function (v, t, c) { asked.push([v > 0, performance.now()]); return was.call(this, v, t, c); }; });
    await wait(p, 16_000);
    // K, and then the next one, three times each: a dash, a dot, a dash.
    const tones = await p.evaluate(() => asked), marks = tones.slice(1).flatMap(([, t], i) => tones[i][0] ? [Math.round(t - tones[i][1])] : []);
    check(`${on}: one hears the first letters`, marks.length > 8 && marks.some(ms => ms > 150) && marks.every(ms => Math.abs(ms - 66) < 40 || Math.abs(ms - 198) < 40), JSON.stringify(marks));
    await shot(p, on + '-learn');
    await example(p, 'Practice for the license');
    await wait(p, 15_600);
    await shot(p, on + '-exam');
    // It has come to a question and answered it: the right answer is green then, and nothing else is, between the title and the keys.
    check(`${on}: a question of the exam, and its answer`, await p.evaluate(() => { const c = document.querySelector('canvas'), k = c.width / 160, d = c.getContext('2d').getImageData(0, 16 * k, c.width, 94 * k).data;
      let green = 0; for (let i = 0; i < d.length; i += 4) green += d[i + 1] > 200 && d[i] < 190 && d[i + 2] < 190; return green / k / k > 20; }));
    await example(p, 'First steps');
    await wait(p, 14_500);
    await shot(p, on + '-steps');
    // It has gone to the weather, somebody was heard there, and now a large green picture says that this one is done.
    check(`${on}: the first of the first steps`, await p.evaluate(() => { const c = document.querySelector('canvas'), k = c.width / 160, d = c.getContext('2d').getImageData(56 * k, 16 * k, 48 * k, 38 * k).data;
      let green = 0; for (let i = 0; i < d.length; i += 4) green += d[i + 1] > 200 && d[i] < 190 && d[i + 2] < 190; return green / k / k > 200; }));
    await example(p, 'What do I say?');
    check(`${on}: the first call goes out`, await says(p, /146\.520 MHz, high power/, 30));
    await wait(p, 1_200);
    await shot(p, on + '-words');
    // The words are still there while one says them: light letters on red, in the first two lines, and nothing under them.
    const lines = await p.evaluate(() => { const c = document.querySelector('canvas'), k = c.width / 160, d = c.getContext('2d');
      return [20, 37, 60].map(y => { const b = d.getImageData(8 * k, y * k, 146 * k, 15 * k).data; let n = 0; for (let i = 0; i < b.length; i += 4) n += b[i + 1] > 170; return n / k / k; }); });
    check(`${on}: and its words stay on the screen`, lines[0] > 200 && lines[1] > 200 && lines[2] < 5, lines.join(' '));
    await example(p, 'Spell a name');
    await wait(p, 16_000);
    await shot(p, on + '-spelling');
    await example(p, 'Share a channel');
    await wait(p, 11_000);
    await shot(p, on + '-share');
    // The code is there: light all around, and its three dark corners.
    check(`${on}: a QR code`, await p.evaluate(() => { const c = document.querySelector('canvas'), k = c.width / 160, d = c.getContext('2d'), dark = (x, y) => d.getImageData((x + .5) * k | 0, (y + .5) * k | 0, 1, 1).data[1] < 90;
      return dark(31, 15) && dark(127, 15) && dark(31, 111) && !dark(20, 5) && !dark(140, 120) && !dark(34, 18) && dark(39, 23); }));
    await example(p, 'Everyone at once');
    await wait(p, 5000);
    await shot(p, on + '-busy');
    await example(p, 'Type a frequency');
    await wait(p, 8000);
    await shot(p, on + '-frequency');
    // It types the nearest repeater, and what the lists know of it comes along: its tone. The radio writes that down when it has been left alone for a while.
    await wait(p, 9000);
    const dialed = await p.evaluate(() => { const c = document.getElementById('radio').radio.core, s = new Uint8Array(c.memory.buffer, c.chip_at() + c.settings_at(), 16384), at = (i, n) => s.slice(i, i + n).reduceRight((v, b) => v * 256 + b, 0);
      let last; for (let i = 0; s[i] === 0xB7; i += 128) last = [at(i + 108, 4), at(i + 112, 2)]; return last });
    check(`${on}: the nearest repeater is typed, and its tone comes along`, dialed[0] !== 146_595_000 && dialed[1] > 0, dialed);
    await example(p, 'Wait for a train');
    await wait(p, 4300);
    await shot(p, on + '-groups');
    check(`${on}: a train is found`, await says(p, /A train/, 60));
    await shot(p, on + '-train');
    await example(p, "What's on the air?");
    check(`${on}: radio sense finds somebody`, await says(p, /“/, 60));
    await shot(p, on + '-sense');
    await example(p, 'Hear a digital voice');
    check(`${on}: a scan finds a digital voice`, await says(p, /in P25/, 20));
    await wait(p, 900);
    await shot(p, on + '-digital');
    // It has gone past the encrypted one, and stays where it stopped.
    check(`${on}: and stays with it`, /in P25/.test(await bubble(p)), await bubble(p));
    await example(p, 'An encrypted call');
    check(`${on}: an encrypted one stays quiet`, await says(p, /An encrypted call/, 20));
    await wait(p, 900);
    await shot(p, on + '-secret');
  },
  async (p, on) => {
    await example(p, 'Scan your favorites');
    check(`${on}: no small list yet`, !await blue(p));
    await wait(p, 12_800);
    await shot(p, on + '-list');
    check(`${on}: the small list is on the screen`, await blue(p));
    await wait(p, 2_600);
    check(`${on}: and then its scan`, !await blue(p));
    await shot(p, on + '-two');
    check(`${on}: one of the two favorites talks`, await says(p, /family/i, 16));
    await example(p, 'Talk with your hands full');
    check(`${on}: a voice switches the transmitter on`, await says(p, /hands-free.*Both my hands.*462\.6625/s));
    await shot(p, on + '-hands-free');
    // The same by hand, and the red key ends it.
    const speak = p.locator('#speak');
    await wait(p, 6000);
    await speak.dispatchEvent('pointerdown', { pointerId: 1 });
    check(`${on}: and again`, await says(p, /hands-free/, 9));
    await speak.dispatchEvent('pointerup', { pointerId: 1 });
    await wait(p, 2500);
    await p.locator('.radio [data-k=exit]').dispatchEvent('pointerdown', { pointerId: 1 });
    await wait(p, 1200);
    await p.locator('.radio [data-k=exit]').dispatchEvent('pointerup', { pointerId: 1 });
    await speak.dispatchEvent('pointerdown', { pointerId: 1 });
    check(`${on}: but not after the red key`, !await says(p, /on the air/, 3));
    await speak.dispatchEvent('pointerup', { pointerId: 1 });
    await example(p, 'Music, until a call comes');
    check(`${on}: music plays`, await says(p, /An FM station/, 12));
    await wait(p, 900);
    await shot(p, on + '-music');
    check(`${on}: a call goes first`, await says(p, /Somebody's family/, 30));
    // The screen follows when no finger is at the keys.
    await wait(p, 2500);
    await shot(p, on + '-call');
    check(`${on}: and then the music again`, await says(p, /An FM station/, 25));
    await example(p, 'A storm warning');
    check(`${on}: the storm warning comes through`, await says(p, /a warning.*thunderstorm/s, 25));
    await shot(p, on + '-storm');
    await example(p, 'A long drive');
    await wait(p, 15_000);
    await shot(p, on + '-drive');
    await example(p, 'Another language');
    // It saves what has changed when nothing has changed for three seconds.
    await wait(p, 13_000);
    await shot(p, on + '-spanish');
    // The radio's own words can't be read from here, but the setting is there: its language is Spanish now.
    const tongue = () => p.evaluate(() => { const c = document.getElementById('radio').radio.core, s = new Uint8Array(c.memory.buffer, c.chip_at() + c.settings_at(), 16384); let last = 0; for (let i = 0; s[i] === 0xB7; i += 128) last = s[i + 18]; return last });
    check(`${on}: Spanish`, await tongue() === 1);
    // An example only borrows the radio: nothing of it is saved, and whoever presses a key has their own language back.
    check(`${on}: an example isn't saved`, await p.evaluate(() => { const s = atob(localStorage.getItem('beowulf.settings') ?? ''); let last = 0; for (let i = 0; s.charCodeAt(i) === 0xB7; i += 128) last = s.charCodeAt(i + 18); return last }) === 0);
    await p.keyboard.press('*', { delay: 60 });
    check(`${on}: a finger at the keys, and it's English again`, await tongue() === 0);
    if (on !== 'desktop') return;
    // A page in another language sets the radio's language itself, before it's turned on or later. Two more radios, one of them always in English.
    const [first, french, back] = await p.evaluate(async () => {
      const radio = async () => {
        const r = (await WebAssembly.instantiate(toBytes(BEOWULF), {})).instance.exports;
        for (const [at, b] of [[r.lists_at(), LISTS], [r.safety_at(), SAFETY], [r.languages_at(), LANGUAGES], [r.exams_at(), EXAMS]]) { const chip = r.chip_at(); new Uint8Array(r.memory.buffer, chip + at).set(toBytes(b)); }
        return r;
      };
      const run = (r, ms) => { for (let t = 0; t < ms; t += 200) r.run(200); return new Uint32Array(r.memory.buffer, r.screen(), 160 * 128).join() };
      const a = await radio(), b = await radio();
      b.language(LANGUAGE_NUMBERS.fr);
      a.turn_on(); b.turn_on();
      const first = run(a, 3000) !== run(b, 3000);
      a.answer_questions(60601); b.answer_questions(60601);
      const french = run(a, 3000) !== run(b, 3000);
      b.language(0);
      return [first, french, run(a, 1000) === run(b, 1000)];
    });
    check(`${on}: a page chooses French`, first && french && back, JSON.stringify([first, french, back]));
  },
];
// The line at the top leads down to the chart; beside Beowulf there's room for all the others, for the factory's and one more, or for one.
const beside = async (on, options, room) => {
  const p = await open(on, options);
  await p.getByRole('link', { name: /beside other radios/i }).click();
  await p.waitForTimeout(1200);
  check(`${on}: the line leads to the chart`, await p.evaluate(() => Math.abs(document.querySelector('#beside').getBoundingClientRect().top) < 90));
  const shown = () => p.evaluate(() => [...document.querySelectorAll('.beside thead th b')].filter(e => e.checkVisibility()).map(e => e.innerText.replace(/\s+/g, ' ')));
  let all = await shown();
  check(`${on}: ${room} beside Beowulf`, all[0] === 'Beowulf' && all[1] === 'Factory firmware' && all.length === room + 1, all);
  if (room < 6) {
    await p.locator('#pick label', { hasText: 'ID-52A PLUS' }).click();
    all = await shown();
    check(`${on}: another one can be chosen`, all.at(-1) === 'Icom ID-52A PLUS' && all.length === room + 1, all);
  }
  // Every number in the chart is the length of its bar, in the same scale, and the numbers of Beowulf are those of the lists.
  const bars = await p.evaluate(() => [...document.querySelectorAll('.bars [tabindex]')].map(r => [...r.querySelectorAll('.bar')].map(b => [parseInt(b.innerText.replace(/\D/g, '') || '0'), b.querySelector('i').getBoundingClientRect().width])));
  const scale = k => bars.filter(r => r[k][0]).map(r => r[k][1] / r[k][0]);
  check(`${on}: the bars are as long as their numbers`, bars.length === 7 && [0, 1].every(k => Math.max(...scale(k)) / Math.min(...scale(k)) < 1.02 && bars.every(r => r[k][0] || !r[k][1])), JSON.stringify(bars));
  check(`${on}: Beowulf's numbers`, bars[0][1][0] > 10_000 && !(await p.content()).includes('REPEATERS'), bars[0]);
  const row = p.locator('.bars [tabindex]').nth(6);
  await row.focus();
  check(`${on}: more about a radio`, /Icom ID-52A PLUS: up to 2,500 repeaters.*nearest 20/s.test(await p.locator('#tip').innerText()));
  await shot(p, on);
  await p.keyboard.press('Escape');
  check(`${on}: and away with it`, !await p.locator('#tip').isVisible());
  const [wide, room2] = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
  check(`${on}: nothing sticks out`, wide <= room2, `${wide} of ${room2}`);
  await example(p, 'The weather');
  check(`${on}: an example in real time`, await says(p, /Weather radio/, 9));
};
const examples = async (on, options, server, then = async () => {}) => Promise.all(PARTS.map(async (part, i) => {
  const p = await open(on, { ...options, reducedMotion: 'reduce' }, server, true);
  await wait(p, 2500);
  check(`${on} ${i + 1}: starts`, await says(p, /quiet/));
  await part(p, on);
  if (i === PARTS.length - 1) await then(p);
}));

// Its own beeps: each is heard as somebody chooses it, and both when they talk. What the page asks for is noted here, too.
const beeps = async on => {
  const p = await open(on, { viewport: { width: 1280, height: 900 }, colorScheme: 'dark', reducedMotion: 'reduce' }, any, true);
  await wait(p, 2500);
  await p.evaluate(() => { window.notes = []; const was = AudioParam.prototype.setValueAtTime;
    AudioParam.prototype.setValueAtTime = function (v, t) { notes.push([v, t]); return was.call(this, v, t); }; });
  const press = async (k, ms = 80) => {
    const key = p.locator(`.radio [data-k=${k}]`);
    await key.dispatchEvent('pointerdown', { pointerId: 1 }); await wait(p, ms);
    await key.dispatchEvent('pointerup', { pointerId: 1 }); await wait(p, 150);
  };
  // The notes, and how long each of them is there, in milliseconds: until the next one, with the pause between them.
  const heard = async () => { const n = await p.evaluate(() => notes.splice(0)); return n.map(([v, t], i) => i + 1 < n.length ? `${v} ${Math.round((n[i + 1][1] - t) * 1000)}` : `${v}`).join(', '); };
  const is = async (what, want) => { const got = await heard(); check(`${on}: ${what}`, want.test ? want.test(got) : got === want, `${got}, should be ${want}`); };
  // An example answers the radio's first questions, and leaves it on channel 5.
  await example(p, 'Talk for the first time');
  await says(p, /462\.6625 MHz, low power/);
  await wait(p, 4_000);
  await press('menu', 1200);
  for (const k of ['down', 'down', 'down']) await press(k);
  await is('silent until somebody chooses one', '');
  await press('menu');
  await is('the one at the beginning is an R', '990 56, 660 112, 990');
  await press('down'); await press('menu');
  await is('the one at the end is a K', '660 112, 990 56, 660');
  await shot(p, on);
  await press('menu');
  await is('and the next one a horn', '990 68, 660');
  await press('exit');
  await p.keyboard.down(' ');
  check(`${on}: on the air`, await says(p, /on the air/, 4));
  await wait(p, 900);
  await is('heard while talking', '990 56, 660 112, 990');
  await p.keyboard.up(' ');
  await wait(p, 300);
  await is('and when the button is let go', '990 68, 660');
  // Two minutes of talking are the limit. Then the transmission ends by itself, with its beep, and another one tells the owner.
  await p.keyboard.down(' ');
  await wait(p, 900);
  await heard();
  await wait(p, 120_500);
  // (Between the two it waits for the next round of the radio, so that's half a second, more or less.)
  await is('the time is up', /^990 68, 660 5\d\d, 1000 80, 600$/);
  await p.keyboard.up(' ');
  await press('exit');
  // A star on the computer's keys is Shift and 8. Whoever lets go of Shift first has let go of the star all the same: it isn't held, and nothing is locked.
  for (const first of [['Digit8', 'Shift'], ['Shift', 'Digit8']]) {
    await p.keyboard.down('Shift'); await p.keyboard.down('Digit8'); await wait(p, 60);
    for (const k of first) { await p.keyboard.up(k); await wait(p, 30); }
    check(`${on}: a star, ${first[0]} let go first`, await says(p, /Weather radio/, 3));
    await wait(p, 2_000);
    check(`${on}: and no key is down any more`, await p.locator('.radio .hit').count() === 0);
    await press('exit', 1200);
  }
  // While the alarm sounds the display stays lit, however long it takes: 15 seconds are usual.
  const state = () => p.evaluate(() => { const c = document.querySelector('#radio').radio.core; return new Int32Array(c.memory.buffer, c.info(), 16)[0]; });
  for (let i = 0; i < 5; i++) await press('torch', 60);
  await press('menu');
  await wait(p, 25_000);
  check(`${on}: the alarm, and it's still light`, (await state() & 36) === 36, String(await state()));
};

await Promise.all([
  beeps('beeps'),
  beside('chart on a desktop', { viewport: { width: 1280, height: 900 }, colorScheme: 'light' }, 6),
  beside('chart on a tablet', { viewport: { width: 768, height: 1000 }, colorScheme: 'dark' }, 2),
  beside('chart on a phone', { ...pw.devices['Pixel 7'], colorScheme: 'light' }, 1),
  beside('chart on a small phone', { viewport: { width: 360, height: 740 }, colorScheme: 'dark' }, 1),
  examples('desktop', { viewport: { width: 1280, height: 900 }, colorScheme: 'light' }, any, async p => {
    // The radio remembers: the page again, and the same channel and language are there.
    await p.reload();
    await wait(p, 3500);
    await shot(p, 'desktop-again');
    await p.keyboard.press('*', { delay: 60 });
    check('desktop: keys of the computer', await says(p, /Weather radio/));
    await p.locator('#knob').click();
    check('desktop: off', await says(p, /^Off/));
    await p.locator('#knob').click();
    check('desktop: on again', await says(p, /Weather radio/));
  }),
  examples('phone', { ...pw.devices['Pixel 7'], colorScheme: 'dark' }, any, async p => {
    const [all, wide] = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
    check('phone: nothing sticks out', all <= wide, `${all} of ${wide}`);
    await shot(p, 'phone-whole', { fullPage: true });
  }),
  examples('plain', { viewport: { width: 1000, height: 800 }, colorScheme: 'dark' }, strict, async p => {
    check('plain: it really is the other program', await p.evaluate(() => typeof beowulfRadio === 'function'));
  }),
]);
await browser.close();
any.close();
strict.close();
console.log(bad ? `${bad} failed` : 'all fine');
process.exit(bad ? 1 : 0);
