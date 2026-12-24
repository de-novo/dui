// Android's PathInterpolator does not follow its curve: it reads a table of points in straight
// lines, which `Path.approximate` makes in 32-bit floats. Each cubic of the path is halved in its
// time until the middle point is within the allowed error of the line between the ends. Until a
// check has once found it too far, the point a quarter of the way is checked too, which keeps an
// S shape from passing as a line. The facts are from frameworks/base libs/hwui/jni/Path.cpp
// (https://android.googlesource.com/platform/frameworks/base/+/main/libs/hwui/jni/Path.cpp) and
// PathInterpolator.java; the code is dui's own.
const f = Math.fround;

/** One coordinate of a cubic at `t`, in floats as the platform computes it. */
function coordinate(t, p0, p1, p2, p3) {
  const rest = f(1 - t);
  const restSquared = f(rest * rest);
  const restCubed = f(restSquared * rest);
  const tSquared = f(t * t);
  const tCubed = f(tSquared * t);
  const terms = [f(restCubed * p0), f(f(f(3 * restSquared) * t) * p1), f(f(f(3 * rest) * tSquared) * p2), f(tCubed * p3)];
  return terms.reduce((sum, term) => f(sum + term));
}

/** One coordinate of a quadratic curve at `t`. */
function quadratic(t, p0, p1, p2) {
  const rest = f(1 - t);
  return f(f(rest * f(f(rest * p0) + f(t * p1))) + f(t * f(f(rest * p1) + f(t * p2))));
}

const pointOf = (curve, t) => [0, 1].map((axis) => (curve.length === 4 ? coordinate : quadratic)(t, ...curve.map((point) => point[axis])));

/** The middle of the time between two entries, and whether it lies too far from their line. */
function halve(cubic, [t0, p0], [t1, p1], errorSquared) {
  const middle = f(f(t1 + t0) / 2);
  const point = pointOf(cubic, middle);
  const [dx, dy] = [0, 1].map((axis) => f(point[axis] - f(f(p1[axis] + p0[axis]) / 2)));
  return { entry: [middle, point], far: f(f(dx * dx) + f(dy * dy)) > errorSquared };
}

/** The points of one cubic `[p0, p1, p2, p3]` or quadratic curve `[p0, p1, p2]`. */
function curvePoints(cubic, errorSquared) {
  const entries = [[0, pointOf(cubic, 0)], [1, pointOf(cubic, 1)]];
  let checkQuarter = cubic.length === 4;
  for (let index = 0; index + 1 < entries.length; index++) {
    for (;;) {
      const half = halve(cubic, entries[index], entries[index + 1], errorSquared);
      let far = half.far;
      if (!far && checkQuarter) {
        far = halve(cubic, entries[index], half.entry, errorSquared).far;
        if (far) checkQuarter = false;
      }
      if (!far) break;
      entries.splice(index + 1, 0, half.entry);
    }
  }
  return entries.map(([, point]) => point);
}

/** The easing of a path from (0, 0) through cubics `[x1, y1, x2, y2, x, y]`, quadratic curves
 * `[x1, y1, x, y]` or lines `[x, y]` to (1, 1), as the table that PathInterpolator reads with an error of `near`. */
export function approximated(segments, near) {
  const errorSquared = f(f(near) * f(near));
  let start = [0, 0];
  const points = [[0, 0]];
  for (const segment of segments) {
    const controls = Array.from({ length: segment.length / 2 }, (_, index) => segment.slice(2 * index, 2 * index + 2));
    // A line adds its end alone.
    if (controls.length === 1) points.push(controls[0].map(f));
    else points.push(...curvePoints([start, ...controls].map((point) => point.map(f)), errorSquared));
    start = controls.at(-1);
  }
  // The same point twice is one point of the table.
  const kept = points.filter((point, index) => index === 0 || point[0] !== points[index - 1][0] || point[1] !== points[index - 1][1]);
  return { kind: "points", points: kept.map(([input, output]) => ({ input, output })) };
}
