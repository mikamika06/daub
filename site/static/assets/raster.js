const f32 = Math.fround;
const rnd = (v) => (v < 0 ? -Math.round(-v) : Math.round(v));
const idiv = (a, b) => Math.trunc(a / b);

export function hex(s) {
  const n = parseInt(s.slice(1), 16);
  return (0xff000000 | ((n & 0xff) << 16) | (n & 0xff00) | ((n >> 16) & 0xff)) >>> 0;
}

function bresenham(ax, ay, bx, by, f) {
  let x0 = ax, y0 = ay;
  const dx = Math.abs(bx - x0), sx = x0 < bx ? 1 : -1;
  const dy = -Math.abs(by - y0), sy = y0 < by ? 1 : -1;
  let err = dx + dy;
  for (;;) {
    f(x0, y0);
    if (x0 === bx && y0 === by) break;
    const e2 = 2 * err;
    if (e2 >= dy) { err += dy; x0 += sx; }
    if (e2 <= dx) { err += dx; y0 += sy; }
  }
}

const discs = new Map();
function disc(d) {
  d = Math.max(d, 1);
  if (discs.has(d)) return discs.get(d);
  const r = d / 2, s = -idiv(d, 2), v = [];
  for (let y = 0; y < d; y++) {
    for (let x = 0; x < d; x++) {
      const fx = x + 0.5 - r, fy = y + 0.5 - r;
      if (fx * fx + fy * fy <= r * r + 0.3) v.push(x + s, y + s);
    }
  }
  discs.set(d, v);
  return v;
}

export class Canvas {
  constructor(w, h) {
    this.w = w;
    this.h = h;
    this.px = new Uint32Array(w * h);
  }
  put(x, y, c) {
    if (x >= 0 && y >= 0 && x < this.w && y < this.h) this.px[y * this.w + x] = c;
  }
  span(y, a, b, c) {
    if (y < 0 || y >= this.h) return;
    a = Math.max(a, 0);
    b = Math.min(b, this.w - 1);
    if (a > b) return;
    this.px.fill(c, y * this.w + a, y * this.w + b + 1);
  }
  rows(rows, c) {
    for (const [y, a, b] of rows) this.span(y, a, b, c);
  }
  stamp(x, y, st, c) {
    for (let i = 0; i < st.length; i += 2) this.put(x + st[i], y + st[i + 1], c);
  }
  line(a, b, w, c) {
    if (w <= 1) {
      bresenham(a[0], a[1], b[0], b[1], (x, y) => this.put(x, y, c));
      return;
    }
    const st = disc(w);
    bresenham(a[0], a[1], b[0], b[1], (x, y) => this.stamp(x, y, st, c));
  }
  path(pts, w, c) {
    if (!pts.length) return;
    if (pts.length === 1) {
      this.stamp(pts[0][0], pts[0][1], disc(w), c);
      return;
    }
    for (let i = 0; i + 1 < pts.length; i++) this.line(pts[i], pts[i + 1], w, c);
  }
}

function ellipseOutline(x0, y0, x1, y1, plot) {
  let a = Math.abs(x1 - x0);
  const b = Math.abs(y1 - y0);
  let b1 = b & 1;
  let dx = 4 * (1 - a) * b * b;
  let dy = 4 * (b1 + 1) * a * a;
  let err = dx + dy + b1 * a * a;
  if (x0 > x1) { x0 = x1; x1 += a; }
  if (y0 > y1) y0 = y1;
  y0 += Math.floor((b + 1) / 2);
  y1 = y0 - b1;
  a *= 8 * a;
  b1 = 8 * b * b;
  for (;;) {
    plot(x1, y0); plot(x0, y0); plot(x0, y1); plot(x1, y1);
    const e2 = 2 * err;
    if (e2 <= dy) { y0++; y1--; dy += a; err += dy; }
    if (e2 >= dx || 2 * err > dy) { x0++; x1--; dx += b1; err += dx; }
    if (x0 > x1) break;
  }
  while (y0 - y1 <= b) {
    plot(x0 - 1, y0); plot(x1 + 1, y0); y0++;
    plot(x0 - 1, y1); plot(x1 + 1, y1); y1--;
  }
}

const empty = (r) => r[2] <= r[0] || r[3] <= r[1];

function rectRows(r) {
  if (empty(r)) return [];
  const out = [];
  for (let y = r[1]; y < r[3]; y++) out.push([y, r[0], r[2] - 1]);
  return out;
}

