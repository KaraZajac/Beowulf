// Reads the radio's own lists, lists/us.pack, in the browser: the same bytes that go into the memory chip.
// The format is described in docs/LISTS.md; firmware/core/src/lists.rs is the radio's own reader.
// Places come out as x and y in degrees, west and south of zero negative.

const LETTERS = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'";
const CALL = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const SIZE = { repeaters: () => 21, airports: (b, at) => 18 + 2 * b[at + 5], weather: () => 19, music: () => 7 };
const KINDS = Object.keys(SIZE);

const text = (b, at, n = 16) => {
  let s = "";
  for (let i = 0; i < n; i++) {
    const t = at + (i >> 2) * 3;
    s += LETTERS[(((b[t] << 16) | (b[t + 1] << 8) | b[t + 2]) >> (18 - (i % 4) * 6)) & 63];
  }
  return s.trimEnd();
};

export function read(bytes) {
  const b = bytes, v = new DataView(b.buffer, b.byteOffset, b.length);
  if (String.fromCharCode(...b.subarray(0, 4)) !== "BEOL" || b[4] !== 3) throw new Error("not a pack this page can read");
  const starts = [36, 40, 44, 48, 52].map((i) => v.getUint32(i, true));
  const lat = (y) => 17 + y / 256, lon = (x) => -181 + x / 256;

  // ZIP codes: a middle and a state for each first three digits, one bit for each number, two bytes for each code.
  const z = starts[0], codes = [], xy = [], states = [];
  for (let area = 0; area < 1000; area++) {
    const e = z + area * 10, my = v.getUint16(e, true), mx = v.getUint16(e + 2, true), step = 1 << (b[e + 6] & 7);
    let k = v.getUint16(e + 4, true);
    for (let n = 0; n < 100; n++) {
      const code = area * 100 + n;
      if (!((b[z + 10000 + (code >> 3)] >> (code & 7)) & 1)) continue;
      const p = z + 10000 + 12501 + k++ * 2;
      codes.push(code);
      xy.push(lon(mx + v.getInt8(p + 1) * step), lat(my + v.getInt8(p) * step));
      states.push(String.fromCharCode(b[e + 7], b[e + 8]));
    }
  }
  const out = { date: v.getUint32(24, true), size: b.length, zips: { codes: Uint32Array.from(codes), xy: Float32Array.from(xy), states } };

  // The other four: squares of one degree, and the records in each.
  KINDS.forEach((kind, i) => {
    const s = starts[i + 1], squares = v.getUint16(s, true), places = [], at = [];
    const square = (j) => [v.getUint16(s + 2 + j * 5, true), b[s + 4 + j * 5] | (b[s + 5 + j * 5] << 8) | (b[s + 6 + j * 5] << 16)];
    for (let j = 0; j < squares; j++) {
      const [number, from] = square(j), to = square(j + 1)[1], row = (number >> 7) << 8, column = (number & 127) << 8;
      for (let r = s + from; r < s + to; r += SIZE[kind](b, r)) {
        places.push(lon(column + b[r + 1]), lat(row + b[r]));
        at.push(r);
      }
    }
    out[kind] = { xy: Float32Array.from(places), at: Uint32Array.from(at) };
  });

  out.repeater = (i) => {
    const r = out.repeaters.at[i], step = v.getUint16(r + 2, true) & 0x3fff;
    const mhz = step < 1600 ? 144 + step * 0.0025 : step < 2800 ? 222 + (step - 1600) * 0.0025 : 420 + (step - 2800) * 0.0025;
    let n = v.getUint32(r + 5, true), call = "";
    for (let k = 0; k < 6; k++) { call = CALL[n % 37] + call; n = Math.floor(n / 37); }
    return { mhz, call: call.trim(), town: text(b, r + 9) };
  };
  out.airport = (i) => ({ town: text(b, out.airports.at[i] + 6), channels: b[out.airports.at[i] + 5] });
  out.station = (i) => ({ channel: b[out.weather.at[i] + 2], town: text(b, out.weather.at[i] + 7) });
  // How far an FM station reaches, in 1/4096 degree.
  out.reach = (i) => b[out.music.at[i] + 3] << 5;
  return out;
}

