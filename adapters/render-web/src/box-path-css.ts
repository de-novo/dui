type Json = Record<string, any>;

/**
 * The CSS Shapes 2 `shape()` of a model `boxPath`: absolute commands whose coordinates are
 * lengths or percentages of the reference box. `length` writes one model length. A path
 * that does not start with a move has no `shape()` form.
 *
 * Self-contained: render-page embeds it in its classic script beside browser.js.
 */
export function boxPathCss(path: Json, length: (value: Json) => string): string | undefined {
  const segments: Json[] = path.segments ?? [];
  const [first, ...rest] = segments;
  if (first?.kind !== "move" || rest.length === 0) return undefined;
  const at = (x: Json, y: Json) => `${length(x)} ${length(y)}`;
  const commands = rest.map((segment) => {
    switch (segment.kind) {
      case "move":
        return `move to ${at(segment.x, segment.y)}`;
      case "line":
        return `line to ${at(segment.x, segment.y)}`;
      case "quadratic":
        return `curve to ${at(segment.x, segment.y)} with ${at(segment.x1, segment.y1)}`;
      case "cubic":
        return `curve to ${at(segment.x, segment.y)} with ${at(segment.x1, segment.y1)} / ${at(segment.x2, segment.y2)}`;
      case "arc": {
        const words = [`arc to ${at(segment.x, segment.y)} of ${at(segment.rx, segment.ry)}`];
        if (segment.sweep) words.push("cw");
        if (segment.largeArc) words.push("large");
        if (segment.rotation) words.push(`rotate ${segment.rotation}deg`);
        return words.join(" ");
      }
      default:
        return "close";
    }
  });
  const rule = path.fillRule ? `${path.fillRule} ` : "";
  return `shape(${rule}from ${at(first.x, first.y)}, ${commands.join(", ")})`;
}
