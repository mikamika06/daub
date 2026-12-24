import { Canvas, render } from "./raster.js";
import { loadCalls, reduced } from "./replay.js";

const ease = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
const mix = (a, b, t) => a + (b - a) * t;

export async function mountStory() {
  const sec = document.querySelector("[data-story]");
  if (!sec) return;
  const calls = await loadCalls();
  const steps = [...sec.querySelectorAll(".step")];
  const stack = sec.querySelector(".stack");
  const cap = sec.querySelector("[data-story-cap]");
  const layers = steps.map((s, i) => {
    const from = +s.dataset.from, to = +s.dataset.to;
    const el = document.createElement("div");
    el.className = "layer";
    el.innerHTML = `<canvas width="640" height="400"></canvas><i class="edge"></i><span class="tag">${from === to ? "call " + from : "calls " + from + "–" + to}</span>`;
    stack.appendChild(el);
    const cv = el.querySelector("canvas");
    const ctx = cv.getContext("2d");
    return { el, from, to, ctx, img: ctx.createImageData(640, 400), drawn: -1, i };
  });
  stack.querySelector(".stack-poster")?.remove();
  sec.classList.add("live");
  const paint = (L, upto) => {
    if (L.drawn === upto) return;
    L.drawn = upto;
    const c = new Canvas(640, 400);
    for (let k = L.from; k <= upto; k++) render(c, calls[k - 1], 1);
    new Uint32Array(L.img.data.buffer).set(c.px);
    L.ctx.putImageData(L.img, 0, 0);
  };
  const n = layers.length;
  let pending = false;
  const update = () => {
    pending = false;
    const vh = innerHeight;
    const mid = vh * 0.55;
    let active = 0, within = 0;
    steps.forEach((s, i) => {
      const r = s.getBoundingClientRect();
      if (r.top <= mid) {
        active = i;
        within = Math.min(Math.max((mid - r.top) / (r.height * 0.7), 0), 1);
      }
    });
    const first = steps[0].getBoundingClientRect();
    const last = steps[n - 1].getBoundingClientRect();
    const total = Math.min(Math.max((mid - first.top) / (last.bottom - first.top), 0), 1);
    const collapse = ease((total - 0.84) / 0.13);
    const E = 1 - collapse;
    layers.forEach((L, i) => {
      if (i < active) paint(L, L.to);
      else if (i === active) paint(L, Math.max(L.from, Math.min(L.to, L.from + Math.floor(within * (L.to - L.from + 1)))));
      else paint(L, L.from - 1);
      const gap = innerWidth < 980 ? 30 : 62;
      const z = (i - (n - 1) / 2) * gap * E + (i === active ? gap * 0.42 * E : 0);
      L.el.style.transform = `translateZ(${z.toFixed(1)}px)`;
      L.el.classList.toggle("on", i === active && E > 0.2);
      L.el.style.opacity = i > active ? String(mix(0.5, 1, collapse)) : "1";
    });
    const rx = mix(0, 56, E), rz = mix(0, -30 + total * 14, E);
    stack.style.setProperty("--e", E.toFixed(3));
    stack.style.transform = `rotateX(${rx.toFixed(2)}deg) rotateZ(${rz.toFixed(2)}deg) scale(${mix(1, 0.8, E).toFixed(3)})`;
    const L = layers[active];
    const shown = Math.max(L.from, Math.min(L.to, L.drawn));
    if (cap) cap.innerHTML = `call ${shown} of 89 <code>${calls[shown - 1].tool}</code>`;
    steps.forEach((s, i) => s.classList.toggle("on", i === active));
  };
  const req = () => {
    if (!pending) {
      pending = true;
      requestAnimationFrame(update);
    }
  };
  if (reduced) {
    layers.forEach((L) => paint(L, L.to));
  }
  let on = false;
  new IntersectionObserver((es) => {
    on = es[0].isIntersecting;
    if (on) req();
  }, { rootMargin: "200px" }).observe(sec);
  addEventListener("scroll", () => on && req(), { passive: true });
  addEventListener("resize", req);
}
