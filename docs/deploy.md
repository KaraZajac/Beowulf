# How beowulf.karazajac.io runs

The site is in [site/](../site/README.md), a static Astro build. It takes Node 22.12 or later and no secret, and it's served from the same machine as karazajac.io, behind Cloudflare.

**Until Beowulf has run on a real radio it's hidden** (Kara, 2026-12-27): behind a password, kept out of every cache, with no link from anywhere.

- The server has a clone in `/srv/src/beowulf.karazajac.io` with only what the build needs: `site/`, `page/` and `lists/us.pack`.
- `site-deploy beowulf.karazajac.io site` pulls, builds and publishes. Nothing does that by itself: the site changes when somebody decides it should.

## The day it opens

The first radio runs, and it's written down what was confirmed. Then, in this order:

1. The wording: `site/src/lib/stage.js` (`FIRST_RADIO`, `INSTALLS`, `PUBLIC`), and every page read once more. Prices in the chart looked up again.
2. The firmware as it is then: [site/README.md](../site/README.md), "When the firmware has changed".
3. The other nine languages.
4. The public repository.
5. The password off, the usual caching on, a mirror on Tor, the card on karazajac.io/projects.
