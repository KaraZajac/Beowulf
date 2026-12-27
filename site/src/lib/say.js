// say() while the site is built: English, with the values filled in. In the browser it's src/scripts/say.js, which also knows the other languages.
export const say = (text, values = {}) => text.split("##")[0].replace(/\{(\w+)\}/g, (_, k) => (typeof values[k] === "number" ? values[k].toLocaleString("en-US") : values[k]));
