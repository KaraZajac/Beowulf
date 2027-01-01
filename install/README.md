# The page that installs it

Puts Beowulf on a radio right from the browser: no Python, no terminal. Chrome, Edge or Firefox (151 or later, which asks one more question the first time) on a
computer, and the programming cable. It does what
[`loader/beowulf.py install`](../loader/README.md) does, in the same order and with the same checks.

It has a second way through it, **back to the factory firmware** (`#back` in its address), which does what [`beowulf.py stock`](../loader/README.md#back-to-the-factory-firmware) does.

**On 2026-12-28 it brought two real radios from 0.2.0 to 0.4.0, and put Beowulf on a third one that still had Baofeng's own firmware.** Before that the finished page had taken an emulated radio through its whole life in Firefox
and in Chromium (`test_whole.py`). The way back has worked on a real radio, too, on 2026-12-30. `TRIED` in `build.py` names what a real radio has been through, and the page says the rest itself.

```sh
python3 build.py                                        # makes build/index.html, one file with everything in it
```

That one file is the whole thing: the firmware, the lists, the languages, the license questions, the fonts, the pictures. It works from a web server (`https`) or saved on a disk, without the
internet. Its own rules (a Content-Security-Policy) forbid it to connect to anything but the place where Baofeng's three files are, and it only asks there when somebody presses the button for the way
back. So what it copies from a radio stays on that computer. It knows all three by their sums and takes no others.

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
python3 test_whole.py                                   # the finished page and the emulated radio, in Firefox and Chromium, in real time: ten minutes
python3 test_whole.py --page https://beowulf.karazajac.io/installer/       # the same with the one that's online
```

`test_install.py` is the one that counts: at the other end of the cable is the loader's simulated radio, with the real bootloader's code, the real firmware file and,
in two tests, Baofeng's own firmware. The power goes, the cable comes out, bytes arrive wrong. `test_page.mjs` clicks through every branch and looks for text
that's hard to read, things that don't fit on the screen, and questions to other computers.

`test_whole.py` is the last one before a new version goes online: the page as everybody gets it, its own rules included, in real browsers, and at their serial port the simulated radio, whose clock is
that of the computer. One radio's life in a row: an older Beowulf gets this one, goes back to Baofeng's V0.22 with the files from GitHub, and gets Beowulf again, while the cable comes out in the middle of it.
After each step it compares every byte of the radio with what has to be there, and at the end Baofeng's own V0.22 is started from what's in the memory chip. `--old FOLDER` begins with a version that was released.

What only a real radio and a real cable can show: how fast the browser's serial port is with each kind of cable, and which drivers people need.
