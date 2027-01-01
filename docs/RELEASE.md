# How a release is made

Only Kara decides that there is one, and what's put on a real radio. These are the steps, in this order.

1. **The number** goes into `firmware/Cargo.toml`, `firmware/core/Cargo.toml`, `firmware/Cargo.lock` (twice) and `page/Cargo.lock`. The radio shows it in "About", and the loaders go by it.
2. **Build:** `page/build.sh` makes the firmware, too. Then `python3 install/build.py`.
3. **Test** what was built, all of it: `firmware/check.sh`, `loader/test_loader.py`, `install/test_install.py`, `page/test_page.mjs`. They can run beside each other in a copy of the project, with `JOBS` processes each.
4. **On a real radio,** if its owner says so: `loader/beowulf.py install`, then `check`. What has been tried goes into [FIRST-RADIO.md](FIRST-RADIO.md).
5. **Commit** firmware, page, loaders and documents. The website wants to say from which commit its radio is, so this comes before the next step.
6. **The website's copies:** in `site/`, `node scripts/take.mjs && node scripts/screens.mjs`. New pictures for the README: `python3 docs/img/make.py`.
7. **What the website says:** `ON_RADIOS`, `RELEASED` and `UNTRIED` in `site/src/lib/stage.js`, a line in `VERSIONS` and the two lists in `site/src/pages/about.astro`, `site/src/pages/features.astro`, and a text for each new app in `site/src/lib/apps.js`.
   The README's "Where it stands" as well. Nothing of this goes into `main` before the release is out, because the website can be built from there at any time.
8. **Test the website** in all three browsers ([how](../site/README.md)), and the whole installer with `install/test_whole.py`, on a computer that has nothing else to do.
9. **Pack:** `python3 tools/release.py` makes the zip file. It refuses if anything in it isn't committed. Its files have to be the ones that were tested.
10. **Publish:** push, `gh release create`, and then the website. Afterwards download the zip file and the installer once, and compare them with what was tested.

`firmware/build.sh` gives the same bytes for the same source, so everybody can check a release: build its tag, and compare `beowulf.bin` and the packs.
