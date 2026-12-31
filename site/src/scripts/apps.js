// The page of the apps: the radio beside them opens each one.
import { EXAMPLES } from "../radio/player.js";
import { start } from "./radio.js";
import { small } from "./mini.js";
import { plays } from "./play.js";

// It begins with what the page is about: the orange key, and there they are.
EXAMPLES.apps = ["", () => [["vfo"]]];

const radio = await start(), play = plays(radio);
small();
document.querySelectorAll("[data-example]").forEach((b) => b.addEventListener("click", () => play(b)));
radio.play("apps");
