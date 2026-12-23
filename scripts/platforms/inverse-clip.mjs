// Clips to the outside of a path: Compose and Android `ClipOp.Difference` and SwiftUI's
// `ClipOptions.inverse`. The model's clips keep the inside of a path, so an inverse clip
// is written with them, exactly:
//   - with the even-odd rule, the outside of a path is the inside of the path together
//     with a rectangle around the drawing, by the even-odd rule;
//   - with the nonzero rule, the outside is where the path winds 0 times. A rectangle
//     around the drawing wound k times together with the path winds k + w where the path
//     winds w, so the nonzero inside of it is where w is not -k. Intersecting those clips
//     for k from -K to K except 0, where K bounds how often the path can wind, leaves
//     where w is 0. Near an edge of the path only one of them has that edge; for the
//     others both sides are inside, so the edge is antialiased once.
// The rectangle must cover the drawing in the space of the clip, so a converter writes an
// inverse clip as a `clip` with `inverse: true` and `placeInverseClips` writes the clips
// once the transform of every command is known.

import { invert, mapInSpace } from "./command-space.mjs";

/** More windings than this make too many clips; such an inverse clip is reported. */
const MOST_WINDINGS = 32;

/** How many times at most a ray crosses the path, so how often it can wind. */
export function windingBound(path) {
  let bound = 0;
  for (const segment of path.segments) {
    switch (segment.kind) {
      case "move":
        // The closing line a fill adds to the subpath before it.
        bound += 1;
        break;
      case "line":
      case "close":
        bound += 1;
        break;
      case "quad":
        bound += 2;
        break;
      case "cubic":
        bound += 3;
        break;
      case "arc":
        bound +=
          2 * Math.ceil(Math.abs(segment.end - segment.start) / Math.PI) + 2;
        break;
      default:
        return Infinity;
    }
  }
  return bound;
}

/** A rectangle around the drawing in the space of `matrix`, wound `times` times. */
function around({ width, height }, matrix, times) {
  const back = invert(matrix);
  if (!back) return undefined;
  const [a, b, c, d, e, f] = back;
  const corners = [
    [-1, -1],
    [width + 1, -1],
    [width + 1, height + 1],
    [-1, height + 1],
  ].map(([x, y]) => [a * x + c * y + e, b * x + d * y + f]);
  const order = times < 0 ? [...corners].reverse() : corners;
  const segments = [];
  for (let turn = 0; turn < Math.abs(times); turn += 1)
    for (const [index, [x, y]] of order.entries())
      segments.push({
        kind: index === 0 && turn === 0 ? "move" : "line",
        x,
        y,
      });
  segments.push({ kind: "close" });
  return segments;
}

/** The clips that keep the outside of `path`, or the reason it cannot be written. */
function outside(path, fillRule, matrix, size) {
  const with_ = (times, rule) => {
    const rectangle = around(size, matrix, times);
    return (
      rectangle && {
        op: "clip",
        path: { segments: [...rectangle, ...path.segments] },
        fillRule: rule,
      }
    );
  };
  if (fillRule === "evenodd") {
    const clip = with_(1, "evenodd");
    return clip
      ? [clip]
      : "an inverse clip under a transform without an inverse";
  }
  const bound = windingBound(path);
  if (bound > MOST_WINDINGS)
    return "an inverse clip of a path this long is not modeled";
  const clips = [];
  for (let k = 1; k <= bound; k += 1)
    clips.push(with_(k, "nonzero"), with_(-k, "nonzero"));
  return clips.every(Boolean)
    ? clips
    : "an inverse clip under a transform without an inverse";
}

/** The commands with each `clip` marked `inverse` written as clips the model has. */
export function placeInverseClips(commands, size) {
  return mapInSpace(commands, (command, matrix) => {
    if (command.op !== "clip" || !command.inverse) return [command];
    const clips = outside(command.path, command.fillRule, matrix, size);
    return typeof clips === "string"
      ? [{ op: "unsupported", name: "clip", reason: clips }]
      : clips;
  });
}

/**
 * The commands of a clip to the outside of `shape` (a path value as `shapeOf` reads it):
 * a path's own inverse clip, and for a union the inverse clips of both operands, since
 * the outside of a union is where both outsides meet.
 */
export function inverseClipCommands(shape, unsupported) {
  if (shape.kind === "path")
    return [
      { op: "clip", path: shape.path, fillRule: shape.fillRule, inverse: true },
    ];
  if (shape.kind === "combine" && shape.operation === "union")
    return [
      ...inverseClipCommands(shape.first, unsupported),
      ...inverseClipCommands(shape.second, unsupported),
    ];
  return [
    unsupported(
      "clipPath",
      "an inverse clip of a computed path other than a union is not modeled",
    ),
  ];
}
