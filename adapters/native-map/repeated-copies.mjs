// The step between the copies of a replicator layer: `CAReplicatorLayer.instanceTransform`,
// "the matrix applied to instance k-1 to produce instance k", "relative to the center of the
// replicator layer" (CAReplicatorLayer.h). The model's step is a move, a clockwise turn and a
// uniform scale around the center of the box, so only a matrix of that form converts; one
// with a skew, an uneven scale, a mirror or a depth stays unresolved.

const EPSILON = 1e-6;
const near = (a, b) => Math.abs(a - b) <= EPSILON;
const short = (n) => Number(n.toFixed(6)) + 0;

// A CATransform3D in row order (m11 … m44), which maps a row vector `p` to `p * M`: the
// first two rows hold the turn and the scale, the last row the move.
function decompose(value, yAxis) {
  if (!Array.isArray(value) || value.length !== 16 || !value.every(Number.isFinite)) return;
  const [a, b, m13, m14, c, d, m23, m24, m31, m32, m33, m34, x, y, m43, m44] = value;
  const flat = [m13, m14, m23, m24, m31, m32, m34, m43].every((n) => near(n, 0));
  if (!flat || !near(m33, 1) || !near(m44, 1)) return;
  // A turn with a uniform scale: `[s cos, s sin; -s sin, s cos]`.
  if (!near(c, -b) || !near(d, a)) return;
  const scale = Math.hypot(a, b);
  if (!(scale > EPSILON)) return;
  // With the y axis down a positive angle turns clockwise, as the model's turn does.
  const down = yAxis === "down";
  const degrees = (Math.atan2(b, a) * 180) / Math.PI;
  return {
    x: short(x),
    y: short(down ? y : -y),
    turn: short(down ? degrees : -degrees),
    scale: short(scale),
  };
}

/** One part of the step: `x` or `y` as a length in points, `turn` or `scale` as a number. */
export function replicatorStep(value, unit, { aspect, yAxis }) {
  if (unit !== undefined) return;
  const step = decompose(value, yAxis);
  if (!step) return;
  if (aspect === "x" || aspect === "y") return { kind: "length", value: step[aspect], unit: "dp" };
  return { kind: "number", value: step[aspect] };
}
