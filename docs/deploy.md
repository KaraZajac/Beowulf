# How beowulf.karazajac.io runs

The site is in [site/](../site/README.md), a static Astro build. It takes Node 22.12 or later and no secret, and it's served from the same machine as karazajac.io, behind Cloudflare.

**It's hidden until Kara opens it:** behind a password, kept out of every cache, with no link from anywhere. Beowulf runs on real radios since 2026-12-27, so what's missing is the public
repository, the installer on a real radio, and Kara's word.

- The server has a clone in `/srv/src/beowulf.karazajac.io` with only what the build needs: `site/`, `page/` and `lists/us.pack`.
- `site-deploy beowulf.karazajac.io site` pulls, builds and publishes. Nothing does that by itself: the site changes when somebody decides it should.

## The day it opens

**The site and the public repository open together.** The pages hand out the firmware itself (the radio in the browser, and the installer), and what it's built on is under the GPL: whoever gets the program may
have its source. In this order:

1. The wording: `site/src/lib/stage.js` (`UNTRIED`, `INSTALLS`, `PUBLIC`), and every page read once more. Prices in the chart looked up again if they're older than two weeks.
2. The firmware as it is then: [site/README.md](../site/README.md), "When the firmware has changed".
3. The other nine languages.
4. The public repository.
5. The password off, the usual caching on, a mirror on Tor, the card on karazajac.io/projects.