function ellipseRows(r) {
  if (empty(r)) return [];
  const w = r[2] - r[0], h = r[3] - r[1];
  if (w <= 2 || h <= 2) return rectRows(r);
  const lo = new Array(h).fill(Infinity), hi = new Array(h).fill(-Infinity);
  ellipseOutline(r[0], r[1], r[2] - 1, r[3] - 1, (x, y) => {
    const i = y - r[1];
    if (i >= 0 && i < h) {
      if (x < lo[i]) lo[i] = x;
      if (x > hi[i]) hi[i] = x;
    }
  });
  const rows = [];
  for (let i = 0; i < h; i++) if (lo[i] <= hi[i]) rows.push([r[1] + i, Math.max(lo[i], r[0]), Math.min(hi[i], r[2] - 1)]);
  return rows;
}

function boundaryRows(rows) {
  const out = [];
  for (let i = 0; i < rows.length; i++) {
    const [y, a, b] = rows[i];
    const p = i > 0 && rows[i - 1][0] === y - 1 ? rows[i - 1] : null;
    const n = i + 1 < rows.length && rows[i + 1][0] === y + 1 ? rows[i + 1] : null;
    if (p && n) {
      const ia = Math.max(a + 1, p[1], n[1]);
      const ib = Math.min(b - 1, p[2], n[2]);
      if (ia > ib) out.push([y, a, b]);
      else { out.push([y, a, ia - 1]); out.push([y, ib + 1, b]); }
    } else out.push([y, a, b]);
  }
  return out;
}

function ringRows(outer, inner) {
  const out = [];
  const first = inner.length ? inner[0][0] : 0;
  for (const [y, a, b] of outer) {
    const idx = y - first;
    const ir = inner.length && idx >= 0 && idx < inner.length && inner[idx][0] === y ? inner[idx] : null;
    if (ir && ir[1] <= ir[2]) {
      if (a <= ir[1] - 1) out.push([y, a, ir[1] - 1]);
      if (ir[2] + 1 <= b) out.push([y, ir[2] + 1, b]);
    } else out.push([y, a, b]);
  }
  return out;
}

function shape(cv, kind, r, stroke, fill) {
  if (empty(r)) return;
  const rowsOf = kind === "ellipse" ? ellipseRows : rectRows;
  if (fill != null) cv.rows(rowsOf(r), fill);
  if (stroke) {
    const outer = rowsOf(r);
    cv.rows(boundaryRows(outer), stroke[0]);
    if (stroke[1] > 1) {
      const w = stroke[1];
      cv.rows(ringRows(outer, rowsOf([r[0] + w, r[1] + w, r[2] - w, r[3] - w])), stroke[0]);
    }
  }
}

function polygonRows(pts) {
  if (pts.length < 3) return [];
  let ymin = Infinity, ymax = -Infinity;
  for (const p of pts) { ymin = Math.min(ymin, p[1]); ymax = Math.max(ymax, p[1]); }
  const rows = [];
  for (let y = ymin; y <= ymax; y++) {
    const cy = y + 0.5, xs = [];
    for (let i = 0; i < pts.length; i++) {
      const j = (i + 1) % pts.length;
      const ax = pts[i][0] + 0.5, ay = pts[i][1] + 0.5, bx = pts[j][0] + 0.5, by = pts[j][1] + 0.5;
      if ((ay > cy) !== (by > cy)) xs.push(ax + ((cy - ay) * (bx - ax)) / (by - ay));
    }
    xs.sort((a, b) => a - b);
    for (let k = 0; k + 1 < xs.length; k += 2) {
      const a = Math.ceil(xs[k] - 0.5), b = Math.floor(xs[k + 1] - 0.5);
      if (a <= b) rows.push([y, a, b]);
    }
  }
  return rows;
}

function seg(a, b) {
  const dx = f32(b[0] - a[0]), dy = f32(b[1] - a[1]);
  return f32(Math.sqrt(f32(f32(dx * dx) + f32(dy * dy))));
}

function pathLen(pts) {
  let s = f32(0);
  for (let i = 0; i + 1 < pts.length; i++) s = f32(s + seg(pts[i], pts[i + 1]));
  return s;
}

function prefix(pts, t) {
  if (t >= 1 || pts.length < 2) return pts.slice();
  let left = f32(pathLen(pts) * f32(Math.max(t, 0)));
  const out = [pts[0]];
  for (let i = 0; i + 1 < pts.length; i++) {
    const a = pts[i], b = pts[i + 1], l = seg(a, b);
    if (left >= l) {
      out.push(b);
      left = f32(left - l);
    } else {
      const f = l > 0 ? f32(left / l) : 0;
      out.push([a[0] + rnd(f32(f32(b[0] - a[0]) * f)), a[1] + rnd(f32(f32(b[1] - a[1]) * f))]);
      break;
    }
  }
  return out;
}

