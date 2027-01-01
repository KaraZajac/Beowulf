# The open repeater list

`build.py` packs all lists for the radio, see [docs/LISTS.md](../docs/LISTS.md). `cache/`, `us-plain/` and `us.pack` are made by it. Only `us.pack` is in the repository.
`safety.py` packs who has licenses for public safety, from the FCC, into `safety.pack`, which is in the repository, too ([how](../docs/LISTS.md#police-fire-and-towns)). `--get` fetches five tables of the FCC's file first, 270 MB. It needs the
Census Bureau's towns as well: `build.py --get`.
`fcc.py` gets the FM stations first: six tables of the FCC's license database, some 200 MB of it, without loading the rest.
`emergency.csv` has the channels that all rescuers share, at the end of the group "Police & Fire", typed in from CISA's field guide, with its name for each and the page.

`repeaters-us.csv` is a free and open list of repeaters, put together from what the people who run them say themselves. Kara's idea, 2026-12-26: instead of asking for somebody else's.

**What may go in**

- What the people who run a repeater say themselves: the club's or owner's page, or a message from them.
- Lists whose owner allows it, such as HearHam's.
- What a radio hears: frequency, tone, place, date.

**What may not:** anything copied from RepeaterBook, RadioReference, Feedline or a coordinator's directory without their permission. One
copied entry makes the whole list something others can't safely use. Many clubs also show "other repeaters in our area" on their page: those
aren't theirs, so they stay out, unless the page of whoever runs them says the same.

**Every line says where it's from and when it was checked.** `shift` is the usual one for the band unless the source says otherwise.
`position` is `area` when only the town is known. `source` is the page, and behind it a second one if only that has the call sign. `status` begins
with `on` or `off`; what its owners say is `off` also leaves the radio if HearHam still has it.

## Adding repeaters

[`collect.py`](collect.py) helps, and explains itself: `page` shows what a club's page says, `add` takes entries written by hand into the list, after checking each
one against its page: frequency, tone, call sign and town. `check again` asks all pages anew and says what has changed. `test_collect.py` tests it.

After adding: `python3 lists/build.py`, then `firmware/check.sh`. The first time the sources have to be there: `python3 lists/fcc.py` gets the FM stations (some 200 MB, five to ten minutes), and then `python3 lists/build.py --get` the rest and builds.

## Lists that others give away

- **HearHam**, "free to use and free to use in your application".
- **Indiana Ham Radio**, whose own file says "Ours. Use it freely.": 157 repeaters from the clubs' pages, each with source, date and quote. `build.py` fetches both.
- **The coordinators'** lists are the official ones, and hardly any says that it may be used, so nothing of theirs is in here. If yours may be, [tell us](https://github.com/KaraZajac/Beowulf/issues): the region
  gets better at once.

Whoever finds a mistake or misses a repeater can [say so](https://github.com/KaraZajac/Beowulf/issues). It helps to have the page of the club or owner that says it.

**License:** `repeaters-us.csv` and `emergency.csv` are free for everyone and for any use, other radio firmware included ([CC0](LICENSE)). `us.pack` also has HearHam's and Indiana's repeaters in it, by their
words above, and lists of the United States' government, which are public domain. So is all of `safety.pack`. The programs are under the [GPL-3.0](../LICENSE), like all of Beowulf.
