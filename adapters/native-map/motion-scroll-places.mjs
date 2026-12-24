// Content that a scroll view of SwiftUI moves because the application scrolls it to a view, or
// because it gets another size (source model §9). Measured with
// scripts/platforms/uikit-motion-host/ScrollPlaces.swift.
import { gap, isRecord } from "./motion-table.mjs";
import { partTrack } from "./motion-tracks.mjs";

const AXES = { horizontal: "x", vertical: "y" };

/** An anchor as a share along the axis: a number, a `UnitPoint` or one of its names. */
function shareOf(anchor, axis) {
  if (typeof anchor === "number") return anchor;
  if (isRecord(anchor)) return anchor[axis] ?? anchor.arguments?.[axis] ?? gap("The point is not known");
  const name = String(anchor).toLowerCase();
  const [first, last] = axis === "x" ? ["leading", "trailing"] : ["top", "bottom"];
  return name.includes(first) ? 0 : name.includes(last) ? 1 : 0.5;
}

/** Where a view ends up. Without an anchor the scroll view goes no further than it must. */
function placeOf({ start, size }, { offset, viewport, content }, anchor) {
  const [first, last] = [start, start + size - viewport];
  const place = anchor === undefined ? Math.max(Math.min(offset, first), last) : first + anchor * (last - first);
  return Math.min(Math.max(place, 0), Math.max(content - viewport, 0));
}

/** Where content that `becomes` longer ends up: at its anchor if it was there before. */
function keptPlace({ offset, viewport, content, becomes, holds }, { scrollContentOffsetAdjustmentBehavior: behavior }, axis) {
  if (holds === undefined || String(behavior).endsWith("disabled")) return offset;
  const at = (length) => shareOf(holds, axis) * Math.max(length - viewport, 0);
  return Math.abs(at(content) - offset) < 0.5 ? at(becomes) : offset;
}

/** The way of the content, which moves as `timing` says and is there at once without. The fact has
 * the `offset`, the `viewport` and the `content` in points along the `axis`, and the `target`
 * with its `start` and `size` in the content, or the size that the content `becomes` and the anchor
 * that it `holds`. */
export function scrollToMotion(fact, timing = { durationMs: 0, fill: "both" }) {
  const { platform, axis = "vertical", offset, target, arguments: given = {}, trigger = { kind: "change" } } = fact;
  const along = AXES[axis] ?? gap("A motion value is not known", "axis");
  for (const name of ["offset", "viewport", "content"]) if (!Number.isFinite(fact[name])) gap("The place and size of what scrolls are not known");
  const anchor = given.scrollTargetAnchor ?? undefined;
  const place = target ? placeOf(target, fact, anchor === undefined ? undefined : shareOf(anchor, along)) : keptPlace(fact, given, along);
  const keyframes = [0, offset - place].map((moved, index) => ({ offset: index, value: { x: 0, y: 0, [along]: moved } }));
  return [{ trigger, timing, tracks: [partTrack(platform, { part: "translate" }, keyframes, "px")] }];
}
