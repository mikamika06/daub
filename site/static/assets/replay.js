import { Canvas, render, duration, TOOL, SAID } from "./raster.js";

let callsPromise;
export function loadCalls() {
  callsPromise ??= fetch("/daub/assets/starry-night.json").then((r) => r.json());
  return callsPromise;
}

export const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

const TOOLS = ["pencil", "brush", "rect", "polygon", "ellipse"];
const STATUS = ["connected", "new", "stroke", "rect", "polygon", "ellipse"];
const STATUS_OF = { new_canvas: "new", draw_polyline: "stroke", draw_rect: "rect", draw_polygon: "polygon", draw_ellipse: "ellipse" };

export function describe(a) {
  const args = Object.entries(a)
    .filter(([k]) => k !== "tool")
    .map(([k, v]) => `"${k}": ${JSON.stringify(v).replace(/,/g, ", ")}`)
    .join(", ");
  return `{"tool": "${a.tool}", ${args}}`;
}

export class Replay {
  constructor(el, calls, opts = {}) {
    this.el = el;
    this.calls = calls;
    this.k = opts.factor ?? 3;
    this.speed = 1500;
    this.hold = opts.hold ?? 6;
    this.lead = opts.lead ?? 0.9;
    this.geom = opts.geom;
    this.canvas = el.querySelector(".win-canvas");
    this.ctx = this.canvas.getContext("2d");
    this.img = this.ctx.createImageData(640, 400);
    this.view = new Uint32Array(this.img.data.buffer);
    this.base = new Canvas(640, 400);
    this.work = new Canvas(640, 400);
    this.tools = el.querySelector(".win-tools");
    this.status = el.querySelector(".win-status");
    this.agent = el.querySelector(".agent");
    this.frame = el.querySelector(".win-frame");
    this.count = el.querySelector("[data-call]");
    this.name = el.querySelector("[data-tool]");
    this.json = opts.json;
    this.again = el.querySelector("[data-again]");
    const g = el.closest("section")?.querySelector(".glow canvas");
    if (g && matchMedia("(min-width: 981px)").matches) {
      this.glow = g.getContext("2d");
      const shot = el.querySelector(".win-shot");
      const first = () => {
        const q = shot.naturalWidth / this.geom.w, G = this.geom;
        this.glow.drawImage(shot, G.cx * q, G.cy * q, 640 * q, 400 * q, 0, 0, 16, 10);
      };
      if (shot.complete) first();
      else shot.addEventListener("load", first, { once: true });
      this.glowAt = 0;
    }
    this.starts = [];
    let t = 0;
    for (const a of calls) {
      this.starts.push(t);
      t += duration(a, this.speed) / this.k;
    }
    this.total = t;
    this.visible = false;
    this.raf = 0;
    this.scale = 1;
    new ResizeObserver(() => (this.scale = this.frame.clientWidth / this.geom.w)).observe(this.frame);
    new IntersectionObserver((es) => {
      this.visible = es[0].isIntersecting;
      this.kick();
    }, { rootMargin: "80px" }).observe(el);
    document.addEventListener("visibilitychange", () => this.kick());
    this.again?.addEventListener("click", () => this.restart());
    this.restart(this.lead);
  }
  restart(lead = 0.35) {
    this.clock = -lead;
    this.done = -1;
    this.last = null;
    this.shown = -2;
    this.agentAt = null;
    this.el.classList.remove("finished");
    if (this.again) this.again.hidden = true;
    this.kick();
  }
  kick() {
    const run = this.visible && !document.hidden;
    if (run && !this.raf) {
      this.prev = performance.now();
      this.raf = requestAnimationFrame((n) => this.tick(n));
    } else if (!run && this.raf) {
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
  }
  tick(now) {
    this.raf = 0;
    const dt = Math.min((now - this.prev) / 1000, 0.1);
    this.prev = now;
    this.clock += dt;
    this.step();
    if (this.clock > this.total + this.hold && !reduced) this.restart(0.2);
    if (this.visible && !document.hidden && !(reduced && this.clock > this.total + 2)) this.raf = requestAnimationFrame((n) => this.tick(n));
  }
  step() {
    const c = this.clock;
    if (c < 0) return;
    if (!this.el.classList.contains("live")) this.el.classList.add("live");
    const n = this.calls.length;
    let i = this.done + 1;
    while (i < n && c >= this.starts[i] + duration(this.calls[i], this.speed) / this.k) {
      const end = render(this.base, this.calls[i], 1);
      if (end) this.agentAt = [end, this.starts[i] + duration(this.calls[i], this.speed) / this.k];
      this.done = i;
      i++;
    }
    const cur = i < n ? i : -1;
    this.work.px.set(this.base.px);
    let tip = null;
    if (cur >= 0) {
      const a = this.calls[cur];
      const t = Math.fround((c - this.starts[cur]) / (duration(a, this.speed) / this.k));
      tip = render(this.work, a, t);
      if (tip) this.agentAt = [tip, c];
    }
    this.view.set(this.work.px);
    this.ctx.putImageData(this.img, 0, 0);
    if (this.glow && Math.abs(c - this.glowAt) > 0.25) {
      this.glowAt = c;
      this.glow.drawImage(this.canvas, 0, 0, 640, 400, 0, 0, 16, 10);
    }
    const show = cur >= 0 ? cur : n - 1;
    const tool = TOOL[this.calls[show].tool]?.(this.calls[show]) ?? "pencil";
    this.sprite(this.tools, TOOLS.indexOf(tool), "tools");
    this.sprite(this.status, this.done >= 0 ? STATUS.indexOf(STATUS_OF[this.calls[this.done].tool]) : 0, "status");
    if (this.agent) {
      const on = this.agentAt && c - this.agentAt[1] < 1.8;
      this.agent.classList.toggle("on", !!on);
      if (this.agentAt) {
        const g = this.geom, s = this.scale;
        const x = (g.cx + this.agentAt[0][0] + 0.5) * s, y = (g.cy + this.agentAt[0][1] + 0.5) * s;
        this.agent.style.transform = `translate(${x}px,${y}px) scale(${s})`;
      }
    }
    if (show !== this.shown) {
      this.shown = show;
      if (this.count) this.count.textContent = show + 1;
      if (this.name) this.name.textContent = this.calls[show].tool;
      if (this.json) this.json.innerHTML = `<b>${show + 1}</b> ${describe(this.calls[show]).replace(/</g, "&lt;")}`;
    }
    if (cur < 0 && !this.el.classList.contains("finished")) {
      this.el.classList.add("finished");
      if (this.again) this.again.hidden = false;
    }
  }
  sprite(el, idx, kind) {
    if (!el || el.dataset.i == idx) return;
    el.dataset.i = idx;
    const g = this.geom;
    if (kind === "tools") el.style.backgroundPosition = `${(idx * g.tw * 100) / (g.sw - g.tw)}% 0%`;
    else el.style.backgroundPosition = `0% ${((g.th + idx * g.sh) * 100) / (g.sheetH - g.sh)}%`;
  }
}

export const MAC = { w: 724, h: 560, cx: 64, cy: 59, tw: 52, th: 195, sw: 316, sh: 17, sheetH: 297 };
export const LINUX = { w: 724, h: 528, cx: 64, cy: 27, tw: 52, th: 195, sw: 316, sh: 17, sheetH: 297 };

export async function mountAll() {
  const els = document.querySelectorAll("[data-replay]");
  if (!els.length) return;
  const calls = await loadCalls();
  els.forEach((el) => {
    const geom = el.dataset.replay === "linux" ? LINUX : MAC;
    const json = el.dataset.json ? document.getElementById(el.dataset.json) : null;
    const go = () => new Replay(el, calls, { geom, json, lead: reduced ? 0 : 0.9 });
    const btn = el.querySelector("[data-again]");
    if (reduced && btn) {
      btn.hidden = false;
      btn.textContent = "Play the replay";
      btn.addEventListener("click", () => {
        btn.textContent = "Paint it again";
        go();
      }, { once: true });
    } else go();
  });
}
