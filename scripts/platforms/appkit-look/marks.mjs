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

/// A run from `start` in the whole points around it, and what stays free before and after it.
function whole(start, size) {
  const [from, to] = [Math.floor(round(start)), Math.ceil(round(start + size))];
  return { from, size: to - from, before: start - from, after: to - start - size };
}

/// A mark in the whole points around it, from `from`: a drawing of that box is never scaled to
/// whole pixels. `drawn` is the glyph of the mark in its own box; `end` is the width of the
/// control for a mark that stays at its end.
export function placed(facts, name, mark, drawn, from = { x: 0, y: 0 }, end) {
  const x = end === undefined ? whole(mark.x - from.x, mark.width) : whole(end - mark.x - mark.width, mark.width);
  const y = whole(mark.y - from.y, mark.height);
  const left = end === undefined ? x.before : x.after;
  facts.glyph(name, { ...drawn, viewBox: [-left, -y.before, x.size, y.size].map((value) => round(value) + 0).join(" ") });
  return { position: "absolute", [end === undefined ? "left" : "right"]: x.from, top: y.from, width: x.size, height: y.size };
}

/// One part for each measured size: the glyph `draw(mark, size)` makes of the probe `probe`
/// of case `id(size)`, placed where it was measured, less `origin(size)` (the place of the part that
/// holds it). `style` adds the color and anything else; `conditions` limit when it shows.
export function markParts(facts, { name, id, probe, draw, origin = () => ({ x: 0, y: 0 }), style, atEnd = false, conditions = [], when = [] }) {
  return SIZES.filter((size) => facts.cases[id(size)]?.scenes.light.measured?.[probe]).map((size) => {
    const mark = facts.probe(id(size), probe);
    const glyph = `${name}-${sizeName(size)}`;
    const box = placed(facts, glyph, mark, draw(mark, size), origin(size), atEnd ? facts.frame(id(size)).width : undefined);
    return { name, source: "measured", only: [...conditions, only(size)], glyph, style: { ...box, ...style }, when };
  });
}
