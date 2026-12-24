// Compositing operators of a native canvas. In the model, as on the web canvas, `copy`, `clear`,
// `source-in`, `source-out`, `destination-in`, `destination-atop` and `modulate` also change what
// the shape does not cover. Core Graphics, SwiftUI and Skia change only what it covers, and at an edge the
// share of the pixel that it covers (measured on macOS 26 and with Flutter's Skia). So:
//   - `clear` removes the solid shape (`destination-out`), and `copy` then adds the shape
//     (`lighter`), which weighs both by the coverage, whatever the shape is; an opaque color
//     covers all there was, so `copy` is `source-over` then;
//   - the others are painted over the whole drawing in a clip to the shape;
//   - a picture covers its rectangle, so it is drawn in a clip to that.
import { rectSegments } from "../../adapters/native-map/drawn-shapes.mjs";

const BEYOND = new Set(["copy", "clear", "source-in", "source-out", "destination-in", "destination-atop", "modulate"]);
const DEPTH = { beginLayer: 1, endLayer: -1 };

const removed = (command) => ({
  ...command,
  paint: { ...command.paint, source: { kind: "color", color: "#000000ff" }, opacity: 1, blend: "destination-out" },
});

const inClip = (path, fillRule, command) => [{ op: "save" }, { op: "clip", path, fillRule }, command, { op: "restore" }];

const isOpaque = ({ source, opacity }) => opacity === 1 && source.kind === "color" && source.color.endsWith("ff");

function within(command, unsupported) {
  if (command.op === "image") {
    const { x, y, width, height, anchor } = command;
    if (anchor || width === undefined || height === undefined)
      return [unsupported("image", `the blend ${command.blend} of a picture without a recorded size is not modeled`)];
    return inClip({ segments: rectSegments({ left: x, top: y, right: x + width, bottom: y + height }) }, "nonzero", command);
  }
  const { blend, antialias } = command.paint;
  if (blend === "clear") return [removed(command)];
  if (blend === "copy" && isOpaque(command.paint)) return [{ ...command, paint: { ...command.paint, blend: "source-over" } }];
  if (blend === "copy") return [removed(command), { ...command, paint: { ...command.paint, blend: "lighter" } }];
  if (command.op !== "fill" || antialias === false)
    return [unsupported("paint", `the blend ${blend} of a ${command.op} is not modeled`)];
  const { path, fillRule } = command;
  return inClip(path, fillRule, { ...command, wholeDrawing: true });
}

/**
 * The commands of one recorded shape, text or picture with each operator kept to what the shape covers. What a
 * converter composites inside a layer of its own stays as it is.
 */
export function bounded(commands, unsupported) {
  let depth = 0;
  return commands.flatMap((command) => {
    depth += DEPTH[command.op] ?? 0;
    if (command.op === "beginLayer" && depth === 1 && BEYOND.has(command.blend))
      return [unsupported("paint", `the blend ${command.blend} of a layer is not modeled`), { ...command, blend: "source-over" }];
    return depth === 0 && BEYOND.has((command.paint ?? command).blend) ? within(command, unsupported) : [command];
  });
}
