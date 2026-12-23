// Reads numbers from the pictures of the Android reference host where the views answer none.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { MARGIN, Shot } from "../gtk-look/pictures.mjs";
import { PROBES } from "./probes.mjs";

/// What the probes of the view's kind read in one scheme.
export function measure(base, one) {
  const probe = PROBES[one.kind];
  return probe && existsSync(`${base}@2x.png`) ? probe(new Shot(base), one) : {};
}

/// The color of the page behind the views, from the corner of a view's picture.
export function colorsOf(pictures, view) {
  const corner = (scheme) => new Shot(join(pictures, `${view}-${scheme}`)).color({ x: 1 - MARGIN, y: 1 - MARGIN });
  return { window: { light: corner("light"), dark: corner("dark") } };
}
