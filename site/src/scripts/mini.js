// On a phone the radio's screen comes along at the top once the radio itself is out of sight.
export function small() {
  const mini = document.querySelector(".mini");
  new IntersectionObserver(([e]) => mini.classList.toggle("on", !e.isIntersecting && e.boundingClientRect.top < 0), { rootMargin: "-90px 0px 0px 0px" })
    .observe(document.querySelector("#stage .lens"));
}
