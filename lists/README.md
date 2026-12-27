# The open repeater list

`build.py` packs all lists for the radio, see [docs/LISTS.md](../docs/LISTS.md). `cache/`, `us-plain/` and `us.pack` are made by it. Only `us.pack` is in the repository.
`fcc.py` gets the FM stations first: six tables of the FCC's license database, some 200 MB of it, without loading the rest.
`emergency.csv` has the channels of the group "Emergency", typed in from CISA's field guide, with its name for each and the page.

Kara's idea, 2026-12-26: a free and open list, instead of asking for somebody else's. It's `repeaters-us.csv`.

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

After adding: `python3 build.py`, then `firmware/check.sh`.

## Lists that others give away

- **HearHam**, "free to use and free to use in your application".
- **Indiana Ham Radio**, whose own file says "Ours. Use it freely.": 157 repeaters from the clubs' pages, each with source, date and quote. `build.py` fetches both.
- **The coordinators'** lists are the official ones, and hardly any may simply be used. [COORDINATORS.md](COORDINATORS.md) has a letter and whom to send it to first,
  [coordinators-survey.md](coordinators-survey.md) what each of the 47 says.

**License:** proposed CC0, free for anyone and any use, other radio firmware included. Kara decides.
