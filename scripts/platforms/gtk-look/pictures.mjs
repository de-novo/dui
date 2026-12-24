// Reads numbers from the pictures of the GTK reference host where GTK's API answers none: the
// colors a control paints, its corners, and where its marks lie. The 2x pictures are read, in
// points from the control's top left. A control drawn over black and over white gives the
// opacity of each color as well.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { PROBES } from "./probes.mjs";

export const MARGIN = 8;
const SCALE = 2;

const round = (value, places = 2) => Math.round(value * 10 ** places) / 10 ** places;
const hex = (values) => `#${values.map((value) => Math.max(0, Math.min(255, Math.round(value))).toString(16).padStart(2, "0")).join("")}`;

/// A picture with its pixels by device place.
export class Picture {
  constructor(file) {
    Object.assign(this, readPng(file));
  }

  pixel(x, y) {
    const inside = [Math.min(Math.max(x, 0), this.width - 1), Math.min(Math.max(y, 0), this.height - 1)];
    const at = (inside[1] * this.width + inside[0]) * this.channels;
    return [0, 1, 2].map((channel) => this.pixels[at + channel]);
  }
}

const device = (value) => Math.floor((value + MARGIN) * SCALE + 1e-6);

/// One control in one scheme: on the window, and on black and white when the host drew them.
export class Shot {
  constructor(base) {
    this.seen = new Picture(`${base}@2x.png`);
    const [black, white] = ["black", "white"].map((ground) => `${base}-on-${ground}@2x.png`);
    if (existsSync(black)) this.pair = [new Picture(black), new Picture(white)];
  }

  color({ x, y }) {
    return hex(this.seen.pixel(device(x), device(y)));
  }

  /// The paint at a device pixel as red, green, blue and an opacity of 0 to 1: over black it
  /// shows `alpha * color`, and over white that and `(1 - alpha) * 255`.
  /// Without those pictures the paint is taken as opaque.
  ink(x, y) {
    if (!this.pair) return [...this.seen.pixel(x, y), 1];
    const [black, white] = this.pair.map((picture) => picture.pixel(x, y));
    const alpha = 1 - (white[0] - black[0] + white[1] - black[1] + white[2] - black[2]) / 765;
    return [...black.map((value) => (alpha > 0.004 ? value / alpha : 0)), alpha];
  }

  opacity({ x, y }) {
    return this.ink(device(x), device(y))[3];
  }

  /// The highest opacity in a box: that of its text or icon where a pixel is all ink.
  strongest(box) {
    let best = 0;
    for (let y = device(box.y); y < device(box.y + box.height); y += 1) {
      for (let x = device(box.x); x < device(box.x + box.width); x += 1) best = Math.max(best, this.ink(x, y)[3]);
    }
    return round(best, 3);
  }

  /// The paint at a point as #rrggbb, or #rrggbbaa when what is below shows through.
  paint({ x, y }) {
    const [r, g, b, alpha] = this.ink(device(x), device(y));
    const byte = Math.round(alpha * 255);
    if (byte <= 1) return "#00000000";
    return hex(byte >= 254 ? [r, g, b] : [r, g, b, byte]);
  }

  /// The radius of the top left corner of a box: a circle leaves out (1 - pi / 4) r^2 of its
  /// square. In each row the pixels before the first one of the edge's full paint count.
  radius(box) {
    const [left, top] = [device(box.x), device(box.y)];
    const side = Math.floor((Math.min(box.width, box.height) / 2) * SCALE);
    const share = this.shares(left, top, left + side - 1);
    let missing = 0;
    for (let y = 0; y < side; y += 1) {
      for (let x = 0; x < side; x += 1) {
        const part = share(left + x, top + y);
        if (part > 0.97) break;
        missing += 1 - part;
      }
    }
    return round(Math.sqrt(missing / (1 - Math.PI / 4)) / SCALE);
  }

  /// How much of a pixel the box with this corner covers, as a share of the paint in the
  /// middle of its top edge: by opacity, or by color on a ground that is opaque.
  shares(left, top, middle) {
    if (this.pair && this.ink(left, top)[3] < 0.5) {
      const full = this.ink(middle, top)[3];
      return (x, y) => this.ink(x, y)[3] / full;
    }
    const [ground, own] = [this.seen.pixel(left, top), this.seen.pixel(middle, top)];
    const away = (pixel) => Math.max(...pixel.map((value, channel) => Math.abs(value - ground[channel])));
    const full = away(own);
    return full === 0 ? () => 1 : (x, y) => away(this.seen.pixel(x, y)) / full;
  }

