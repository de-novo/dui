// A SwiftUI `MeshGradient` as a view: a drawing in the unit square that its points are given
// in, which the element stretches over its box.
//
// `points` and `bezierPoints` are the two ways to give the places, and `locations` holds
// either (`MeshGradient.Locations`). `colors` are colors, resolved or not.
import { rectSegments } from "./drawn-shapes.mjs";
import { meshSource } from "./mesh-gradient.mjs";

const HANDLES = {
  leading: "leadingControlPoint",
  top: "topControlPoint",
  trailing: "trailingControlPoint",
  bottom: "bottomControlPoint",
};
const argumentsOf = (value) => value?.arguments ?? value;
const point = (value) => (Array.isArray(value) ? { x: value[0], y: value[1] } : value);

/** A `BezierPoint` with its handles, which stay on the point when they are not given. */
function bent(value) {
  const given = argumentsOf(value);
  const place = point(given.position);
  const handles = Object.entries(HANDLES).map(([name, label]) => [
    name,
    point(given[label] ?? place),
  ]);
  return { ...place, ...Object.fromEntries(handles) };
}

/** The mesh's drawing, or undefined when a part of it is not known. */
export function meshDrawing(given) {
  const named = given.locations ?? {};
  const places = argumentsOf(named);
  const curves = given.bezierPoints ?? places.bezierPoints;
  const points = curves ? curves.map(bent) : (given.points ?? places.points)?.map(point);
  const colors = given.colors ?? given.resolvedColors;
  if (!points || !colors) return;
  const source = meshSource({ ...given, points, colors });
  if (typeof source === "string") return;
  const path = { segments: rectSegments({ left: 0, top: 0, right: 1, bottom: 1 }) };
  const paint = { source, opacity: 1, blend: "source-over" };
  return {
    source: "swiftui-graphics-context",
    width: 1,
    height: 1,
    commands: [{ op: "fill", path, paint, fillRule: "nonzero" }],
  };
}
