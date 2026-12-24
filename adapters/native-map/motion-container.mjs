// Slides whose length is that of the container, not only of the node that moves. They are
// shares of both, so one model is right at every size of the screen. A distance that the
// platform itself counts in pixels takes the sizes of the fact.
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

/** A move of a share of the node's own size and a share of its container's along one axis. */
const moves = (axis, shares) => (axis === "x" ? [shares, 0] : [0, shares]);

/** An enter counts from the size its container had before, which matters only where the
 * container changes its size with its content. */
function earlier(sizes, axis) {
  if (!sizes?.containerBefore) return 1;
  return extentOf(sizes, "containerBefore", axis) / extentOf(sizes, "container", axis);
}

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
  return moves(axis, { container: container * part * (phase === "enter" ? earlier(sizes, axis) : 1), fraction: content * part });
}

/** A slide over the whole container to or from one of its edges. */
export function toContainerEdge({ edge }, values, { rtl }) {
  const [axis, sign] = wayOf(values[edge], rtl);
  return moves(axis, { container: -sign });
}