  /// The radius of a box that stands on its own shadow: a pixel of the corner lies outside
  /// when it is nearer to the white behind the shadow than to the box.
  shadowedRadius(box) {
    const [left, top] = [device(box.x), device(box.y)];
    const side = Math.floor((Math.min(box.width, box.height) / 2) * SCALE);
    const own = this.ink(left + side - 1, top + 1)[3];
    let outside = 0;
    for (let y = 0; y < side; y += 1) {
      for (let x = 0; x < side && this.ink(left + x, top + y)[3] < own / 2; x += 1) outside += 1;
    }
    return round(Math.sqrt(outside / (1 - Math.PI / 4)) / SCALE);
  }

  /// The runs of one color along a row or a column, between two points: each with its start
  /// and length in points and its paint.
  runs(axis, across, from, to) {
    const found = [];
    for (let at = device(from); at < device(to); at += 1) {
      const place = axis === "x" ? [at, device(across)] : [device(across), at];
      const paint = this.pair ? this.ink(...place) : [...this.seen.pixel(...place), 1];
      const last = found.at(-1);
      if (last && last.paint.every((value, channel) => Math.abs(value - paint[channel]) <= (channel === 3 ? 0.012 : 6))) last.length += 1;
      else found.push({ start: at, length: 1, paint });
    }
    return found.map(({ start, length, paint }) => [
      round(start / SCALE - MARGIN), length / SCALE, hex(paint[3] >= 0.996 ? paint.slice(0, 3) : [...paint.slice(0, 3), paint[3] * 255]),
    ]);
  }

  /// The box around what the control draws in a box whose own color is at its first pixel.
  mark(box) {
    const [x0, y0, x1, y1] = [device(box.x), device(box.y), device(box.x + box.width), device(box.y + box.height)];
    const ground = this.seen.pixel(x0, y0);
    let [left, top, right, bottom] = [x1, y1, -1, -1];
    let [area, strongest, color] = [0, 0, ground];
    for (let y = y0; y < y1; y += 1) {
      for (let x = x0; x < x1; x += 1) {
        const away = Math.max(...this.seen.pixel(x, y).map((value, channel) => Math.abs(value - ground[channel])));
        if (away > strongest) [strongest, color] = [away, this.seen.pixel(x, y)];
        if (away <= 12) continue;
        [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
        area += away;
      }
    }
    if (right < 0) return null;
    return {
      x: round(left / SCALE - MARGIN), y: round(top / SCALE - MARGIN),
      width: (right - left + 1) / SCALE, height: (bottom - top + 1) / SCALE,
      area: round(area / strongest / SCALE ** 2, 1), color: hex(color),
    };
  }
}

/// What the probes of the control's kind read in one scene. A control that an inactive window
/// draws as an active one has nothing to add there. `more` reads what one theme alone shows.
export function measure(base, one, scene, more) {
  const probe = PROBES[one.kind];
  if (!probe || !existsSync(`${base}@2x.png`)) return undefined;
  const shot = new Shot(base);
  if (scene.endsWith("-inactive")) {
    const active = new Picture(`${base.replace(/-inactive$/, "")}@2x.png`);
    if (Buffer.compare(shot.seen.pixels, active.pixels) === 0) return undefined;
  }
  return { ...probe(shot, one, scene), ...more?.(shot, one) };
}

/// The color of the window in both schemes, active and not, from a picture's corner.
export function colorsOf(pictures) {
  const [first] = readdirSync(pictures).filter((name) => name.startsWith("button-light@2x"));
  if (!first) throw new Error("the host drew no plain button");
  const corner = (scene) => new Shot(join(pictures, `button-${scene}`)).color({ x: 1 - MARGIN, y: 1 - MARGIN });
  return { window: { light: corner("light"), dark: corner("dark") }, windowInactive: { light: corner("light-inactive"), dark: corner("dark-inactive") } };
}
