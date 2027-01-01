// The apps of the version on the site, in the order of the radio's own list, each with the picture it has there (../radio/icons.json, from scripts/take.mjs).
import icons from "../radio/icons.json" with { type: "json" };

/** What each one does: its name on the radio, a line for lists, the text for /apps/, which example of ../radio/player.js shows it, a picture of its screen, that in words, and what no real radio has shown of it yet. */
const SAYS = {
  steps: {
    name: "First steps",
    short: "Fifteen small adventures with a new radio",
    says: ["Hear the weather, a pilot and a ham, catch a voice with the scan, keep a channel, talk to a friend: fifteen small adventures. The green key takes you there, and the radio ticks each one off by itself once it has happened."],
    example: "steps",
    shows: "steps",
    alt: "First steps, 2 of 15: Play some music. It's an FM radio, too. Calls still come in.",
  },
  phrases: {
    name: "What do I say?",
    short: "The words for the first call, a goodbye or an emergency",
    says: ["The words for a first call, an answer, a radio check, a goodbye or an emergency, with your own name or call sign in them. Hold the talk button, and they stay on the screen while you read them aloud. You're really on the air then, so the app tells you first that others will hear you, and on which channel. Families get other words than hams."],
    example: "words",
    shows: "words",
    alt: "What do I say? Hello, this is W7XYZ. Is anybody there? Below it the channel where the talk button sends: Calling 2 m.",
  },
  lingo: {
    name: "Ham lingo",
    short: "What hams mean by 73, QSL or Elmer",
    says: ["\"QSL, 73!\" Hams have a language of their own. Here are 80 of its words, from CQ to Rubber duck: what each one means, and how it sounds on the air. The number keys jump to a letter, as on a phone."],
    example: "lingo",
    shows: "lingo",
    alt: "Ham lingo: QSL. I got it. Also a postcard that proves you talked.",
  },
  spell: {
    name: "Spelling alphabet",
    short: "Alfa, Bravo, Charlie: your name, spelled out",
    says: ["Type a name or a call sign, and there it stands: Kilo, Alfa, Tango, Echo. To practice, the radio shows a letter, you say its word, and then you look."],
    example: "spelling",
    shows: "spelling",
    alt: "Spelling alphabet: KATE, and below it Kilo, Alfa, Tango, Echo.",
  },
  learn: {
    name: "Learn Morse",
    short: "Letter by letter, by ear",
    says: ["The radio plays a letter, and you pick the right one on the screen. It begins with two letters and adds the next one when you know those. It remembers how far you are, and nothing goes on the air."],
    example: "learn",
    shows: "learn",
    alt: "Learn Morse: which letter was it, K or M?",
  },
  exam: {
    name: "License practice",
    short: "The real questions of all three ham exams",
    says: [
      "The official questions of all three U.S. ham exams: Technician for the first license, then General and Extra. What you got wrong comes up again, and the radio remembers how far you are.",
      "The lime key starts an exam like the real one: 35 questions, and 26 right answers pass. Extra has 50 questions, and takes 37. In English only, like the official ones.",
    ],
    example: "exam",
    shows: "exams",
    alt: "License practice: Technician, General and Extra, and how many of their questions you know.",
    open: ["exams", "On real radios only the Technician exam has been tried so far."],
  },
  band: {
    name: "See the band",
    short: "Every signal nearby as a bar",
    says: ["Every signal from 144 to 148 MHz, for example, is a bar, whether it's in a list or not, and below it is the last half minute. The mark goes to the strongest one and says who it is."],
    example: "band",
    shows: "band",
    alt: "144 to 148 MHz: a bar for everybody who is on the air, and below it the name and the frequency of the marked one.",
  },
  calls: {
    name: "Who was on the air",
    short: "The last 32 calls",
    says: ["The last 32 calls the radio has heard: on which channel, how long ago, and how long each one was. The green key takes you there."],
    example: "calls",
    shows: "calls",
    alt: "Who was on the air: channel 22, just now, for 3 seconds. Then channels 20, 16 and 3.",
  },
  edit: {
    name: "My channels",
    short: "Rename, move or delete your own channels",
    says: ["Give your own channels another name, another frequency or another place in the list, or delete them: all on the radio itself."],
    example: "channels",
    shows: "mychannels",
    alt: "Magnolia, a channel of your own: name, frequency and tone, scan it, move, delete.",
  },
  texts: {
    name: "Messages",
    short: "Short texts from radio to radio",
    says: [
      "Up to 36 letters, without a phone and without a network. The other radio confirms by itself, and then yours says \"delivered\". Both need \"Messages\" open, on the same channel, without a repeater in between.",
      "On family channels the FCC allows this only for radios whose antenna can't come off. This one's can, so the radio asks first.",
    ],
    example: "message",
    shows: "message",
    alt: "Messages: On my way, delivered. KIM answers: Got it! See you soon.",
  },
  sideband: {
    name: "SSB and Morse",
    short: "Far-away voices, and Morse code as text",
    says: ["A receiver for what hams do away from the repeaters, and for shortwave from 18 MHz on. The Morse code of hams and beacons appears on the screen as text. It takes a better antenna than the one on the radio."],
    example: "morse",
    shows: "morse",
    alt: "SSB and Morse, 144.280, 2 m beacons. Written down: VVV DE W1XQZ BEACON = 10 WATTS AND A SMALL ANTENNA.",
  },
  finder: {
    name: "Find a transmitter",
    short: "For fox hunts, and for lost radios",
    says: ["Shows how strong a signal is, large and in fine steps, and beeps faster the stronger it gets. That's for fox hunts, where hams look for a hidden radio. To find the direction, hold the radio against your chest and turn slowly: when the signal is weakest, the transmitter is behind you."],
    example: "hunt",
    shows: "find",
    alt: "Find a transmitter: how strong the signal is, as a large number.",
  },
  hide: {
    name: "Hide a radio",
    short: "Be the fox that others look for",
    says: ["The other half of a fox hunt: this radio sends your call sign in Morse code again and again, and the others look for it. It takes a ham license, and you have to stay in control of the radio: any key ends it, and after an hour it stops by itself."],
    example: "hide",
    shows: "hide",
    alt: "Hide a radio: W7XYZ, on the air. Any key ends it.",
  },
  quiet: {
    name: "A quiet channel",
    short: "Finds the one with the least going on",
    says: ["Listens for a minute to all family channels, or to the usual ones where hams talk without a repeater, and suggests the one with the least going on. It can't know who comes later."],
    example: "quiet",
    shows: "quiet",
    alt: "A quiet channel: the one with the least going on.",
  },
  share: {
    name: "Share this channel",
    short: "A QR code for a friend's phone",
    says: ["A QR code for the camera of any phone: the channel's frequency, and what else has to be set, such as its code or a repeater's tone. It takes no app and no internet."],
    example: "share",
    shows: "share",
    alt: "Share this channel: a QR code.",
  },
};

/** All of them: `id` is also their place on /apps/. */
export const APPS = icons.map(({ name: id, color, rows }) => {
  if (!SAYS[id]) throw new Error(`src/lib/apps.js has no text for the app ${id}`);
  return { id, color, rows, ...SAYS[id] };
});
export const app = (id) => APPS.find((a) => a.id === id);
