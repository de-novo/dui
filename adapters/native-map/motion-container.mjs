// Slides whose length is that of the container, not of the node that moves. The sizes come with
// the fact, in pixels: `sizes.container` is the container that an enter starts in or an exit
// ends in, and `sizes.content` the node itself, needed only where both count.
import { gap, isRecord, own } from "./motion-table.mjs";
import { pointOf } from "./motion-places.mjs";

const AXES = { x: "width", y: "height" };

/** The size of the content or its box along one axis. */
export const extentOf = (sizes, name, axis) => {
  const length = sizes?.[name]?.[AXES[axis]];
  return Number.isFinite(length) ? length : gap("containerSize", name);
};

const DIRECTIONS = { left: ["x", 1], right: ["x", -1], up: ["y", 1], down: ["y", -1] };

/** `[axis, sign]` of the side that a name such as `Start` or `bottom` means. */
function wayOf(value, rtl) {
  const name = String(value).replace(/^.*\./, "").toLowerCase();
  const physical = { start: rtl ? "right" : "left", end: rtl ? "left" : "right", top: "up", bottom: "down" }[name] ?? name;
  return own(DIRECTIONS, physical) ?? gap("The side is not known", name);
}

/** An axis moves by a share of the node's own size, or by pixels where the container counts. */
const along = (axis, distance) => (axis === "x" ? [distance, 0] : [0, distance]);
const pixels = (value) => ({ value, unit: "px" });

/** From the edge of the container that lies `towards` the other end, so that the whole
 * content is outside: the content is aligned in the container before it moves. */
export function throughContainer({ towards, align, share }, values, phase, { rtl, sizes, alignment }) {
  const [axis, sign] = wayOf(values[towards], rtl);
  // The alignment is that of a container read from the left, whatever its direction.
  const aligned = pointOf(values[align] ?? alignment ?? "TopStart", false)[axis === "x" ? 0 : 1];
  const part = isRecord(values[share]) ? values[share].fraction : gap("A motion value is not known", share);
  // Towards the start an enter begins at the far edge, and an exit ends before the near one.
  const beyond = (sign > 0) === (phase === "enter");
  const [container, content] = beyond ? [1 - aligned, aligned] : [-aligned, aligned - 1];
  if (container === 0) return along(axis, { fraction: content * part });
  const length = container * extentOf(sizes, "container", axis) + (content && content * extentOf(sizes, "content", axis));
  return along(axis, pixels(length * part));
}

/** A slide over the whole container to or from one of its edges. */
export function toContainerEdge({ edge }, values, { rtl, sizes }) {
  const [axis, sign] = wayOf(values[edge], rtl);
  return along(axis, pixels(-sign * extentOf(sizes, "container", axis)));
}
