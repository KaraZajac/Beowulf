// Where Beowulf stands. The one place to change when more has been tried on a real radio, or when something opens; every sentence about it on the site hangs on this.
// What has been tried: ../../../docs/FIRST-RADIO.md.

// For the translators only: SAYS=later npm run build makes the site as it will be one day, with everything tried. Never for the server.
export const later = globalThis.process?.env.SAYS === "later";

/** The day Beowulf first ran on real radios: on our two. */
export const FIRST_RADIO = "2026-12-27";
/** How many real radios have it by now, and the day the last of them got it. Two more sentences count them by hand: "Where it stands" on /about/, and the first board on /install/. */
export const RADIOS = { many: "three", since: "2026-12-28" };
/** The newest version that one of them has. As long as the site shows a newer one (src/radio/made.json), the pages say that no real radio has it yet. 0.6.0 is on one of our two since 2026-12-30. */
export const ON_RADIOS = "0.6.0";
/** The newest release on GitHub: what the program for Python brings. */
export const RELEASED = "0.6.0";
/** true once install/build.py says READY: then the installer writes to real radios. */
export const INSTALLS = true;
/** true once the site is open, and the source code with it. They belong together: the pages carry the firmware, and what it's built on is under the GPL. */
export const PUBLIC = true;

/** What the extras of the version on the site are, in the order of the radio's own list. The pages show no others. */
export const EXTRAS = ["band", "calls", "mychannels", "messages", "sideband", "find", "hide", "learn", "practice", "quiet", "share"];
/** Whether that version has "My call sign" in its settings. */
export const CALLSIGN = true;

/**
 * What only the simulated radio has seen so far. Whoever takes a word out of here also takes the note away that stands beside that function on the front page and on
 * /features/. The two lists on /about/ are written by hand.
 */
export const UNTRIED = new Set(later ? [] : [
  "stock-python", // the way back to the factory firmware with the program for Python. From the browser ("stock") it worked on one of ours on 2026-12-30
  "towers", // digital voices of a real system with several towers. One of ours has heard that kind on 2026-12-29, but only from our own transmitter
  "moved", // it notices that it's somewhere else
  "sense", // the search for whoever is on the air
  "match", // finding a friend's channel and code
  "two", // two channels in turn
  "storm", // the storm alert
  "direct", // hearing others without the repeater
  "squelch", // its nine steps
  "saver", // the battery saver
  "tones", // touch tones
  "vox", // hands-free
  "emergency", // the alarm, and every channel open
  "files", // channels from a file, with the program for Python. CHIRP itself works: Kara tried it both ways on 2026-12-28
  "music", // a call stops the music
  "exams", // the license practice with all three exams, since 0.5.0. With Technician alone, in 0.4.0, Kara tried it on 2026-12-28
]);
