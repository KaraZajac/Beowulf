// Makes public/og.png, the picture that links to the site show: 1200 by 630, the drawn radio with a real screen on it.
//   PLAYWRIGHT=/folder/with/node_modules/ node scripts/og.mjs
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
const { chromium } = createRequire(process.env.PLAYWRIGHT || import.meta.url)("playwright-core");
const at = (f) => path.join(import.meta.dirname, "..", f), data = (f, type) => `data:${type};base64,${fs.readFileSync(at(f)).toString("base64")}`;

const html = `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:"Jersey 20";src:url(${data("node_modules/@fontsource/jersey-20/files/jersey-20-latin-400-normal.woff2", "font/woff2")})}
@font-face{font-family:"Red Hat Display";font-weight:300 900;src:url(${data("node_modules/@fontsource-variable/red-hat-display/files/red-hat-display-latin-wght-normal.woff2", "font/woff2")})}
@font-face{font-family:"Red Hat Text";font-weight:300 700;src:url(${data("node_modules/@fontsource-variable/red-hat-text/files/red-hat-text-latin-wght-normal.woff2", "font/woff2")})}
${fs.readFileSync(at("src/radio/radio.css"), "utf8")}
*{box-sizing:border-box}
body{margin:0;width:1200px;height:630px;overflow:hidden;background:#cba6f7;color:#1b1426;--shade:#ad86dd;font-family:"Red Hat Text"}
.text{position:absolute;left:72px;top:50%;transform:translateY(-54%);width:620px}
b.big{display:block;font:400 184px/.78 "Jersey 20";margin-left:-5px}
p{font:800 47px/1.1 "Red Hat Display";letter-spacing:-.022em;margin:44px 0 0}
.at{position:absolute;right:74px;top:34px}
.radio{--u:1.02px!important}
canvas{background:url(${data("public/screens/en/where.png", "image/png")}) center/100% 100%!important;image-rendering:auto}
</style><div class="text"><b class="big">Beowulf</b><p>gives your $40 radio<br>the brains of a $500 one.</p></div><div class="at">${fs.readFileSync(at("src/radio/radio.html"), "utf8")}</div>`;

const browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
await page.setContent(html);
await page.evaluate(() => document.fonts.ready);
await page.waitForTimeout(200);
await page.screenshot({ path: at("public/og.png") });
await browser.close();
console.log("public/og.png", fs.statSync(at("public/og.png")).size, "bytes");
