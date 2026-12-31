# Beowulf beside other radios

## The line

**Beowulf makes a $40 radio your way into ham radio.** On the website since 0.7.0, because Kara wants it to say who Beowulf is for (2026-12-31): people who want to get into ham radio, to practice and to learn.

The first line was **Beowulf gives your $40 radio the brains of a $500 one,** chosen by Kara on 2026-12-26, and it still stands over the chart. It says what a firmware is, the brains, and promises nothing about the rest.

An honest second line makes it stronger: *GPS, talking in a digital voice, a better receiver: that's hardware, and no firmware can add it.* Not "a $500 radio with similar features": the
first ham who reads that asks about GPS, digital voice and the receiver, and is right. (Until 0.6.0 that line said "digital voice" as a whole. Since then Beowulf hears P25, and nobody else's firmware for this radio does.)

## The chart

It's on [the page to press it on](../page/README.md), under the radio: price against built-in repeaters, and 30 features side by side with the factory firmware and five
other handhelds. The boxes are `RADIOS` and `FEATURES` in `page/beside.js`; Beowulf's numbers come from the lists when the page is built. This file says where the
others come from.

- Beowulf's column is what it does. Part of that has only been tried in the emulator: [which](FIRST-RADIO.md#whats-open).
- Prices change. Look everything up again before the page is changed. The date is on it.
- An empty ring means: it isn't there, or we didn't find it. Somebody who owns one may know better.
- **For beginners** (2026-12-31): practice for the license exam, lessons in Morse code, and a list that explains what hams say. Neither the TH-D75A's manual nor both manuals of the FT5DR say anything like that, and neither do the pages of the others that are named
  below. Older handhelds of Yaesu's had Morse lessons, the VX-8DR for example.
- What Beowulf lacks is in the chart, too: reading the screen aloud, which the factory firmware does, turning itself off, and everything that takes other hardware.

It fits two of the boards sold as "UV-5RM", and the name on the box doesn't tell which one it is ([README](../README.md#does-it-fit-your-radio)).

## Where the boxes come from, 2026-12-26

### Factory firmware of the UV-5RM, $39

- What it tunes: 108 to 174, 200 to 260, 350 to 390 and 400 to 520 MHz, by [RigPix](https://rigpix.com/baofeng/5rm.htm), [Baofeng's page for the UV-5RM Plus](https://www.baofengradio.com/products/open-box-uv-5rm-plus) and
  [CHIRP's driver](https://github.com/kk7ds/chirp/blob/master/chirp/drivers/baofeng_uv17Pro.py) (looked up on 2026-12-31). FM stations come through a chip of their own.
- The menu in Baofeng's own file for this family of boards, `5RH_NRF_V0.13_231121.BF` from [amoxu's collection](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE), unpacked with `loader/stock.py`:
  `SAVE`, `VOX`, `VOX DELAY`, `TDR`, `Scan CTCSS`, `Scan DCS`, `LANGUAGE`. Nothing about repeaters, places or several channels at once. Kara's radios came with V0.22, a newer one.
- CHIRP's driver for this radio: air band, FM radio, VOX in nine steps, battery saver in three, dual watch, touch tones, a voice in English or Chinese. Nothing about turning
  itself off, or about a repeater's other frequency.
- [KI4TQN's quick start](https://ki4tqn.com/blog/baofeng-5rm-quick-start/): the lime key held "near another transmitting radio to clone its frequency and tone data", `0` held for the weather band,
  999 channels, five steps to save one.
- The memory chip holds settings, fonts and voices, and no lists ([HARDWARE.md](HARDWARE.md)).
- $38.99 at Amazon, $32.99 in November.

### Quansheng UV-K5 with F4HWN's firmware, $40

The best-known free firmware for a radio at this price, Apache 2.0. [README](https://github.com/armel/uv-k5-firmware-custom), [menu](https://github.com/armel/uv-k5-firmware-custom/wiki/Menu),
[operation](https://github.com/armel/uv-k5-firmware-custom/wiki/Radio-operation).

- It comes in several versions, because not everything fits at once: Bandscope, Broadcast, Basic, RescueOps, Game. The spectrum is in some, music stations in some, NOAA weather only in RescueOps, VOX in all
  but Basic.
- Battery saver, two channels in turn, copying frequency and tone from a radio close by. No list of repeaters.
- [Keys](https://github.com/armel/uv-k5-firmware-custom/wiki/Button-functions): the talk button "held together with any of the front keypad buttons transmits DTMF codes", and a
  "reverse mode". `SetOff` in the menu: it "goes into deep sleep" after a while. No voice.
- [Menu](https://github.com/armel/uv-k5-firmware-custom/wiki/Menu): "AM / USB can be used for listening only". No messages on either page.
- It tunes 18 to 630 and 840 to 1,300 MHz: [`frequencies.c`](https://github.com/armel/uv-k5-firmware-custom/blob/main/frequencies.c), and `ENABLE_WIDE_RX` is on in its `Makefile` (2026-12-31).
- $40 at Radioddity ([73QRZ](https://73qrz.com/prices)).

### BTECH UV-PRO, $198

[BTECH's page](https://baofengtech.com/product/uv-pro/), [manual](https://www.manualslib.com/manual/3583790/Btech-Uv-Pro.html), [Miklor's review](https://miklor.com/COM/Review_UV-PRO.php).

- "Rapid Scan" shows "the frequency and tones of a nearby transmitter". Dual watch, battery saving, VOX, NOAA alert, FM radio, GPS, APRS, Bluetooth, IP67.
- [Manual of its app](https://baofengtech.com/wp-content/uploads/2025/11/BTECH-APP-Updated-Manual-2025-9-9.pdf): touch tones, "Auto Power-Off". Nothing about a repeater's other frequency or a voice.
- "APRS messaging", "Exchange short data messages when voice is not the best tool". Only "analog voice", and AM for aircraft: no SSB.
- It tunes 136 to 174 and 400 to 520 MHz, and aircraft (Miklor's review).
- Set up from a phone. No repeaters in the radio, and the app doesn't fetch them either ("I wish the app could pull the repeater info for your area", a review in the App Store).

### Yaesu FT5DR, $475

[GigaParts](https://www.gigaparts.com/yaesu-ft5dr-c4fm-fm-dual-band-transceiver.html) ($374.95 after a rebate), [advance manual](https://www.manualslib.com/manual/2235812/Yaesu-Ft5dr.html),
[operating manual](https://www.manualslib.com/manual/2172577/Yaesu-Ft5dr.html).

- Two receivers, band scope with up to 79 channels, search for an unknown tone or code, `SAVE RX`, VOX with its own microphone, weather alert, FM radio, GPS, APRS, C4FM, Bluetooth, recorder, IPX7.
- Touch tones, `APO` after half an hour to twelve hours, and 'The "reverse" state temporarily reverses the transmit and receive frequencies'. No voice in either manual.
- [Its APRS manual](https://www.manualslib.com/manual/2315143/Yaesu-Ft5dr.html) has a list of messages and a screen to write them, and wants the call sign first. No SSB or CW in the operating manual.
- No list of repeaters in either manual.
- It hears 520 kHz to 999.995 MHz, without the frequencies of cell phones ([operating manual](https://www.rigpix.com/yaesu/ft5de-dr_manual.pdf), its specifications).

### Kenwood TH-D75A, $650

[Manual](https://rigpix.com/kenwood/thd75ae_manual.pdf), [in-depth manual](https://www.kenwood.com/i/products/info/amateur/pdf/TH-D75AE_IDM.pdf),
[GigaParts](https://www.gigaparts.com/kenwood-th-d75a-144-220-430mhz-tri-band-handheld-transceiver-with-d-star-and-aprs.html) ($549.95 after a rebate).

- "The repeater list is pre-installed at the time of purchase. Up to 1,500 repeaters": **D-STAR repeaters only**, chosen by country and state (page 16-15 and the in-depth manual's list of
  files). Until 2026-12-26 this file said they were found by GPS. That was wrong.
- The band picture needs a program on a computer. VOX needs a headset ("VOX is ON and headset is not connected" is among its troubles). Finds the tone of a known frequency.
- Two receivers, battery saver, weather alert, FM radio, GPS, APRS, Bluetooth, recorder, IP54/55.
- ["SSB/CW reception is also possible"](https://www.kenwood.com/sg/com/amateur/th-d75a/), from 0.1 to 524 MHz. Text messages are among its APRS functions.
- Touch tones, "Reverse function", "Voice guidance", "Auto Power Off" after 15, 30 or 60 minutes.

### Icom ID-52A PLUS, $750

[Icom's page](https://www.icomamerica.com/lineup/products/ID-52APLUS), basic manual of the PLUS, [advanced manual](https://www.manualslib.com/manual/2493468/Icom-Id-52a.html) of the ID-52A,
[DX Engineering](https://www.dxengineering.com/parts/ico-id-52aplus) ($724.95 after a rebate).

- "A repeater list is preloaded", up to 2,500, digital and FM; how many come with it isn't said. By GPS it shows "up to 20 nearby DV and FM repeaters" within 100 miles (page 47).
- Touch tones (page 193), "Auto Power OFF", a "Speech function" that "audibly announces the displayed frequency". "Hold down [SQL] to listen on the repeater input frequency" (page 177).
- It hears 108 to 174 and 225 to 479 MHz, by [Icom's own table](https://www.icomamerica.com/lineup/products/ID-52APLUS/).
- It "can send digital voice with data, text messages, GPS location information and pictures". Modes: "DV, FM, FM-N, WFM, AM, AM-N", so no SSB.
- Waterfall, tone scan (page 166), two receivers, power save, weather alert, FM radio, recorder, GPS with D-PRS, D-STAR, Bluetooth, IPX7. VOX shows up "when you connect the HS-94, HS-95, or HS-97 headset".
