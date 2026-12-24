// Boxes placed from a point of another box: Flutter menus, followers, badges and tooltips, and
// the offsets that Android and Flutter add to a popup's place.
//
// - `boxOffset`: an offset moves the popup after it is placed, so it is a margin on the side it
//   moves away from and the same negative margin on the other (Android
//   `ListPopupWindow.setVerticalOffset`, Flutter `PopupMenuButton.offset`).
// - `followerLink`: Flutter `CompositedTransformFollower` puts `followerAnchor` of its child on
//   `targetAnchor` of the target, then adds `offset`. Without a target it is hidden, or shown
//   at `unlinkedOffset` when `showWhenUnlinked` is true.
//   https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/rendering/layer.dart
// - `menuPoint`: the top start corner of a Flutter menu sits on `alignment` of the button, plus
//   `alignmentOffset`, which `AlignmentDirectional` mirrors in right-to-left text. A menu that
//   overflows below moves above the button.
//   https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/material/menu_anchor.dart
// - `badgePoint`: a labelled badge is centered vertically on `alignment` of its child, whose
//   width counts without one badge height, plus `offset` and 8 dp down.
//   https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/material/badge.dart
// - `tooltipGap`: `verticalOffset` counts from the middle of the target, not from its edge.
//   https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/material/tooltip.dart
// - `popoverRoom`: measured on an iPad (fixtures/native-popovers/uikit.json).

const word = (value) => ({ kind: "keyword", value });
const dp = (value) => ({ kind: "length", value: value + 0, unit: "dp" });
const tidy = (n) => Number(n.toFixed(6)) + 0;
const constant = (value, unit = "px") => ({ kind: "dimension", value: tidy(value), unit });
const sum = (...terms) => ({ kind: "lengthExpression", expression: { kind: "sum", terms } });
const absolute = { property: "position", value: word("absolute") };

/** A number of logical pixels, plain or as `{ value, unit: "dp" }`. */
export function dpOf(value) {
  if (Number.isFinite(value)) return value;
  return value && Number.isFinite(value.value) && [undefined, "dp", "px"].includes(value.unit)
    ? value.value
    : undefined;
}
function offsetOf(value) {
  if (!value || typeof value !== "object") return;
  const [x, y] = [dpOf(value.dx ?? value.x), dpOf(value.dy ?? value.y)];
  return x === undefined || y === undefined ? undefined : { x, y };
}
// An alignment as shares of the box from its left and its top edge.
function pointOf(value, direction) {
  const y = value?.y;
  const directional = Number.isFinite(value?.start);
  const x = directional ? value.start * { ltr: 1, rtl: -1 }[direction] : value?.x;
  if (!Number.isFinite(x) || !Number.isFinite(y)) return;
  return { x: (x + 1) / 2, y: (y + 1) / 2, directional };
}
// The place `share` of the way across the default anchor. `anchor()` counts a percentage from
// the start of the containing block, which is its right edge in right-to-left text.
function anchorPoint(share, moved, rtl, fallback) {
  const side = tidy((rtl ? 1 - share : share) * 100) + "%";
  const point = {
    kind: "anchor",
    side,
    ...(fallback === undefined ? {} : { fallback: constant(fallback) }),
  };
  return sum(point, ...(moved ? [constant(moved)] : []));
}
const known = (direction) => direction === "ltr" || direction === "rtl";
function partsOf(entries) {
  const parts = {};
  for (const { fact, rule } of entries) if (fact.value !== null) parts[rule.part] = fact.value;
  return { parts, direction: entries.findLast(({ fact }) => known(fact.direction))?.fact.direction };
}

function margins({ x, y }, direction) {
  if (x !== 0 && !known(direction)) return;
  const start = direction === "rtl" ? -x : x;
  return [
    { property: "marginTop", value: dp(y) },
    { property: "marginBottom", value: dp(-y) },
    { property: "marginStart", value: dp(start) },
    { property: "marginEnd", value: dp(-start) },
  ];
}

// `whole` is an offset of both axes; `x` runs from the start edge and `y` down.
function boxOffset(entries) {
  const { parts, direction } = partsOf(entries);
  if (parts.whole !== undefined) {
    const whole = offsetOf(parts.whole);
    return whole && margins(whole, direction);
  }
  const [x, y] = [dpOf(parts.x ?? 0), dpOf(parts.y ?? 0)];
  return x === undefined || y === undefined ? undefined : margins({ x, y }, "ltr");
}

const TOP_LEFT = { x: -1, y: -1 };
function followerLink(entries) {
  const { parts, direction = "ltr" } = partsOf(entries);
  const target = pointOf(parts.target ?? TOP_LEFT, direction);
  const follower = pointOf(parts.follower ?? TOP_LEFT, direction);
  const moved = offsetOf(parts.offset ?? parts.linked ?? { x: 0, y: 0 });
  const unlinked = offsetOf(parts.unlinked ?? { x: 0, y: 0 });
  const shown = parts.shown ?? true;
  if (!target || !follower || !moved || !unlinked || typeof shown !== "boolean") return;
  const place = (axis) =>
    anchorPoint(target[axis], moved[axis], axis === "x" && direction === "rtl", unlinked[axis] - moved[axis]);
  const share = (n) => ({ value: tidy(-n * 100), unit: "percent" });
  const styles = [
    absolute,
    { property: "left", value: place("x") },
    { property: "top", value: place("y") },
    { property: "placementVisibility", value: word(shown ? "always" : "anchor-valid") },
  ];
  if (follower.x === 0 && follower.y === 0) return styles;
  const translate = { x: share(follower.x), y: share(follower.y) };
  return [...styles, { property: "transform", value: { kind: "transforms", operations: [{ translate }] } }];
}

