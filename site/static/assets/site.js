const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
const fine = matchMedia("(hover: hover) and (pointer: fine)").matches;
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

const top = $(".top");
if (top) {
  const set = () => top.classList.toggle("scrolled", scrollY > 8);
  addEventListener("scroll", set, { passive: true });
  set();
}

const once = (els, fn, margin = "0px 0px -12% 0px") => {
  if (!els.length) return;
  const io = new IntersectionObserver((es) => {
    es.forEach((e) => {
      if (e.isIntersecting) {
        io.unobserve(e.target);
        fn(e.target);
      }
    });
  }, { rootMargin: margin });
  els.forEach((el) => io.observe(el));
};

once($$(".rv"), (el) => el.classList.add("in"));
once($$(".bars"), (el) => el.classList.add("in"));

const os = (navigator.userAgentData?.platform || navigator.platform || "").toLowerCase();
const mine = /mac/.test(os) ? "macos" : /linux|x11/.test(os) && !/android/.test(navigator.userAgent.toLowerCase()) ? "linux" : /win/.test(os) ? "windows" : "";
if (mine) $$(`.dl a[href*="daub-${mine}"]`).forEach((a) => a.classList.add("mine"));

$$(".faq details").forEach((d) => {
  const s = $("summary", d), a = $(".ans", d);
  s.addEventListener("click", (e) => {
    if (reduced) return;
    e.preventDefault();
    if (d.dataset.busy) return;
    d.dataset.busy = 1;
    const open = !d.open;
    if (open) d.open = true;
    const h = a.scrollHeight;
    a.style.height = open ? "0px" : h + "px";
    requestAnimationFrame(() => {
      a.style.height = open ? h + "px" : "0px";
    });
    a.addEventListener("transitionend", function end() {
      a.removeEventListener("transitionend", end);
      if (!open) d.open = false;
      a.style.height = "";
      delete d.dataset.busy;
    });
  });
});

$$("[data-copy]").forEach((b) => {
  b.addEventListener("click", async () => {
    const text = $(b.dataset.copy).textContent;
    try {
      await navigator.clipboard.writeText(text);
      b.textContent = "Copied";
    } catch {
      b.textContent = "Select and copy";
    }
    setTimeout(() => (b.textContent = "Copy"), 1600);
  });
});

if (fine && !reduced) {
  $$(".stage").forEach((st) => {
    const tilt = $(".win-tilt", st);
    if (!tilt) return;
    const area = st.closest("section") || st;
    let raf = 0, x = 0, y = 0;
    area.addEventListener("pointermove", (e) => {
      const r = area.getBoundingClientRect();
      x = (e.clientX - r.left) / r.width - 0.5;
      y = (e.clientY - r.top) / r.height - 0.5;
      if (!raf) raf = requestAnimationFrame(() => {
        raf = 0;
        tilt.style.setProperty("--ry", `${(-12 + x * 5).toFixed(2)}deg`);
        tilt.style.setProperty("--rx", `${(4.5 - y * 4).toFixed(2)}deg`);
      });
    });
    area.addEventListener("pointerleave", () => {
      tilt.style.removeProperty("--ry");
      tilt.style.removeProperty("--rx");
    });
  });
}

const box = $(".toolbox");
if (box) {
  const hint = $(".hint");
  const show = (b) => {
    hint.innerHTML = `<span>${b.dataset.name}</span>${b.dataset.hint}`;
  };
  $$("button", box).forEach((b, i) => {
    b.style.backgroundPosition = `${(i % 2) * -50}px ${Math.floor(i / 2) * -50}px`;
    b.addEventListener("pointerenter", () => show(b));
    b.addEventListener("focus", () => show(b));
    b.addEventListener("click", () => {
      $$("button", box).forEach((o) => o.classList.toggle("on", o === b));
      show(b);
    });
  });
}

const pal = $(".pal");
if (pal) {
  const p = $(".cur .p"), s = $(".cur .s"), note = $(".pal-note");
  const say = (which, b) => {
    note.textContent = `${which}: ${b.dataset.c}`;
  };
  $$("button", pal).forEach((b, i) => {
    b.style.setProperty("--i", i);
    b.addEventListener("click", () => {
      p.style.backgroundColor = b.dataset.c;
      say("Primary colour", b);
    });
    b.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      s.style.backgroundColor = b.dataset.c;
      say("Secondary colour", b);
    });
  });
  if (!reduced) once([pal], (el) => el.classList.add("wave"));
}

const tl = $("[data-tools]");
if (tl) {
  const items = $$("li[data-n]", tl).sort((a, b) => +a.dataset.o - +b.dataset.o);
  const cursor = $(".agent", tl.parentElement);
  const wrap = tl.parentElement;
  const go = () => {
    if (reduced || !cursor) {
      items.forEach((li) => li.classList.add("used"));
      return;
    }
    cursor.classList.add("on");
    let k = 0;
    const next = () => {
      if (k >= items.length) {
        setTimeout(() => cursor.classList.remove("on"), 1800);
        return;
      }
      const li = items[k++];
      const r = li.getBoundingClientRect(), w = wrap.getBoundingClientRect();
      cursor.style.transition = "transform .9s cubic-bezier(.22,.8,.24,1), opacity .5s";
      cursor.style.transform = `translate(${r.left - w.left + 60}px,${r.top - w.top + r.height / 2}px)`;
      setTimeout(() => {
        li.classList.add("used");
        setTimeout(next, 420);
      }, 900);
    };
    next();
  };
  once([tl], go, "0px 0px -25% 0px");
}

const want = (sel) => document.querySelector(sel);
if (want("[data-replay]")) import("./replay.js").then((m) => m.mountAll());
if (want("[data-story]")) import("./story.js").then((m) => m.mountStory());
if (want("[data-zoom]")) import("./zoom.js").then((m) => m.mountZoom());
