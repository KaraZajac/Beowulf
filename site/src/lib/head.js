// The one script that runs inside the page, before the first paint, and the policy that lets nothing else do so.
// Besides the theme it does one more thing. On a slow line the ZIP code may be typed and sent off before the page's scripts are there. Then the browser would send it to the server,
// although it says beside the field that it stays here. So no form ever leaves the page, and what's typed shows in the boxes at once.
import { createHash } from "node:crypto";

// The reader's theme, if they chose one, that scripts run at all, and the field for the ZIP code.
export const PREPAINT = `(function () {
  var d = document.documentElement;
  d.classList.add("js");
  try { var t = localStorage.getItem("beowulf-theme"); if (t === "light" || t === "dark") d.dataset.theme = t; } catch (e) {}
  addEventListener("submit", function (e) { e.preventDefault(); });
  addEventListener("input", function (e) {
    var b = e.target.parentNode;
    if (b && b.className === "boxes") b.querySelectorAll("i").forEach(function (x, i) { x.textContent = e.target.value.charAt(i); });
  });
})();`;

export const CSP = [
  "default-src 'self'",
  // The radio is WebAssembly: that needs a word of its own, and allows nothing else.
  `script-src 'self' 'wasm-unsafe-eval' 'sha256-${createHash("sha256").update(PREPAINT).digest("base64")}'`,
  "style-src 'self' 'unsafe-inline'", // the bars of the chart set their length in style=""
  "img-src 'self' data:",
  "object-src 'none'",
  "base-uri 'none'",
  "form-action 'self'",
].join("; ");
