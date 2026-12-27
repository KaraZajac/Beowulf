// The one script that runs inside the page, before the first paint, and the policy that lets nothing else do so.
import { createHash } from "node:crypto";

// The reader's theme, if they chose one, and that scripts run at all.
export const PREPAINT = `(function () {
  var d = document.documentElement;
  d.classList.add("js");
  try { var t = localStorage.getItem("beowulf-theme"); if (t === "light" || t === "dark") d.dataset.theme = t; } catch (e) {}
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
