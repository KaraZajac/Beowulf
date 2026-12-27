# beowulf.karazajac.io

The website: a static Astro site, and the radio in it is the firmware's own core. How it gets onto the server is in [../docs/deploy.md](../docs/deploy.md).

```sh
npm ci
npm run build                                                    # makes dist/, a second
PLAYWRIGHT=/folder/with/node_modules/ node scripts/test.mjs      # the whole site in a real browser, a minute
```

## Where things come from

- **The radio** is `../page`: `player.js`, `radio.html`, `radio.css`. The chart is `../page/beside.js` and `beside.css`. Vite takes them from there while building and gives them
  the site's own `say()` (`astro.config.mjs`). Nothing of it is copied by hand.
- **The program** in `src/radio/` was made from the firmware's core by `../page/build.sh`: `radio.wasm`, the same as plain JavaScript for browsers without WebAssembly, and the Spanish
  words. `made.json` says from which commit, and holds every number the pages name. The lists are `../lists/us.pack` itself.
- **The installer** in `public/installer/` is `../install/build/index.html`, one file with everything in it. `/install/` is the page that leads into it.
- **The screens** in `src/radio/screens/` are painted by the same core in Node. They're on `/features/`, for whoever comes without scripts, and in the picture that links show (`scripts/og.mjs`).

**When the firmware has changed** and the site should show it, in a clone with the toolchain:

```sh
../page/build.sh && python3 ../install/build.py
node scripts/take.mjs && node scripts/screens.mjs
npm run build && PLAYWRIGHT=... node scripts/test.mjs
```

## Where Beowulf stands

`src/lib/stage.js` is the one place that knows what has been tried on a real radio, whether the installer writes to one, and whether the site is open.

- `UNTRIED` has a word for each function that only the simulated radio has seen. Take one out, and the note beside that function goes away on the front page and on `/features/`.
- The two lists on `/about/`, "What real radios have shown" and "What's still open there", are written by hand, and so are the versions.
- `docs/FIRST-RADIO.md` says what's true. Kara's place, desk and radios stay out of the pages.

## The looks

Paper to read on, and lilac for the top of every page. Red Hat Display for headings, Red Hat Text for reading, Jersey 20 for the name and for whatever stands on the radio's own screen. The chart, the map and
the end of every page are dark in both themes. The styles all pages share are in `src/styles/global.css`, and each page has a file of its own beside it.

## Good to know

- Every sentence a script shows goes through `say("…")` as one plain string, so that the site can have other languages (`src/scripts/say.js`).
- `src/scripts/lists.js` reads the radio's lists in the browser and works out distances as the radio does, so the page and the screen say the same.
- The map has no borders and asks nobody for anything: the ZIP codes draw the country. Its colors were checked for color blindness, all pairs, on the dark ground.
- A story on the front page is acted out when one gets to it. Not for whoever wants less motion, and not within 20 seconds after somebody pressed a key.
- The radio speaks English and Spanish. On the Spanish pages it asks its first question in Spanish, the pictures are the Spanish ones (`src/radio/screens/es/`), and it remembers its settings apart from
  the other pages' radio.
- What's typed stays in the browser. The site sets no cookies and asks no other computer for anything; the test checks that.
