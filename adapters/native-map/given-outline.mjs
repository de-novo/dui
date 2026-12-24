// An outline that the app's own code computes for the laid-out size, such as the result of a
// Flutter `CustomClipper` or of a Compose `Shape`. The caller runs that code and gives what it
// returns: `{ rect }`, `{ oval }`, `{ roundRect: { rect, radii } }`, `{ superellipse: { rect,
// radii } }` or `{ path }` with the operations of a recorded path (drawn-shapes.mjs).
import { pathOf } from "./drawn-shapes.mjs";
import { pathShapeSegments } from "./vector-outline.mjs";

const px = (value) => ({ value, unit: "px" });
const FORMS = {
  rect: (rect) => ({ segments: [{ op: "addRect", rect }] }),
  oval: (rect) => ({ segments: [{ op: "addOval", rect }] }),
  roundRect: ({ rect, radii }) => ({ segments: [{ op: "addRoundRect", rect, radii }] }),
  superellipse: ({ rect, radii }) => ({ segments: [{ op: "addRSuperellipse", rect, radii }] }),
  path: (path) => path,
};
const LENGTHS = ["x", "y", "x1", "y1", "x2", "y2", "rx", "ry"];

export function givenOutline(value, unit) {
  if (unit !== undefined) return;
  if (value === null) return { kind: "keyword", value: "none" };
  const names = value && typeof value === "object" ? Object.keys(value) : [];
  if (names.length !== 1 || !Object.hasOwn(FORMS, names[0])) return;
  const outline = pathOf(FORMS[names[0]](value[names[0]]), { angle: "radians" });
  if (typeof outline === "string" || !outline.path.segments.length) return;
  const segments = pathShapeSegments(outline.path.segments);
  const isKnown = segments.every((segment) => LENGTHS.every((name) => !(name in segment) || Number.isFinite(segment[name])));
  if (!isKnown) return;
  const inPixels = (segment) => Object.fromEntries(Object.entries(segment).map(([name, item]) => [name, LENGTHS.includes(name) ? px(item) : item]));
  const boxPath = { segments: segments.map(inPixels), ...(outline.fillRule === "evenodd" ? { fillRule: "evenodd" } : {}) };
  return { kind: "clipShape", clips: [{ shape: { boxPath } }] };
}
