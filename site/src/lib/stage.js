// Where Beowulf stands. The one place to change when more has been tried on a real radio, or when something opens; every sentence about it on the site hangs on this.
// What has been tried is the firmware's to say: ../../../docs/FIRST-RADIO.md.

/** The day Beowulf first ran on real radios: on two of them. */
export const FIRST_RADIO = "2026-12-27";
/** true once install/build.py says READY: then the installer writes to real radios. */
export const INSTALLS = false;
/** true once the site is open, and the source code with it. They belong together: the pages carry the firmware, and what it's built on is under the GPL. */
export const PUBLIC = false;

/**
 * What only the simulated radio has seen so far. Whoever takes a word out of here also takes the note away that stands beside that function on the front page and on
 * /features/. The two lists on /about/ are written by hand.
 */
export const UNTRIED = new Set([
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
  "chirp", // channels from CHIRP or from a file
  "stock", // the way back to the factory firmware, in the browser
]);
