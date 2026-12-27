// Numbers the pages name. They come from the lists in the radio, not from anybody's memory.
import made from "../radio/made.json";

export { made };
export const lists = made.lists;
export const many = (n) => n.toLocaleString("en-US");
export const megabytes = (lists.bytes / 1024 / 1024).toFixed(1); // 0.6
export const day = (iso) => new Date(iso + "T12:00:00Z").toLocaleDateString("en-US", { year: "numeric", month: "long", day: "numeric", timeZone: "UTC" });
export const SOURCE = "https://github.com/KaraZajac/Beowulf";
export const RELEASE = `${SOURCE}/releases/latest`;
