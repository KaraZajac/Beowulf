// The country as the radio knows it: every dot is a place from its lists, and nothing else draws this map. Whoever points at a place sets the radio up there.
import { away, music, nearest } from "./lists.js";
import { say } from "./say.js";
import { SHEET, project, unproject } from "./usa.js";

// Drawn in this order. The colors are told apart by everybody on this ground; see README.md.
const LAYERS = { music: ["#e35a36", 1.5], safety: ["#46c98b", 1.5], airports: ["#3a86f5", 2.2], repeaters: ["#cba6f7", 2.5], weather: ["#dfe04a", 3.1] };
const GROUND = ["#62508f", 1.3];
const [W, H] = SHEET;

const sheet = (xy) => {
  const out = new Float32Array(xy.length);
  for (let i = 0; i < xy.length; i += 2) [out[i], out[i + 1]] = project(xy[i], xy[i + 1]);
  return out;
};

/** `box` holds two canvases, one for the dots and one for what changes. `pick(zip)` is called when somebody points at a place. */
export function drawMap(box, lists, { pick, still }) {
  const [dots, over] = box.querySelectorAll("canvas"), d = dots.getContext("2d"), o = over.getContext("2d");
  const at = { ground: sheet(lists.zips.xy) };
  // Police, fire and towns come later, if somebody wants to see them (`add`).
  for (const k in LAYERS) at[k] = sheet(lists[k]?.xy ?? []);
  const shown = new Set(["repeaters"]);
  let k = 1, here = null, finger = null, began = 0, busy = false;

  const paint = (xy, color, size) => {
    const s = Math.max(1, size * k);
    d.fillStyle = color;
    for (let i = 0; i < xy.length; i += 2) d.fillRect(xy[i] * k - s / 2, xy[i + 1] * k - s / 2, s, s);
  };
  const draw = () => {
    d.clearRect(0, 0, dots.width, dots.height);
    paint(at.ground, ...GROUND);
    for (const [name, look] of Object.entries(LAYERS)) if (shown.has(name)) paint(at[name], ...look);
  };

  // Around the place: the forty repeaters the radio keeps, and lines to them, which grow for a moment.
  const mark = (now) => {
    busy = false;
    o.clearRect(0, 0, over.width, over.height);
    const px = devicePixelRatio;
    if (here) {
      const [x, y] = here.spot.map((v) => v * k), grown = still ? 1 : Math.min(1, (now - began) / 700), ease = 1 - (1 - grown) ** 3;
      o.lineWidth = px;
      o.strokeStyle = "#f3eaffb0";
      o.beginPath();
      for (const i of here.near) {
        const nx = at.repeaters[2 * i] * k, ny = at.repeaters[2 * i + 1] * k;
        o.moveTo(x, y);
        o.lineTo(x + (nx - x) * ease, y + (ny - y) * ease);
      }
      o.stroke();
      o.fillStyle = "#f3eaff";
      o.fillRect(x - 4 * px, y - 4 * px, 8 * px, 8 * px);
      o.strokeStyle = "#1b1426";
      o.lineWidth = 2 * px;
      o.strokeRect(x - 5 * px, y - 5 * px, 10 * px, 10 * px);
      if (grown < 1) again();
    }
    if (finger) {
      const [x, y] = finger.spot.map((v) => v * k), r = 9 * px, text = finger.name;
      o.strokeStyle = "#f9e2af";
      o.lineWidth = 2 * px;
      o.strokeRect(x - r, y - r, 2 * r, 2 * r);
      o.font = `${22 * px}px "Jersey 20", sans-serif`;
      const wide = o.measureText(text).width + 14 * px, left = x + r + 6 * px + wide > over.width ? x - r - 6 * px - wide : x + r + 6 * px;
      o.fillStyle = "#f9e2af";
      o.fillRect(left, y - 14 * px, wide, 27 * px);
      o.fillStyle = "#1b1426";
      o.textBaseline = "middle";
      o.fillText(text, left + 7 * px, y + px);
    }
  };
  const again = () => {
    if (busy) return;
    busy = true;
    requestAnimationFrame(mark);
  };

  new ResizeObserver(() => {
    const w = Math.round(box.clientWidth * devicePixelRatio);
    if (!w || w === dots.width) return;
    for (const c of [dots, over]) [c.width, c.height] = [w, Math.round((w * H) / W)];
    k = w / W;
    draw();
    again();
  }).observe(box);

  // The ZIP code under a finger, if there is one within reach of it.
  const under = (e) => {
    const b = over.getBoundingClientRect(), x = ((e.clientX - b.left) / b.width) * W, y = ((e.clientY - b.top) / b.height) * H, spot = unproject(x, y);
    if (!spot) return null;
    const [[i, far]] = nearest(lists.zips, ...spot);
    // Nobody lives in the sea.
    return far * 69.09 > 90 * 4096 ? null : { i, spot: [at.ground[2 * i], at.ground[2 * i + 1]], name: `${String(lists.zips.codes[i]).padStart(5, "0")} ${lists.zips.states[i]}` };
  };
  over.addEventListener("pointermove", (e) => {
    if (e.pointerType === "touch") return;
    finger = under(e);
    over.style.cursor = finger ? "pointer" : "";
    again();
  });
  over.addEventListener("pointerleave", () => {
    finger = null;
    again();
  });
  over.addEventListener("click", (e) => {
    const f = under(e);
    if (f) pick(lists.zips.codes[f.i]);
  });

  return {
    add(name, xy) {
      at[name] = sheet(xy);
      draw();
    },
    show(name, on) {
      on ? shown.add(name) : shown.delete(name);
      draw();
    },
    /** Puts the mark at a ZIP code. */
    put(zip) {
      const i = find(lists, zip), x = lists.zips.xy[2 * i], y = lists.zips.xy[2 * i + 1];
      here = { spot: project(x, y), near: nearest(lists.repeaters, x, y, 40, 90).map(([n]) => n) };
      finger = null;
      began = performance.now();
      again();
    },
  };
}

/** The number of a ZIP code in the list, or of the one next to it, as the radio does it. -1 if there's none with these first three digits. */
export function find(lists, zip) {
  const { codes } = lists.zips, area = Math.floor(zip / 100);
  let best = -1;
  for (let i = 0; i < codes.length; i++) {
    if (Math.floor(codes[i] / 100) === area && (best < 0 || Math.abs(codes[i] - zip) < Math.abs(codes[best] - zip))) best = i;
  }
  return best;
}

const WAYS = [say("north"), say("northeast"), say("east"), say("southeast"), say("south"), say("southwest"), say("west"), say("northwest")];

/** What's near a ZIP code, in words, for whoever can't read the radio's screen. */
export function around(lists, i) {
  const x = lists.zips.xy[2 * i], y = lists.zips.xy[2 * i + 1];
  const place = (list, name) => {
    const [[i]] = nearest(list, x, y), { miles: n, way } = away(x, y, list.xy[2 * i], list.xy[2 * i + 1]), town = name(i);
    return n < 1 ? say("{town}, less than a mile away", { town }) : say(n === 1 ? "{town}, {n} mile {way}" : "{town}, {n} miles {way}", { town, n, way: WAYS[way] });
  };
  return [
    [say("Nearest repeater"), place(lists.repeaters, (n) => lists.repeater(n).town)],
    [say("Nearest airport"), place(lists.airports, (n) => lists.airport(n).town)],
    [say("Nearest weather station"), place(lists.weather, (n) => lists.station(n).town)],
    [say("FM stations that reach it"), say("{n}", { n: music(lists, x, y) })],
  ];
}
