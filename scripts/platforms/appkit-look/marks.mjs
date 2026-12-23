// Marks that AppKit draws from symbols, drawn here from plain geometry (scripts/platforms/
// shapes.mjs) at the box, vertices and stroke the host measured in each size.
import { round, SIZES, sizeName } from "./facts.mjs";

/// What the table says of every mark it draws itself.
export const DRAWN = (what) => ({
  what: `${what} is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves`,
});

/// The condition that holds in one size only. The regular size is also the size of a control
/// that names none.
export const only = (size) =>
  size === "regular"
    ? `!size:${SIZES.filter((one) => one !== "regular").map(sizeName).join("|")}`
    : `size:${sizeName(size)}`;

/// One part for each measured size: a rounded box filled where the host measured a filled
/// shape (`probe`, read with `fill`), its corner from the area it covers: a rounded rect of
/// w × h with radius r leaves (4 − π)r² of its box uncovered.
export function boxParts(facts, { name, id, probe, style, when = [] }) {
  return SIZES.filter((size) => facts.cases[id(size)]?.scenes.light.measured?.[probe]).map((size) => {
    const box = facts.probe(id(size), probe);
    const radius = Math.sqrt(Math.max(0, (box.width * box.height - box.area) / (4 - Math.PI)));
    return {
      name,
      source: "measured",
      only: [only(size)],
      style: {
        position: "absolute",
        left: box.x,
        top: box.y,
        width: box.width,
        height: box.height,
        borderRadius: round(radius),
        ...style,
      },
      when,
    };
  });
}

/// One part for each measured size: the glyph `draw(mark, size)` makes of the probe `probe`
/// of case `id(size)`, placed where it was measured, less `origin(size)` (the place of the part that
/// holds it). `style` adds the color and anything else; `conditions` limit when it shows.
export function markParts(facts, { name, id, probe, draw, origin = () => ({ x: 0, y: 0 }), style, conditions = [], when = [] }) {
  return SIZES.filter((size) => facts.cases[id(size)]?.scenes.light.measured?.[probe]).map((size) => {
    const mark = facts.probe(id(size), probe);
    const glyph = `${name}-${sizeName(size)}`;
    facts.glyph(glyph, draw(mark, size));
    const from = origin(size);
    return {
      name,
      source: "measured",
      only: [...conditions, only(size)],
      glyph,
      style: {
        position: "absolute",
        left: round(mark.x - from.x),
        top: round(mark.y - from.y),
        width: mark.width,
        height: mark.height,
        ...style,
      },
      when,
    };
  });
}
