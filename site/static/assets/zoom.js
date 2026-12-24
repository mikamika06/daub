const ease = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));

export function mountZoom() {
  const sec = document.querySelector("[data-zoom]");
  if (!sec) return;
  const box = sec.querySelector(".zoom-box");
  const read = sec.querySelector(".zoom-read");
  const src = box.querySelector("img");
  const cv = document.createElement("canvas");
  cv.setAttribute("aria-hidden", "true");
  const ctx = cv.getContext("2d", { alpha: false });
  const fx = +sec.dataset.fx + 0.5, fy = +sec.dataset.fy + 0.5, max = +sec.dataset.max;
  let W = 0, H = 0, dpr = 1, pending = false, on = false, last = "";
  const size = () => {
    dpr = Math.min(devicePixelRatio || 1, 2);
    W = Math.round(box.clientWidth * dpr);
    H = Math.round(box.clientHeight * dpr);
    cv.width = W;
    cv.height = H;
    last = "";
  };
  const draw = () => {
    pending = false;
    const r = sec.getBoundingClientRect();
    const span = Math.max(r.height - innerHeight, 1);
    const p = ease(Math.min(Math.max((-r.top + 40) / span, 0), 1));
    const s0 = Math.min(dpr, W / 640, H / 400), s1 = max * dpr;
    const s = s0 * Math.pow(s1 / s0, p);
    const key = W + "x" + H + ":" + s.toFixed(4);
    if (key === last) return;
    last = key;
    const q = Math.min(1, p * 1.6);
    const cx = 320 + (fx - 320) * q, cy = 200 + (fy - 200) * q;
    let ox = W / 2 - cx * s, oy = H / 2 - cy * s;
    ox = 640 * s <= W ? (W - 640 * s) / 2 : Math.min(0, Math.max(W - 640 * s, ox));
    oy = 400 * s <= H ? (H - 400 * s) / 2 : Math.min(0, Math.max(H - 400 * s, oy));
    ox = Math.round(ox);
    oy = Math.round(oy);
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = "#808080";
    ctx.fillRect(0, 0, W, H);
    ctx.drawImage(src, ox, oy, 640 * s, 400 * s);
    const zp = s / dpr;
    if (zp >= 4) {
      ctx.fillStyle = `rgba(128,128,128,${Math.min(1, (zp - 4) / 1.5)})`;
      const x0 = Math.max(0, Math.floor(-ox / s)), x1 = Math.min(640, Math.ceil((W - ox) / s));
      const y0 = Math.max(0, Math.floor(-oy / s)), y1 = Math.min(400, Math.ceil((H - oy) / s));
      for (let x = x0; x <= x1; x++) ctx.fillRect(Math.round(ox + x * s), 0, 1, H);
      for (let y = y0; y <= y1; y++) ctx.fillRect(0, Math.round(oy + y * s), W, 1);
    }
    if (read) read.textContent = `${Math.round(zp * 100)}%`;
  };
  const req = () => {
    if (!pending) {
      pending = true;
      requestAnimationFrame(draw);
    }
  };
  const start = () => {
    box.appendChild(cv);
    src.style.visibility = "hidden";
    size();
    draw();
    new IntersectionObserver((es) => {
      on = es[0].isIntersecting;
      if (on) req();
    }, { rootMargin: "100px" }).observe(sec);
    addEventListener("scroll", () => on && req(), { passive: true });
    new ResizeObserver(() => {
      size();
      req();
    }).observe(box);
  };
  if (src.complete && src.naturalWidth) start();
  else src.addEventListener("load", start, { once: true });
}
