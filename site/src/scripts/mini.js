// On a phone the radio's screen comes along at the top once the radio itself has gone past it. Seen from here the page has no lower edge: so it makes no difference whether somebody
// has scrolled past the radio or jumped.
export function small() {
  const mini = document.querySelector(".mini");
  new IntersectionObserver((all) => mini.classList.toggle("on", !all.at(-1).isIntersecting), { rootMargin: "-90px 0px 1000000px 0px" })
    .observe(document.querySelector("#stage .lens"));
}
