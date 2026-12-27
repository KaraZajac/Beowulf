// The country on one sheet: Albers' map of the 48 states, with Alaska, Hawaii and Puerto Rico moved under it, as atlases do.
// project() gives x and y on a sheet that is 1000 wide and 620 high; unproject() goes back.
const RAD = Math.PI / 180;

// An equal-area cone that touches the globe at two parallels, turned to one meridian.
function albers(p1, p2, lon0, lat0, scale, cx, cy) {
  const n = (Math.sin(p1 * RAD) + Math.sin(p2 * RAD)) / 2, c = Math.cos(p1 * RAD) ** 2 + 2 * n * Math.sin(p1 * RAD);
  const rho = (lat) => Math.sqrt(c - 2 * n * Math.sin(lat * RAD)) / n, r0 = rho(lat0);
  return {
    to(lon, lat) {
      const r = rho(lat), t = n * (lon - lon0) * RAD;
      return [cx + scale * r * Math.sin(t), cy - scale * (r0 - r * Math.cos(t))];
    },
    from(x, y) {
      const dx = (x - cx) / scale, dy = r0 + (y - cy) / scale, r = Math.hypot(dx, dy);
      return [lon0 + Math.atan2(dx, dy) / n / RAD, Math.asin((c - (r * n) ** 2) / (2 * n)) / RAD];
    },
  };
}

const PARTS = [
  // Which places it takes, its map, and its box on the sheet.
  { name: "Alaska", has: (x, y) => y > 50.5 && x < -129, map: albers(55, 65, -152, 62, 430, 122, 505), box: [0, 415, 262, 620] },
  { name: "Hawaii", has: (x, y) => x < -150 && y < 30, map: albers(8, 18, -157.5, 20.6, 1230, 338, 566), box: [262, 500, 430, 620] },
  { name: "Puerto Rico", has: (x, y) => x > -68.5 && y < 20, map: albers(8, 18, -66.4, 18.2, 1230, 905, 592), box: [850, 555, 960, 620] },
  { name: "", has: () => true, map: albers(29.5, 45.5, -96, 38, 1230, 498, 292), box: [0, 0, 1000, 620] },
];

export const SHEET = [1000, 620];
export const project = (lon, lat) => PARTS.find((p) => p.has(lon, lat)).map.to(lon, lat);
/** Longitude and latitude, or null beside the sheet. */
export const unproject = (x, y) => PARTS.find(({ box: [a, b, c, d] }) => x >= a && x < c && y >= b && y < d)?.map.from(x, y) ?? null;
