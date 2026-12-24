// The outline of a bottom bar with room for a floating button: the round notch of
// `CircularNotchedRectangle` and the shape of `AutomaticNotchedShape` less that of its guest.
//
// Facts: painting/notched_shapes.dart and material/bottom_app_bar.dart of the Flutter framework
// (BSD-3-Clause), https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src
import { plainFields } from "./fact-fields.mjs";
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const NOTCH_MARGIN = 4;
const EDGE = 15;
const RIM = 1;
const ROUND = ["RoundedRectangleBorder", "StadiumBorder", "CircleBorder"];
const CORNERS = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
const move = (x, y) => ({ op: "moveTo", x, y });
const line = (x, y) => ({ op: "lineTo", x, y });
const curve = (x1, y1, x, y) => ({ op: "quadTo", x1, y1, x, y });
const arc = (radius, x, y, sweep) => ({ op: "arcTo", rx: radius, ry: radius, rotation: 0, largeArc: false, sweep, x, y });
const close = { op: "close" };

/** A round notch: from the edge of the bar in a curve to the circle around the button. */
function circularNotch({ width, height }, guest, isInverted) {
  const radius = (guest.right - guest.left) / 2;
  const center = { x: guest.left + radius, y: (guest.top + guest.bottom) / 2 };
  const from = -radius - RIM;
  const edge = (isInverted ? height : 0) - center.y;
  const square = from * from + edge * edge;
  const root = Math.sqrt(edge * edge * radius * radius * (square - radius * radius));
  const ends = [-1, 1].map((sign) => (from * radius * radius + sign * root) / square);
  const downs = ends.map((x) => Math.sqrt(radius * radius - x * x) * (isInverted ? -1 : 1));
  const first = edge < 0 ? downs[0] <= downs[1] : downs[0] > downs[1];
  const [meetX, meetY] = first ? [ends[0], downs[0]] : [ends[1], downs[1]];
  const at = (x, y) => [center.x + x, center.y + y];
  const left = [at(from - EDGE, edge), at(from, edge), at(meetX, meetY)];
  const right = [at(-meetX, meetY), at(-from, edge), at(EDGE - from, edge)];
  if (isInverted) {
    return [move(0, 0), line(width, 0), line(width, height), line(...right[2]), curve(...right[1], ...right[0]), arc(radius, ...left[2], false), curve(...left[1], ...left[0]), line(0, height), close];
  }
  return [move(0, 0), line(...left[0]), curve(...left[1], ...left[2]), arc(radius, ...right[0], false), curve(...right[1], ...right[2]), line(width, 0), line(width, height), line(0, height), close];
}

const typeOf = (shape) => shape?.type ?? "RoundedRectangleBorder";
const cornerOf = (shape, name) => {
  const { x = 0, y = x } = shape?.[name] ?? {};
  const [across, down] = [numberOf(x, name), numberOf(y, name)];
  if (across !== down) throw new Missing(`The ${name} corner of the shape has two radii`);
  return across;
};

/** The radii of a shape in a box, from the top left corner on. */
function radiiOf(shape, width, height) {
  if (!ROUND.includes(typeOf(shape))) throw new Missing(`The outline of a bar with a ${typeOf(shape)} is not a rule yet`);
  const most = Math.min(width, height) / 2;
  if (typeOf(shape) !== "RoundedRectangleBorder") return CORNERS.map(() => most);
  return CORNERS.map((name) => Math.min(cornerOf(shape, name), most));
}

/** The bar less the part of a round shape that reaches into it through the top edge. */
function cutShape({ width, height }, host, guest, guestShape) {
  const [topLeft, topRight, bottomRight, bottomLeft] = radiiOf(host, width, height);
  const start = [move(topLeft, 0)];
  const end = [
    line(width - topRight, 0), ...(topRight ? [arc(topRight, width, topRight, true)] : []),
    line(width, height - bottomRight), ...(bottomRight ? [arc(bottomRight, width - bottomRight, height, true)] : []),
    line(bottomLeft, height), ...(bottomLeft ? [arc(bottomLeft, 0, height - bottomLeft, true)] : []),
    line(0, topLeft), ...(topLeft ? [arc(topLeft, topLeft, 0, true)] : []), close,
  ];
  const isBeside = !guest || guest.bottom <= 0 || guest.top >= height || guest.right <= 0 || guest.left >= width;
  if (isBeside) return [...start, ...end];
  const { left, top, right, bottom } = guest;
  const [guestTop, , lowRight, lowLeft] = radiiOf(guestShape, right - left, bottom - top);
  const isThroughTop = top + guestTop <= 0 && left > topLeft && right < width - topRight && bottom < height;
  if (!isThroughTop) throw new Missing("The button does not lie across the straight part of the top edge of the bar");
  // Where a lower corner of the button meets the edge, when the edge crosses that corner.
  const inset = (radius) => {
    const above = bottom - radius;
    return above >= 0 ? 0 : radius - Math.sqrt(radius * radius - above * above);
  };
  const side = (radius, x) => (bottom - radius > 0 ? [line(x, bottom - radius)] : []);
  return [
    ...start, line(left + inset(lowLeft), 0), ...side(lowLeft, left), ...(lowLeft ? [arc(lowLeft, left + lowLeft, bottom, false)] : []),
    line(right - lowRight, bottom), ...(lowRight ? [arc(lowRight, right - inset(lowRight), Math.max(bottom - lowRight, 0), false)] : []), line(right - inset(lowRight), 0), ...end,
  ];
}

export const notchRules = {
  /** The outline of the bar, from its size and the place of the button in it. */
  notchedBar({ rule, read, near, take, around, like }) {
    const shape = plainFields(read.at(-1).value);
    if (shape === null) return {};
    const size = around(rule.bar, "the size of the bar");
    const box = { width: numberOf(size?.width, "width"), height: numberOf(size?.height, "height") };
    const isCircular = shape.type === "CircularNotchedRectangle";
    if (!isCircular && shape.type !== "AutomaticNotchedShape") throw new Missing("The shape is code of the app, and the facts do not include the outline it returns");
    let guest;
    if (isCircular || shape.guest) {
      const area = around(rule.button, "the place of the floating button in the bar");
      const margin = numberOf(near("notchMargin") ?? NOTCH_MARGIN, "notchMargin");
      if (area) guest = Object.fromEntries(["left", "top", "right", "bottom"].map((side) => [side, numberOf(area[side], side) + (side === "left" || side === "top" ? -margin : margin)]));
    }
    const isOver = guest && guest.left < box.width && guest.right > 0 && guest.top < box.height && guest.bottom > 0;
    const plain = [move(0, 0), line(box.width, 0), line(box.width, box.height), line(0, box.height), close];
    const segments = isCircular ? (isOver ? circularNotch(box, guest, shape.inverted === true) : plain) : cutShape(box, shape.host, guest, shape.guest);
    take("notchMargin");
    take("notchMargin");
    return { gives: [like(rule.gives, { path: { segments } })] };
  },
};
