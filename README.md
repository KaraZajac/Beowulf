<p align="center">
  <a href="https://beowulf.karazajac.io"><img src="site/public/og.png" width="820" alt="Beowulf makes a $40 radio your way into ham radio. A handheld radio shows its apps: First steps, What do I say?, Ham lingo, Spelling alphabet, Learn Morse."></a>
</p>

<p align="center">
  <a href="https://beowulf.karazajac.io"><b>Website</b></a> ·
  <a href="https://beowulf.karazajac.io/features/">Everything it can do</a> ·
  <a href="https://beowulf.karazajac.io/apps/">Its apps</a> ·
  <a href="https://beowulf.karazajac.io/keys/">Press the keys</a> ·
  <a href="https://beowulf.karazajac.io/install/">Install it</a> ·
  <a href="https://beowulf.karazajac.io/compare/">Beside other radios</a>
</p>

# Beowulf

**Free firmware for the Baofeng UV-5RM handheld radio, for everybody who wants to get into ham radio.** Type your ZIP code, and the radio knows the ham repeaters, airports, weather stations and FM stations around you. Listening takes no license, so there's something to
hear from the first minute. And the radio itself helps with what comes next: what to say on the air, what hams mean by 73 or QSL, Morse code, and the official questions of all three license exams. All of it is inside, the lists of the whole United States too, so it takes no computer, no
phone and no internet.

<p align="center">
  <img src="docs/img/apps.png" width="158" alt="Apps, each with a picture: First steps, What do I say?, Ham lingo, Spelling alphabet, Learn Morse">
  <img src="docs/img/near.png" width="158" alt="Near 98101: 40 repeaters, 16 airports, 4 weather stations">
  <img src="docs/img/everyone.png" width="158" alt="All channels as bars. Somebody is talking on channel 19">
  <img src="docs/img/weather.png" width="158" alt="Weather radio Seattle, 162.550, hearing">
  <br><sub>The apps · What's near you · Who's talking? · The weather</sub>
</p>

## What it does

- **It teaches you ham radio,** with apps behind the orange key: first steps with a new radio, fifteen small adventures; the words for a first call, a goodbye or an emergency; 80 words of ham lingo explained; the spelling alphabet; Morse code, letter by letter; and practice for the
  Technician, General and Extra exams, with their official questions.
- **It sets itself up.** 10,294 ham repeaters, 5,078 airports, 1,031 weather stations, 21,445 FM transmitters and 35,443 police, fire, town and county stations fit into a megabyte of the radio's memory chip. The nearest come first, with name,
  distance and direction.
