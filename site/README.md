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
- **The installer** in `public/install/` is `../install/build/index.html`, one file with everything in it.
- **The screens** in `src/radio/screens/` are painted by the same core in Node. They're for whoever comes without scripts, and for the picture that links show (`scripts/og.mjs`).

**When the firmware has changed** and the site should show it, in a clone with the toolchain:

```sh
../page/build.sh && python3 ../install/build.py
node scripts/take.mjs && node scripts/screens.mjs
npm run build && PLAYWRIGHT=... node scripts/test.mjs
```

## Where Beowulf stands

`src/lib/stage.js` is the one place that knows whether there has been a real radio. Every sentence about it hangs on that.

## Good to know

- Every sentence a script shows goes through `say("…")` as one plain string, so that the site can have other languages (`src/scripts/say.js`).
- `src/scripts/lists.js` reads the radio's lists in the browser and works out distances as the radio does, so the page and the screen say the same.
- The map has no borders and asks nobody for anything: the ZIP codes draw the country. Its colors were checked for color blindness, all pairs, on the dark ground.
- A story on the front page is acted out when one gets to it. Not for whoever wants less motion, and not within 20 seconds after somebody pressed a key.
- What's typed stays in the browser. The site sets no cookies and asks no other computer for anything; the test checks that.
