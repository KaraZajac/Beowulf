// What every page has: light or dark, and the menu on small screens.
const root = document.documentElement;

document.getElementById("theme").addEventListener("click", () => {
  const dark = root.dataset.theme ? root.dataset.theme === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
  root.dataset.theme = dark ? "light" : "dark";
  try {
    localStorage.setItem("beowulf-theme", root.dataset.theme);
  } catch {}
});

// The radio's own screens, in the language of the page as far as the radio speaks it.
if (root.lang === "es") for (const i of document.querySelectorAll("img[data-es]")) i.src = i.dataset.es;

const menu = document.getElementById("menu"), button = document.getElementById("menu-button");
const open = (on) => {
  menu.classList.toggle("open", on);
  button.setAttribute("aria-expanded", String(on));
};
button.addEventListener("click", () => open(!menu.classList.contains("open")));
menu.addEventListener("click", (e) => e.target.closest("a") && open(false));
addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !menu.classList.contains("open")) return;
  e.stopImmediatePropagation(); // Escape is the radio's red key, too.
  open(false);
  button.focus();
}, true);

// The names of radios stay in one piece: a line may end at their hyphen otherwise. Not in the buttons of the chart, where every span is a button.
const NAME = /\b(?:UV-5RM?|UV-K5|UV-PRO|TH-D75A|ID-52A|D-STAR|5RHNRFB?-YP07)\b/g;
const texts = document.createTreeWalker(document.getElementById("main"), NodeFilter.SHOW_TEXT, (n) => (n.data.match(NAME) && !n.parentElement.closest("script,.nb,.pick") ? 1 : 3));
const found = [];
while (texts.nextNode()) found.push(texts.currentNode);
for (const n of found) {
  const parts = [];
  let last = 0;
  for (const m of n.data.matchAll(NAME)) {
    const span = document.createElement("span");
    span.className = "nb";
    span.textContent = m[0];
    parts.push(n.data.slice(last, m.index), span);
    last = m.index + m[0].length;
  }
  n.replaceWith(...parts, n.data.slice(last));
}
