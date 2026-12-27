# The page that installs it

Puts Beowulf on a radio right from the browser: no Python, no terminal. Chrome, Edge or Firefox (151 or later, which asks one more question the first time) on a
computer, and the programming cable. It does what
[`loader/beowulf.py install`](../loader/README.md) does, in the same order and with the same checks.

**It has only met simulated radios.** Until Beowulf has been on a real one, the page copies a real radio and goes no further; everything else works
with the pretend radio that's built in. `READY` in `build.py` changes that, and only after the day in [FIRST-RADIO.md](../docs/FIRST-RADIO.md).

```sh
python3 build.py                                        # makes build/index.html, one file with everything in it
```

That one file is the whole thing: the firmware, the lists, the languages, the fonts, the pictures. It works from a web server (`https`) or saved on a disk, without the
internet. Its own rules (a Content-Security-Policy) forbid it to connect to anything, so what it copies from a radio stays on that computer.

| File | |
|---|---|
| `radio.js` | what goes over the cable and in which order: `beowulf.py` in JavaScript. **What changes in one has to change in the other** |
| `computer.js` | the browser's serial port, the copies in its database, the zip file they're saved in |
| `pretend.js` | the pretend radio |
| `page.html`, `page.js` | what one sees: six steps and a drawn radio that shows where to press |
| `pictures.py` | photographs the emulated radio's screen for the drawing |
| `fonts/` | Jersey 20 and Red Hat Text, under the Open Font License |

## Tests

```sh
python3 test_install.py                                 # the loader's own tests with radio.js instead of beowulf.py, 75 s
node test_pretend.mjs                                   # all parts but the page, 10 s
PLAYWRIGHT=/folder/with/node_modules/ node test_page.mjs [FOLDER FOR PICTURES]      # the page in a real browser, 40 s
node test_firefox.mjs                                   # the most important ways through it in this computer's Firefox, 15 s
```

`test_install.py` is the one that counts: at the other end of the cable is the loader's simulated radio, with the real bootloader's code, the real firmware file and,
in two tests, Baofeng's own firmware. The power goes, the cable comes out, bytes arrive wrong. `test_page.mjs` clicks through every branch and looks for text
that's hard to read, things that don't fit on the screen, and questions to other computers.

What only a real radio and a real cable can show: how fast the browser's serial port is with each kind of cable, and which drivers people need.