/** Where the stations of police, fire, towns and counties are, all over the country: from a list of its own, lists/safety.pack (docs/LISTS.md). Who they are only the radio reads. */
export function stations(b) {
  const v = new DataView(b.buffer, b.byteOffset, b.length);
  if (String.fromCharCode(...b.subarray(0, 4)) !== "BEOP" || b[4] !== 1) throw new Error("not a pack this page can read");
  const squares = v.getUint16(8, true), table = v.getUint32(40, true), behind = table + 7 * squares, xy = [];
  let at = 0;
  const bits = (n) => {
    let x = 0;
    for (; n > 0; n--, at++) x = (x << 1) | ((b[at >> 3] >> (7 - (at & 7))) & 1);
    return x;
  };
  // So many ones, a zero, and the rest in k bits.
  const rice = (k) => {
    let n = 0;
    while (bits(1)) n++;
    return (n << k) | bits(k);
  };
  for (let i = 0; i < squares; i++) {
    const e = table + 7 * i, number = v.getUint16(e, true);
    at = 8 * (behind + (b[e + 2] | (b[e + 3] << 8) | (b[e + 4] << 16)));
    for (let n = v.getUint16(e + 5, true); n > 0; n--) {
      // What it is and what it's called, then how far north and east in the square, and all its frequencies.
      at += 18;
      const north = bits(6), east = bits(6);
      xy.push((number & 127) - 181 + (east + 0.5) / 64, (number >> 7) + 17 + (north + 0.5) / 64);
      const many = rice(2), k = bits(4);
      for (let f = 0; f <= many; f++) rice(k);
    }
  }
  return Float32Array.from(xy);
}

// Distances and directions as the radio works them out, in whole numbers, so that the page never says 12 miles where the radio's screen says 11.
// Places are counted in 1/256 degree from 17 north and 181 west, distances in 1/4096 degree. The same as cosine(), way() and near() in lists.rs.
const TURN = (180 * 256) ** 2;
const cosine = (y) => {
  const v = Math.min(Math.max(y, 0), 55 * 256) + 17 * 256;
  return Math.trunc((TURN - 4 * v * v) / Math.floor((TURN + v * v) / 32768));
};
const units = (lon, lat) => [Math.round((lon + 181) * 256), Math.round((lat - 17) * 256)];
const apart = (x, y, lon, lat) => {
  const [px, py] = units(lon, lat), dy = py - y;
  return [Math.floor(((px - x) * cosine(y + Math.trunc(dy / 2))) / 2048), dy * 16];
};

/** From one place to another: whole miles, and which way, 0 for north, 1 for northeast and so on. */
export function away(ax, ay, bx, by) {
  const [dx, dy] = apart(...units(ax, ay), bx, by), far = Math.floor(Math.hypot(dx, dy)), a = Math.abs(dy), b = Math.abs(dx);
  const way = b * 128 <= a * 53 ? (dy >= 0 ? 0 : 4) : a * 128 <= b * 53 ? (dx >= 0 ? 2 : 6) : dy >= 0 ? (dx >= 0 ? 1 : 7) : dx >= 0 ? 3 : 5;
  return { miles: (far * 1105 + 32768) >> 16, way };
}

/** The numbers of the `n` places nearest to a place, at most so many miles away, and how far each one is, in 1/4096 degree. */
export function nearest({ xy }, lon, lat, n = 1, within = Infinity) {
  const best = [], [x, y] = units(lon, lat);
  for (let i = 0; i < xy.length; i += 2) {
    const [dx, dy] = apart(x, y, xy[i], xy[i + 1]), far = Math.floor(Math.hypot(dx, dy));
    if (far * 69.09 > within * 4096 || (best.length === n && far >= best[n - 1][1])) continue;
    let k = best.length;
    while (k && best[k - 1][1] > far) k--;
    best.splice(k, 0, [i / 2, far]);
    if (best.length > n) best.pop();
  }
  return best;
}

/** How many FM stations reach a place. */
export function music(lists, lon, lat) {
  const [x, y] = units(lon, lat);
  let n = 0;
  lists.music.at.forEach((_, i) => {
    const [dx, dy] = apart(x, y, lists.music.xy[2 * i], lists.music.xy[2 * i + 1]), reach = lists.reach(i);
    n += dx * dx + dy * dy <= reach * reach;
  });
  return n;
}