const MENU_START = { start: -1, y: 1 };
const MENU_PADDING = 8;
// A submenu starts beside its button and moves by the menu's own padding, so that its first
// item lines up with the button; under a menu bar it opens below, like a menu.
function submenuDefaults(entries) {
  const { fact } = entries.find(({ rule }) => rule.part === "submenu") ?? {};
  if (!fact) return { alignment: MENU_START, shift: { x: 0, y: 0 } };
  const padding = fact.siblings("Flutter/widgets.Padding.padding")?.value;
  if (fact.container === "MenuBar") {
    const start = padding === undefined ? 0 : dpOf(padding?.start ?? padding?.left);
    return { alignment: MENU_START, shift: { x: -start, y: 0 } };
  }
  const top = padding === undefined ? MENU_PADDING : dpOf(padding?.top);
  return { alignment: { start: 1, y: -1 }, shift: { x: 0, y: -top } };
}
function menuPoint(entries) {
  const { parts, direction } = partsOf(entries);
  const { alignment, shift } = submenuDefaults(entries);
  const at = known(direction) ? pointOf(parts.alignment ?? alignment, direction) : undefined;
  const given = offsetOf(parts.offset ?? parts.submenu ?? { x: 0, y: 0 });
  if (!at || !given || Number.isNaN(shift.x + shift.y)) return;
  const rtl = direction === "rtl";
  const [across, down] = [given.x + shift.x, given.y + shift.y];
  const x = at.directional && rtl ? -across : across;
  // The menu hangs from its right edge in right-to-left text, and `right` grows leftward.
  const edge = { property: rtl ? "right" : "left", value: anchorPoint(at.x, rtl ? -x : x, rtl) };
  return [
    edge,
    { property: "top", value: anchorPoint(at.y, down, false) },
    { property: "placementFallbacks", value: word("flip-block") },
  ];
}

const LARGE_BADGE = 16;
function badgePoint(entries) {
  const { parts, direction } = partsOf(entries);
  if (!known(direction)) return;
  const at = pointOf(parts.alignment ?? { start: 1, y: -1 }, direction);
  const moved = offsetOf(parts.offset ?? { x: direction === "rtl" ? -4 : 4, y: -4 });
  const [{ fact }] = entries;
  const size = fact.siblings("Flutter/material.Badge.largeSize");
  const height = size ? dpOf(size.value) : LARGE_BADGE;
  if (!at || !moved || height === undefined) return;
  const part = (share, extra) => sum(constant(share * 100, "percent"), constant(extra));
  return [
    absolute,
    { property: "left", value: part(at.x, moved.x - height * at.x) },
    { property: "top", value: part(at.y, moved.y + 8) },
    {
      property: "transform",
      value: {
        kind: "transforms",
        operations: [{ translate: { x: { value: 0, unit: "px" }, y: { value: -50, unit: "percent" } } }],
      },
    },
  ];
}

function tooltipGap(entries) {
  const gap = dpOf(entries.at(-1).fact.value);
  if (gap === undefined) return;
  const half = {
    kind: "product",
    factors: [{ kind: "number", value: -0.5 }, { kind: "anchor", size: true, side: "height" }],
  };
  return ["marginTop", "marginBottom"].map((property) => ({ property, value: sum(constant(gap), half) }));
}

/** `reservedPadding` of a menu: it is at most as large as the overlay without that padding. */
export function reservedMargin(value, unit, { axis }) {
  if (unit !== undefined || !value || typeof value !== "object") return;
  const sides = axis === "x" ? [value.left ?? value.start, value.right ?? value.end] : [value.top, value.bottom];
  const [from, to] = sides.map(dpOf);
  if (from === undefined || to === undefined || from < 0 || to < 0) return;
  return sum(constant(100, "percent"), constant(-from - to));
}

/** The points of the arrow of a UIKit popover, which its largest size includes; a background
 * view of the application says its own. */
const POPOVER_ARROW = 13;
/** `canOverlapSourceViewRect`: a popover that must not lie over its source is at most as large
 * as the room on its side; across, that room begins in the middle of the source. */
export function popoverRoom(value, unit, { axis, siblings }) {
  if (unit !== undefined || typeof value !== "boolean") return;
  if (value) return word("none");
  const own = siblings?.("iOS/UIKit.UIPopoverBackgroundViewMethods.arrowHeight()");
  const arrow = own ? dpOf(own.unit ? own : own.value) : POPOVER_ARROW;
  if (arrow === undefined) return;
  const half = { kind: "product", factors: [{ kind: "number", value: 0.5 }, { kind: "anchor", size: true, side: "width" }] };
  return sum(constant(100, "percent"), constant(-arrow), ...(axis === "x" ? [half] : []));
}

export const ANCHORED_GROUPS = {
  boxOffset: [boxOffset, "The offset of a popup needs both lengths, and the text direction for a horizontal one"],
  followerLink: [followerLink, "The link of a follower needs known alignments and offsets"],
  menuPoint: [menuPoint, "The place of a menu needs its alignment, its offset and the text direction"],
  badgePoint: [badgePoint, "The place of a badge needs its alignment, its offset and the text direction"],
  tooltipGap: [tooltipGap, "The offset of a tooltip is not a length"],
};
