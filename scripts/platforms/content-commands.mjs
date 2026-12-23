// Drawing around the element's own content, and recorded calls inside other calls. The
// recorder writes
//   Compose `ContentDrawScope.drawContent`: a `content` fact where the call stands
//   a painter above the children (Flutter `CustomPaint.foregroundPainter`) as a
//     `foreground` fact and one below the text (Flutter `RenderEditable.painter`) as a
//     `background` fact, both { facts }
//   a draw annotation on a text range (Compose `DrawAnnotation.drawBehind`, `drawOver`)
//     as `background` or `foreground` with { facts, bounds }: `bounds` are the boxes of the
//     range, one a line, and the facts of each start at its corner
//   Flutter `ShaderMaskLayer` as { rect, shader, blend }: the content with a paint over it
//     in one layer
//   calls recorded through another API inside a drawing (SwiftUI `withCGContext`, a Flutter
//     snapshot painter) as { facts }
// The order of the commands is the order of painting, so `content` divides what lies under
// the content from what lies above it.
import { rectSegments } from "../../adapters/native-map/drawn-shapes.mjs";

const scope = (commands) => [{ op: "save" }, ...commands, { op: "restore" }];
const moved = ({ left, top }) => ({
  op: "transform",
  matrix: [1, 0, 0, 1, left, top],
});

/** Recorded calls of their own, drawn in each of the boxes when there are any. */
function calls(v, convert, unsupported, name) {
  if (!Array.isArray(v.facts))
    return [unsupported(name, "the calls inside it were not recorded")];
  if (!v.bounds) return scope(convert(v.facts));
  return v.bounds.flatMap((box, line) =>
    scope([moved(box), ...convert(v.lines?.[line] ?? v.facts)]),
  );
}

/** The commands of a fact about the element's content, or undefined for another one. */
export function contentCommands(op, v, { convert, painted, unsupported }) {
  switch (op) {
    case "content":
      return [{ op: "content" }];
    case "background":
      return [
        ...calls(v, convert, unsupported, op),
        { op: "content", unlessDrawn: "later" },
      ];
    case "foreground":
      return [
        { op: "content", unlessDrawn: "before" },
        ...calls(v, convert, unsupported, op),
      ];
    case "calls":
      return calls(v, convert, unsupported, op);
    case "contentMask":
      return [
        { op: "beginLayer", opacity: 1, blend: "source-over" },
        { op: "content" },
        ...painted(
          { segments: rectSegments(v.rect) },
          { shader: v.shader, blend: v.blend ?? "modulate" },
        ),
        { op: "endLayer" },
      ];
    default:
      return undefined;
  }
}

/**
 * The commands with the content drawn once: where a call draws it, or else after the last
 * background and before the first foreground.
 */
export function placeContent(commands) {
  const drawn = commands.some(
    (command) => command.op === "content" && !command.unlessDrawn,
  );
  const last = commands.findLastIndex((c) => c.unlessDrawn === "later");
  const first = commands.findIndex((c) => c.unlessDrawn === "before");
  const chosen = drawn ? -1 : last >= 0 ? last : first;
  return commands.flatMap((command, at) => {
    if (!command.unlessDrawn) return [command];
    return at === chosen ? [{ op: "content" }] : [];
  });
}