function ellipseRect(a) {
  const rx = a.rx, ry = a.ry ?? a.rx;
  if (a.cx != null) return [rnd(a.cx - rx), rnd(a.cy - ry), rnd(a.cx + rx) + 1, rnd(a.cy + ry) + 1];
  const x = rnd(a.x), y = rnd(a.y), w = rnd(a.w), h = rnd(a.h);
  return [Math.min(x, x + w), Math.min(y, y + h), Math.max(x, x + w), Math.max(y, y + h)];
}

function xywh(a) {
  const x = rnd(a.x), y = rnd(a.y), w = rnd(a.w), h = rnd(a.h);
  return [Math.min(x, x + w), Math.min(y, y + h), Math.max(x, x + w), Math.max(y, y + h)];
}

function corners(a, b) {
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]) + 1, Math.max(a[1], b[1]) + 1];
}

function grow(full, ax, ay, t) {
  if (t >= 1) return full;
  const ex = ax === full[0] ? full[2] - 1 : full[0];
  const ey = ay === full[1] ? full[3] - 1 : full[1];
  const sx = ax === full[0] ? full[0] : full[2] - 1;
  const sy = ay === full[1] ? full[1] : full[3] - 1;
  return corners([sx, sy], [sx + rnd(f32(f32(ex - sx) * t)), sy + rnd(f32(f32(ey - sy) * t))]);
}

const BLACK = 0xff000000, WHITE = 0xffffffff;

function colors(a) {
  const style = a.style ?? (a.fill != null ? "both" : "outline");
  const w = Math.min(Math.max(a.width ?? 1, 1), 64);
  const stroke = a.color != null ? hex(a.color) : BLACK;
  if (style === "outline") return [[stroke, w], null];
  if (style === "both") return [[stroke, w], a.fill != null ? hex(a.fill) : WHITE];
  return [null, a.fill != null ? hex(a.fill) : stroke];
}

export const TOOL = {
  draw_polyline: (a) => ((a.width ?? 1) > 1 || a.brush ? "brush" : "pencil"),
  draw_rect: () => "rect",
  draw_ellipse: () => "ellipse",
  draw_polygon: () => "polygon",
};

export const SAID = {
  new_canvas: (a) => `started a new ${a.width}x${a.height} picture`,
  draw_polyline: () => "drew a stroke",
  draw_rect: () => "drew a rectangle",
  draw_ellipse: () => "drew an ellipse",
  draw_polygon: () => "drew a polygon",
};

export function animLength(a) {
  switch (a.tool) {
    case "draw_polyline": return pathLen(a.points);
    case "draw_rect": return f32(Math.abs(a.w) + Math.abs(a.h));
    case "draw_ellipse": { const r = ellipseRect(a); return f32(r[2] - r[0] + r[3] - r[1]); }
    case "draw_polygon": return pathLen([...a.points, a.points[0]]);
    default: return 0;
  }
}

export function duration(a, speed) {
  if (a.tool === "new_canvas") return 0;
  return Math.min(Math.max(animLength(a) / speed, 0.15), 1.6);
}

export function render(cv, a, t = 1) {
  t = Math.min(Math.max(t, 0), 1);
  switch (a.tool) {
    case "new_canvas":
      cv.px.fill(a.color ? hex(a.color) : WHITE);
      return null;
    case "draw_polyline": {
      const pts = prefix(a.points, t);
      cv.path(pts, Math.min(Math.max(a.width ?? 1, 1), 64), a.color ? hex(a.color) : BLACK);
      return pts[pts.length - 1];
    }
    case "draw_rect": {
      const [stroke, fill] = colors(a);
      const full = xywh(a);
      const r = grow(full, rnd(a.x), rnd(a.y), t);
      shape(cv, "rect", r, stroke, fill);
      return [rnd(a.x) === r[0] ? r[2] - 1 : r[0], rnd(a.y) === r[1] ? r[3] - 1 : r[1]];
    }
    case "draw_ellipse": {
      const [stroke, fill] = colors(a);
      const full = ellipseRect(a);
      const r = grow(full, full[0], full[1], t);
      shape(cv, "ellipse", r, stroke, fill);
      return [r[2] - 1, r[3] - 1];
    }
    case "draw_polygon": {
      const [stroke, fill] = colors(a);
      const pts = a.points;
      const closed = [...pts, pts[0]];
      if (t < 1) {
        const part = prefix(closed, t);
        const [c, w] = stroke ?? [fill ?? BLACK, 1];
        cv.path(part, w, c);
        return part[part.length - 1];
      }
      if (fill != null) {
        cv.rows(polygonRows(pts), fill);
        if (!stroke) cv.path(closed, 1, fill);
      }
      if (stroke) cv.path(closed, stroke[1], stroke[0]);
      return pts[0];
    }
  }
  return null;
}
