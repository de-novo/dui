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

/// Where a measured box stands across the control: from its start, or with `atEnd` from its end,
/// for what stays there however wide the control is.
const across = (facts, one, box, x, atEnd) => (atEnd ? { right: round(facts.frame(one).width - box.x - box.width) } : { left: x });

/// One part for each measured size: a rounded box filled where the host measured a filled
/// shape (`probe`, read with `fill`), its corner from the area it covers: a rounded rect of
/// w × h with radius r leaves (4 − π)r² of its box uncovered.
export function boxParts(facts, { name, id, probe, style, atEnd = false, when = [] }) {
  return SIZES.filter((size) => facts.cases[id(size)]?.scenes.light.measured?.[probe]).map((size) => {
    const box = facts.probe(id(size), probe);
    const radius = Math.sqrt(Math.max(0, (box.width * box.height - box.area) / (4 - Math.PI)));
    return {
      name,
      source: "measured",
      only: [only(size)],
      style: {
        position: "absolute",
        ...across(facts, id(size), box, box.x, atEnd),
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
export function markParts(facts, { name, id, probe, draw, origin = () => ({ x: 0, y: 0 }), style, atEnd = false, conditions = [], when = [] }) {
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
        ...across(facts, id(size), mark, round(mark.x - from.x), atEnd),
        top: round(mark.y - from.y),
        width: mark.width,
        height: mark.height,
        ...style,
      },
      when,
    };
  });
}

/// A small mark in the whole points around it, from `from`: a drawing of that box is never scaled
/// to whole pixels. `drawn` is the glyph of the mark in its own box.
export function placed(facts, name, mark, drawn, from = { x: 0, y: 0 }) {
  const [left, top] = [Math.floor(mark.x), Math.floor(mark.y)];
  const [width, height] = [Math.ceil(mark.x + mark.width) - left, Math.ceil(mark.y + mark.height) - top];
  facts.glyph(name, { ...drawn, viewBox: [left - mark.x, top - mark.y, width, height].map(round).join(" ") });
  return { position: "absolute", left: round(left - from.x), top: round(top - from.y), width, height };
}
