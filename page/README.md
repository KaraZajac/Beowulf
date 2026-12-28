# The page to press it on

Beowulf in a browser: the firmware's own core (`firmware/core`), compiled for the web, with a made-up band around it instead of a radio chip. Screens, keys,
timing, words and lists are the real ones. Who talks when is made up; the repeaters, airports and weather stations are those of the lists around the
ZIP code that was typed.

The same radio is on [the website](https://beowulf.karazajac.io/keys/).

```sh
npm install binaryen playwright-core                    # anywhere; the first for the plain version, the second for the test
BINARYEN=.../node_modules/.bin ./build.sh               # makes build/: index.html, radio.js, plain.js, lists.js, player.js, beside.js
PLAYWRIGHT=.../ node test_page.mjs [FOLDER]             # every example in a real browser, a minute; pictures go to FOLDER
```

- `src/lib.rs` does what `firmware/src/main.rs` and `radio.rs` do with real chips, in the same rounds. **When the main loop there changes, this has to follow.**
- `page.html` is the page: the examples to press, the table of keys, and under them the chart that puts Beowulf beside the factory firmware and other handhelds.
  It's put together from pieces that the website ([site/](../site)) uses, too, as copies taken when a version is out:
  - `player.js` is the radio at work: the screen, the fingers, what people say, the examples.
  - `radio.html` and `radio.css` draw it. Every size there is so many times `--u`, so it can be made smaller as a whole.
  - `beside.js` and `beside.css` are the chart. Where its boxes come from is in [docs/COMPARISON.md](../docs/COMPARISON.md); Beowulf's numbers come from the lists while
    building.
  - Every sentence in the two scripts goes through `say("…")` as one plain string, with `{names}` for what changes. The website has them in other languages.
- `plain.js` is the same program as plain JavaScript, for browsers that don't run WebAssembly. `plain.py` works around a fault of the converter.

It already found a bug that no film showed: "Channel 20" had lost its number in the busy view.
