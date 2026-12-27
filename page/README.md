# The page to press it on

Beowulf in a browser: the firmware's own core (`firmware/core`), compiled for the web, with a made-up band around it instead of a radio chip. Screens, keys,
timing, words and lists are the real ones. Who talks when is made up; the repeaters, airports and weather stations are those of the lists around the
ZIP code that was typed.

A private copy for Kara: https://claude.ai/artifact/N8XCjWNaK3GzGndxjnFwFK

```sh
npm install binaryen playwright-core                    # anywhere; the first for the plain version, the second for the test
BINARYEN=.../node_modules/.bin ./build.sh               # makes build/: index.html, radio.js, plain.js, lists.js
PLAYWRIGHT=.../ node test_page.mjs [FOLDER]             # every example in a real browser, a minute; pictures go to FOLDER
```

- `src/lib.rs` does what `firmware/src/main.rs` and `radio.rs` do with real chips, in the same rounds. **When the main loop there changes, this has to follow.**
- `page.html` is the page: the radio, the fingers, the examples, and under them the chart that puts Beowulf beside the factory firmware and other handhelds. Where the
  chart's boxes come from is in [docs/COMPARISON.md](../docs/COMPARISON.md); Beowulf's numbers come from the lists while building.
- `plain.js` is the same program as plain JavaScript, for browsers that don't run WebAssembly. `plain.py` works around a fault of the converter.

It already found a bug that no film showed: "Channel 20" had lost its number in the busy view.
