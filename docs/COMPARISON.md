# Beowulf and the expensive handhelds

Kara's question, 2026-12-26: how does Beowulf compare with more expensive handhelds, and is there a line such as "turns your $40 radio into a $500 one"? Prices and
features were looked up that evening. **Nothing of this goes public before Beowulf has run on a real radio.**

## The short answer

At finding and setting up what's around you, Beowulf plays in the league of $450 to $750 radios, and in part ahead of them. As a radio it stays a $40 one: receiver,
filters, one channel at a time. No firmware changes that.

| | Beowulf on a UV-5RM | Icom ID-52A PLUS | Kenwood TH-D75A | Yaesu FT5DR |
|---|---|---|---|---|
| Price | $33 to $41 for the radio, Beowulf is free | about $600 | $750, $550 in a sale | $360 to $510 |
| **Finding what's there** | | | | |
| The nearest repeaters | from 10,266 built in, by ZIP code | from up to 2,500, by GPS | from up to 1,500, by GPS | not found in its specifications |
| The nearest airports and weather stations | 5,078 and 1,031 built in | receives them, no list found | same | same |
| Who's talking right now | every channel of a group as a bar | picture of the band | only on a computer, over USB | picture of the band, up to 79 channels |
| Finds a friend's channel and code by itself | yes, in seconds | the tone, on a known channel | the tone, on a known channel | the tone, on a known channel |
| Collects what's on the air, with frequency and tone | yes | no | no | no |
| Family radio and GMRS channels with their codes | built in | no | no | no |
| Setting up without a computer | three questions and a ZIP code | lists preloaded, the rest by hand | same | same |
| **Being a radio** | | | | |
| Two channels at the same time | no | yes | yes | yes |
| GPS, position over the air | no | yes | yes, APRS | yes, APRS |
| Digital voice | no | D-STAR | D-STAR | C4FM |
| Bluetooth, a case that can get wet | no | yes, IPX7 | yes, IP54/55 | yes, IPX7 |
| Records what was said | no | yes | not found | yes |
| Receiver and filters | one cheap chip | better | better | better |
| Two channels in turn | yes | not needed | not needed | not needed |
| Battery saver | yes | yes | yes | yes |
| Hands-free (VOX) | yes | not looked up | yes | not looked up |

Until 2026-12-26 the battery saver, VOX and watching two channels were missing, which even the factory firmware has. Kara had them built the same evening.

It fits only one of the boards sold as "UV-5RM". The UV-5RM Plus, which Baofeng itself sells now, has another chip inside ([README](../README.md#first-which-radio-is-it)).

## The line

Proposed, Kara decides:

1. **Beowulf gives your $40 radio the brains of a $500 one.** Says what a firmware is, the brains, and promises nothing about the rest.
2. **The $40 radio that knows more repeaters than a $750 one.** 10,266 against 1,500 and 2,500. True, and anybody can check it.
3. **Type your ZIP code. Start listening.** No price at all, for people who don't know what a Kenwood costs.

Not "turns it into a $500 radio with similar features": the first ham who reads it asks about GPS, digital voice and the receiver, and is right.

An honest second line makes the first one stronger: *It won't add GPS, digital voice or a better receiver. No software can.*

## Sources, 2026-12-26

- **UV-5RM:** [$38.99 at Amazon](https://budgetbuzz.deals/product/B0H2TPK2MK/baofeng-radio-uv-5rm-10w-ham-radio-handhelduv5r-long-range-walkie-talkie-b0h2tpk2mk/), $32.99 in November; [UV-5RM Plus $40.99 at Baofeng](https://www.baofengradio.com/products/uv-5rm-plus)
- **ID-52A PLUS:** [2,500 repeaters](https://www.icomamerica.com/lineup/products/ID-52APLUS), [nearest 20 of each kind within 100 miles, FM too](https://www.manualslib.com/manual/2493468/Icom-Id-52a.html?page=47),
  [tone scan](https://www.manualslib.com/manual/2493468/Icom-Id-52a.html), [recorder, waterfall](https://static.dxengineering.com/global/images/instructions/ico-id-52aplus_tl.pdf), [price](https://hamdeals.com/black-friday-2026/)
- **TH-D75A:** [1,500 repeaters, preloaded](https://www.manualowl.com/m/Kenwood/TH-D75/Manual/726626?page=93), [nearby repeaters](https://www.kenwood.com/usa/com/amateur/th-d75a/), [tone search, battery saver](https://rigpix.com/kenwood/thd75ae_manual.pdf),
  [band picture only through a computer](https://www.kenwood.com/i/products/info/amateur/pdf/TH-D75AE_IDM.pdf), [price](https://hamdeals.com/black-friday-2026/)
- **FT5DR:** [79 channels in its band picture, GPS, APRS, IPX7](https://www.gigaparts.com/yaesu-ft5dr-c4fm-fm-dual-band-transceiver.html),
  [tone search](https://www.manualslib.com/manual/2235812/Yaesu-Ft5dr.html?page=10), [price](https://www.ke6mgb.com/guides/best-handheld-ham-radios.html)
- Between them: BTECH UV-PRO, $160 to $198, [set up from a phone over Bluetooth](https://baofengtech.com/?p=236514); its nearby repeaters are in the phone, not in the radio.

What "not found" and "no" mean: not in the maker's list of features or the manual's pages we read. Somebody who owns one may know better.
