// The buttons that let the radio act something out: every [data-example] on a page.

/** Brings them to life. `zip` says where the radio is set up if it wasn't yet, and `ready` is waited for first. What comes back plays the example of a button. */
export function plays(radio, { zip = () => 60601, ready = () => {} } = {}) {
  const all = [...document.querySelectorAll("[data-example]")];
  let turn = 0;
  return async (button) => {
    const mine = ++turn, name = button.dataset.example;
    all.forEach((b) => b.classList.remove("on"));
    button.classList.add("on");
    if (name === "learn") radio.wake(); // it has a sound of its own, and that has to begin with the click
    await ready();
    if (name === "exam") await radio.questions;
    // Another one was chosen while this one waited, or its end is no longer this one's business.
    if (mine === turn) await radio.play(name, zip());
    if (mine === turn) button.classList.remove("on");
  };
}
