# Permission from RepeaterBook

Kara wants to ask for it (2026-12-26). **Status: written, not sent.** Kara sends it.

**The email:** [repeaterbook-email.txt](repeaterbook-email.txt), to `info@repeaterbook.com`, the address on
[their wiki](https://www.repeaterbook.com/wiki/doku.php?id=exports), or through <https://www.repeaterbook.com/admin-contact>. Worth attaching:
[img/screens.png](img/screens.png), so they see what it is.

**The form for programs:** <https://www.repeaterbook.com/api/token_request.php>, "I develop or maintain a distributed app". It needs a free
RepeaterBook account. Their published list of what to have ready, with our answers:

| They ask | Answer |
|---|---|
| Name and email | Kara fills this in |
| Project | Beowulf, firmware for the Baofeng UV-5RM, and its loader |
| Website or link | none yet; the address of the public repo once there is one |
| User-Agent | `Beowulf-Loader/0.1 (+address; contact email)` |
| What it does, who uses it | owners of this radio pick repeaters for their area and write them to their own radio |
| Private server or distributed | distributed, runs on the user's computer; every user has their own token |
| Commercial | no |
| Stores or passes on data | only into the user's own radio |
| Overlap with RepeaterBook | the radio sorts the channels stored in it by distance. No search, map or route planning; for looking up repeaters the loader links to RepeaterBook |

**Until they answer:** RepeaterBook's own site exports search results as a CHIRP or CSV file, ham and GMRS, for registered users and
personal use. Beowulf's loader reads that file. Nobody has to approve that, as long as the file stays with its owner. Kara can do this for their own radios, but such a file can't come with
Beowulf: "The data may not be redistributed in any form."

**Kara's idea (2026-12-26), now in the email:** use the exports RepeaterBook already has for Icom and Yaesu. Their Icom
["Repeater Group List (near repeater)"](https://www.repeaterbook.com/wiki/doku.php?id=repeater_group_list_generator) does what Beowulf
needs: up to 2,500 repeaters for a radio that finds the nearest one without internet. It's for personal use like every export, so each owner
downloads their own. The email asks whether Beowulf may read it, and whether they'd make one for Beowulf.
