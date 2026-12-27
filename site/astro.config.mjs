// @ts-check
import sitemap from "@astrojs/sitemap";
import { defineConfig } from "astro/config";
import path from "node:path";
import made from "./src/radio/made.json" with { type: "json" };

// The player and the chart are plain scripts in ../page, which that page loads as they are. Here they become modules: they get say() from the site,
// give away what the site uses, and Beowulf's two numbers in the chart come from the lists.
const page = path.join(import.meta.dirname, "../page/");
const GIVES = { "player.js": "mountRadio,EXAMPLES,press,sleep", "beside.js": "RADIOS,FEATURES,besideTable,besideBars,besidePick,besideTips,besideChoice" };
const fromPage = {
  name: "beowulf-page",
  enforce: /** @type {const} */ ("pre"),
  transform(/** @type {string} */ code, /** @type {string} */ id, /** @type {{ssr?: boolean}=} */ options) {
    const name = id.split("?")[0].replace(page, "");
    if (!id.startsWith(page) || !(name in GIVES)) return;
    for (const [mark, n] of [["/*REPEATERS*/0", made.lists.repeaters], ["/*AIRPORTS*/0", made.lists.airports]]) code = code.replace(mark, String(n));
    const say = path.join(import.meta.dirname, options?.ssr ? "src/lib/say.js" : "src/scripts/say.js");
    return { code: `import { say } from ${JSON.stringify(say)};\n${code}\nexport { ${GIVES[name]} };\n`, map: null };
  },
};

// A static site. The server builds it from main; see ../docs/deploy.md.
export default defineConfig({
  site: process.env.PAGES_SITE || "https://beowulf.karazajac.io",
  trailingSlash: "ignore",
  integrations: [sitemap({ filter: (address) => !address.endsWith("/404/") })],
  build: { format: "directory" },
  scopedStyleStrategy: "class",
  // Otherwise words at the end of a line stick to the link or key in the next one.
  compressHTML: false,
  vite: {
    plugins: [fromPage],
    assetsInclude: ["**/*.wasm", "**/*.pack", "**/*.lang"],
    server: { fs: { allow: [".."] } },
    // Never put a small script or file inside the page: the policy in src/lib/head.js would block it.
    build: { assetsInlineLimit: 0 },
  },
});
