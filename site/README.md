# beowulf.karazajac.io

The website: a static Astro site, and the radio in it is the firmware's own core.

```sh
npm ci
npm run build                                                    # makes dist/, a second
PLAYWRIGHT=/folder/with/node_modules/ node scripts/test.mjs      # the whole site in a real browser, a minute and a half
```

Before a new version goes online, the same test runs in Firefox and in WebKit, the engine of Safari and of every iPhone. Where those don't run, Microsoft's image has them, in the version of `playwright-core`. All three can run at the same time:

```sh
docker run --rm --ipc=host --security-opt label=disable --user $(id -u) -v $PWD:/site:ro -v /folder/with:/npm:ro -e HOME=/tmp -e PLAYWRIGHT=/npm/ -e BROWSER=webkit -w /site \
  mcr.microsoft.com/playwright:v1.66.1-noble node scripts/test.mjs
```

## Where things come from

- **The radio** in `src/radio/` is `player.js`, `radio.html` and `radio.css`, and **the chart** is `beside.js` and `beside.css`, all from `../page`. Vite gives them the site's own `say()`
  while building (`astro.config.mjs`).
- **The pictures of the apps** (`src/radio/icons.json`) are the drawings in `../firmware/core/src/ui/icons.txt`, and `src/components/AppIcon.astro` paints them, dot by dot as the radio does.
- **The program** beside them was made from the firmware's core by `../page/build.sh`: `radio.wasm`, the same as plain JavaScript for browsers without WebAssembly, `languages.pack`, all
  languages of the radio, and `exams.pack`, the questions of the license exams, which a page only loads once its radio runs. `made.json` says from which commit, and holds every number the pages
  name. The lists are `us.pack` from `../lists`.
- **These are copies on purpose.** `scripts/take.mjs` takes them all at once when a version is out. `../page` goes on with the next one meanwhile, and the player, the program and its words
  only fit each other. Whatever is wrong in them gets mended in `../page`, not here. The site needs nothing outside its own folder to be built.
- **The installer** in `public/installer/` is `../install/build/index.html`, one file with everything in it. `/install/` is the page that leads into it.
- **The screens** in `public/screens/` are painted by the same core in Node, once in every language that the site and the radio have in common. They're on `/features/`, for whoever comes without
  scripts, and in the picture that links show (`scripts/og.mjs`). Their addresses carry a number (`src/radio/screens.json`), because the pictures change and their names don't.

**When a new version is out** and the site should show it, in a clone with the toolchain:

```sh
../page/build.sh && python3 ../install/build.py
node scripts/take.mjs && node scripts/screens.mjs
npm run build && PLAYWRIGHT=... node scripts/test.mjs
```

## Where Beowulf stands

`src/lib/stage.js` is the one place that knows what has been tried on a real radio, whether the installer writes to one, and whether the site is open.

- `UNTRIED` has a word for each function that only the simulated radio has seen. Take one out, and the note beside that function goes away on the front page and on `/features/`.
- `RADIOS` says how many real radios have Beowulf, and since when. `ON_RADIOS` is the newest version that one of them has, `RELEASED` the one on GitHub. As long as the site shows a newer one, the pages say so by themselves.
- The apps are in `src/lib/apps.js`: what `/apps/`, `/features/` and the front page say about each one. Which ones there are, their order and their pictures come from the radio (`src/radio/icons.json`), and the site isn't built without a text for each.
- The two lists on `/about/`, "What real radios have shown" and "What hasn't been tried there yet", are written by hand, and so are the versions and what `/features/` says about digital voices.
- `../docs/FIRST-RADIO.md` says what's true.

## The looks

Paper to read on, and lilac for the top of every page. Red Hat Display for headings, Red Hat Text for reading, Jersey 20 for the name and for whatever stands on the radio's own screen. The chart, the map and
the end of every page are dark in both themes. The styles all pages share are in `src/styles/global.css`, and each page has a file of its own beside it.

## Good to know

- Every sentence a script shows goes through `say("…")` as one plain string, so that the site can have other languages (`src/scripts/say.js`).
- `src/scripts/lists.js` reads the radio's lists in the browser and works out distances as the radio does, so the page and the screen say the same.
- The map has no borders and asks nobody for anything: the ZIP codes draw the country. Its colors were checked for color blindness, all pairs, on the dark ground.
- A story on the front page is acted out when one gets to it. Not for whoever wants less motion, and not within 20 seconds after somebody pressed a key.
- The radio speaks the page's language where it can, from its first question on, and remembers its settings in every language apart from the others (`src/scripts/radio.js`). The pictures come from the
  folder of that language; which pages get them says `pictures` where the site's languages are made.
- `SAYS=later npm run build` makes the site as it will be one day, with everything tried: for the translators, so that those sentences are ready in time. It never goes on the server.
- What's typed stays in the browser. The site sets no cookies and asks no other computer for anything; the test checks that.