- **Channels in ten groups:** family radio, ham, weather, aircraft, FM radio, boats, trains, police and fire, your own, and whatever it hears by itself.
- **Police and fire, by name,** from the FCC's licenses. You pick who, not a frequency: the radio looks through all of their channels about once a second and stays where somebody talks. [What the list can't know](docs/LISTS.md#police-fire-and-towns): above all, who's encrypted.
- **It finds who's talking:** a scan, all channels at once as bars, and a search through the bands that needs no list. Hold down talk on a friend's radio beside it, and it reads that one's channel and
  code.
- **It hears digital voices:** P25, which many police and fire departments and some hams use, the classic kind and that of systems with several towers. That takes a radio that says `5RHNRF`, without a B, and no wire has to be soldered for it. They're as loud as ordinary calls, wherever the knob is. Encrypted ones stay silent.
  The newer Phase 2 is in it as a beginning: so far it only opens our own test signal, and a real system stays silent, with a padlock on the screen. [How all that's possible](docs/P25.md)
- **It listens where the factory firmware can't:** everything from 18 to 620 MHz, and 851 to 869 and 896 to 960 MHz, where many of those digital systems are. All of that new part is for listening only.
- **Your favorites have a key of their own,** the blue one: held, it puts a channel on the watch list, up to eight; pressed, it shows them, and once more, it scans just those.
- **It listens along:** a storm alert, and music until a call comes in. There's hands-free talking, too, touch tones, beeps of its own, and a battery saver.
- **It knows the rules** of the United States. Talking is off at first, and the radio says which license a channel takes.
- **In an emergency,** five taps and a yes sound an alarm and open every channel the radio can talk on, until it's turned off.
- **It works with [CHIRP](https://chirpmyradio.com):** choose Baofeng 5RM, and edit your own channels on the computer, up to a thousand. [More about it](loader/README.md#chirp)
- **It speaks sixteen languages,** English, Spanish, French and Japanese among them. The channels you entered stay, and no list ever overwrites them.
- **And more apps:** a picture of the band, who was on the air, your channels changed on the radio itself, short messages from radio to radio, SSB and Morse to listen to, with the Morse written down as
  text, a way to find a hidden transmitter and a way to be one, the quietest channel, and any channel as a QR code for a friend's phone.

[All screens in one picture](docs/img/screens.png) · [All keys in one picture](design/keys.png) · [Beside radios for up to $750](docs/COMPARISON.md)

## Where it stands

**Beowulf 0.8.1 runs on a real radio since January 1, 2027,** one of ours. 0.6.0 followed every one of 48 digital test calls there. 0.4.0 has been on three radios since December 28, put there from the browser: two are ours, and the third is a
tester's and still had Baofeng's own firmware. Its owner says that everything worked perfectly. And since January 1 a user has 0.8.1 on the first radio with a B. Part of what Beowulf does has only been tried in an emulator so far, the storm alert and the emergency mode among it. Until those have
worked on a real radio, don't rely on them.
[What has been tried, and what hasn't](docs/FIRST-RADIO.md) · [Everything it can do](docs/PLAN.md#the-screens) · [What each version brought](https://github.com/KaraZajac/Beowulf/releases)

## Does it fit your radio?

Turn the radio off, hold **8**, turn it on, and read the first line. It takes ten seconds, and nothing has to be opened.

| First line | Radio chip | Beowulf |
|---|---|---|
| `5RHNRF` | FD6818 | **fits.** It runs on three radios that say exactly this, at least two of them with `V0.22` below it |
| `5RHNRFB`, also with a space or with something behind it: `5RHNRF B`, `5RHNRFB-YP07` | FD6818B | **fits, too.** It runs on one since January 1, 2027, and that's all we know so far. Digital voices don't work on it |
| `5RHBK` | BK4819 | not yet |
| Anything else | another one | no |

Go by that line, not by the name on the box. Radios sold as "UV-5RM" have one of at least four different radio chips inside, and with the wrong firmware a radio starts, but neither hears nor talks. A UV-5RM
Plus can say `5RHNRF`, too: by all that's known it's the same board with a stronger output stage ([more](docs/HARDWARE.md#the-uv-5rm-plus)), but nobody has tried Beowulf on one yet. Beowulf asks the chip who it is, and on one that it doesn't know it never transmits.

## Install it

It takes the programming cable for Baofeng radios with the two-pin plug, a full battery, and about five minutes. Everything the radio gives away is copied first.

- **The official installer is on [beowulf.karazajac.io](https://beowulf.karazajac.io/install/),** for Chrome, Edge or Firefox on a computer. It brings the newest version. It has put Beowulf on a real radio that still had
  Baofeng's own firmware, and updated two others.
- **With Python,** which put Beowulf on those two for the first time. Take the [latest release](https://github.com/KaraZajac/Beowulf/releases/latest), unpack it, and in its folder:

  ```sh
  python3 beowulf.py install
  ```

  Linux and macOS need nothing else, Windows also needs `pip install pyserial`.
- **It can also be installed through [BaoForge](https://github.com/Pyrodrifter/Radio-Mod-CPS),** somebody else's program for several Baofeng radios, in Chrome or Edge: [open it](https://pyrodrifter.github.io/Radio-Mod-CPS/app/) and follow
  [its steps for Beowulf](https://github.com/Pyrodrifter/Radio-Mod-CPS/blob/main/docs/GUIDE.md#beowulf). It uses this project's own install code, but it installs 0.4.0, not the newest version. With Beowulf it has only met simulated radios so far.

If the power goes or the cable comes out, start it again: the part of the radio that takes in a firmware is never touched. [More about it, and what to do if something goes wrong](loader/README.md)

### The way back

**A radio that says `5RHNRF` can have Baofeng's firmware back at any time,** from [the browser](https://beowulf.karazajac.io/installer/#back) or with `python3 beowulf.py stock`. That puts Baofeng's V0.22 on it, from
[a repository of its own](https://github.com/KaraZajac/baofeng-5rhnrf-stock). Your channels and the calibration stay. From the browser that has worked on a real radio; the program for Python has only met simulated ones so far.

**A radio with a B gets Baofeng's V0.07,** in the same way: a user with two of them has given us that one. Both see by themselves which of the two fits. On a radio with a B only simulated ones have tried it this way so far.

## May I talk with it?

Listening takes no license. On the ham bands, talking takes a ham license. On family radio, FRS and GMRS, the FCC allows only radios that it has approved for that. This one isn't, whichever firmware is on it,
and GMRS also takes a license. Beowulf says so when you press the talk button. What you switch on is your own responsibility.

To switch talking on, go to a ham or family channel and press the green key. "License" says what you have, and "Talking" is the switch for family radio.

## If something goes wrong

- **It speaks a language you can't read, or the settings are a mess:** turn it off, hold the red key, and turn it on. All settings are new then, and the first question is the language. Your channels stay.
- **The keys do nothing but show a lock:** hold `*`.
- **A dark screen after an update that was broken off:** hold both small side keys, turn it on, and install again. What the radio starts with is never touched, so that always works.
- **Anything else:** [what one sees, and what to do](docs/FIRST-RADIO.md#if-somethings-wrong)

## Build it, test it

```sh
git clone https://github.com/KaraZajac/Beowulf && cd Beowulf

# Makes firmware/build/beowulf.bin. Takes Linux on an ordinary PC with rustup, a C compiler and Python 3. The first time it gets Rust, about 1 GB
firmware/build.sh

# Puts it on a radio
python3 loader/beowulf.py install

# Every test of the firmware, two minutes. They compare it with other projects
python3 -m venv .venv && .venv/bin/pip install unicorn capstone pillow
reference/get.sh
PYTHON=$PWD/.venv/bin/python firmware/check.sh
```

The tests run the very file that goes onto a radio, in an emulated one: processor, memory chip, screen, keys and radio chip. They try every frequency from 18 to 1,300 MHz with every kind of license, press
keys at random, cut the power at every moment of saving, and compare what the radio chip is told with what Baofeng's own firmware tells it.

| Folder | What's in it |
|---|---|
| [firmware/](firmware/README.md) | The firmware, in Rust, and the emulated radio |
| [loader/](loader/README.md) | The program that puts it on a radio, copies everything first, and brings Baofeng's firmware back |
| [install/](install/README.md) | The same as a web page |
| [lists/](lists/README.md) | The lists of the whole country and how they're made, with an open list of repeaters. [Their format](docs/LISTS.md) |
| [page/](page/README.md) | The real screens and keys in a browser |
| [site/](site/README.md) | The website |
| [dumper/](dumper/README.md) | How two radios give a complete copy of their factory firmware |
| [docs/](docs) | [The plan](docs/PLAN.md) and why things are as they are, [the hardware](docs/HARDWARE.md), [ideas](docs/IDEAS.md), and [how a release is made](docs/RELEASE.md) |
| [tools/](tools) | What packs a release, and a few helpers |
| [design/](design) | The picture of the keys, the animation at the start, and the fonts |
| [reference/](reference/README.md) | Other people's projects that Beowulf is built on or has learned from |

## You can help

- **You have a radio with a B?** Beowulf runs on one of those, and we'd like to know how well. [What to look at](docs/FIRST-RADIO.md#trying-it-on-another-radio)
- **You know a repeater that's missing or wrong?** Tell us, and where the people who run it say so. [What may go into the list](lists/README.md)
- **You grew up with another language than English?** The radio speaks sixteen: [every word in a text file](firmware/languages), with the English beside it. Nobody who grew up with them has read
  them yet, so please do, and correct what sounds wrong.
- **You want to change the code?** [How it's built](firmware/README.md), and [what's decided](docs/PLAN.md). `firmware/check.sh` has to pass, and every new word on the radio has to be in all languages (`firmware/tools/languages.py` says which are
  missing). What you send in is under the same license as the rest. Use call signs that nobody can have, and no places that lead to somebody.

[Open an issue](https://github.com/KaraZajac/Beowulf/issues), and say what the first line of your radio is and which version of Beowulf it has (hold the green key, "About").

## Whose work it is

Beowulf is by [Kara Zajac](https://karazajac.io). Its radio part is built on [UV-5RM-Kestrel](https://github.com/polystirenman/UV-5RM-Kestrel), which grew from
[UV-5RM-Radio-Mod](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod) and [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open).
[amoxu](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE) took the radio apart and wrote down what's in it, and [k5njm](https://github.com/k5njm/uv-5rm-research) tried things on a real one. The repeaters
come from [HearHam](https://hearham.com), [Indiana Ham Radio](https://indianahamradio.com/data) and the clubs that run them, all the rest from the FAA, the National Weather Service, the FCC, CISA and the
Census Bureau.

**License:** [GPL-3.0](LICENSE), because Kestrel is. [Our own list of repeaters](lists/repeaters-us.csv) is free for everyone and for any use ([CC0](lists/LICENSE)), and the fonts are under the
[Open Font License](design/fonts). The questions of the ham exams are by their examiners, who put them into the public domain ([where they're from](firmware/exam)). There's no warranty: what you put on your radio is at your own risk. Beowulf has nothing to do with Baofeng.
