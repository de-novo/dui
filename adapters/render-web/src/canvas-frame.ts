// Also embedded as a standalone function in render-page's classic script.
// Archive data is untrusted. Draw privately and publish only a complete replay.
export function replayCanvasFrame(
  doc: Document,
  props: Record<string, { kind: string; value?: unknown }> | undefined,
  budget: { remaining: number },
): HTMLCanvasElement | undefined {
  const status = props?.["data-dui-canvas-status"];
  const evidence = props?.["data-dui-canvas-frame"];
  if (
    status?.kind !== "literal" ||
    status.value !== "recorded" ||
    evidence?.kind !== "literal" ||
    !evidence.value ||
    budget.remaining <= 0
  )
    return;
  type Frame = {
    version: number;
    width: number;
    height: number;
    commands: unknown[];
  };
  const frame = evidence.value as Frame;
  let remainingCommands = 4096;
  let sourcePixels = 4194304;
  let copies = 8;
  budget.remaining--;
  const numeric = (x: unknown): x is number =>
    typeof x === "number" && Number.isFinite(x) && Math.abs(x) <= 65536;
  const arities = new Map<string, number>([
    ["save", 0],
    ["restore", 0],
    ["beginPath", 0],
    ["closePath", 0],
    ["stroke", 0],
    ["moveTo", 2],
    ["lineTo", 2],
    ["rect", 4],
    ["fillRect", 4],
    ["clearRect", 4],
    ["strokeRect", 4],
    ["arcTo", 5],
    ["quadraticCurveTo", 4],
    ["bezierCurveTo", 6],
    ["setTransform", 6],
  ]);
  const choices = new Map<string, string[]>([
    ["lineCap", ["butt", "round", "square"]],
    ["lineJoin", ["round", "bevel", "miter"]],
    ["textAlign", ["start", "end", "left", "right", "center"]],
    ["textBaseline", ["top", "hanging", "middle", "alphabetic", "ideographic", "bottom"]],
    ["direction", ["inherit", "ltr", "rtl"]],
    ["fontKerning", ["auto", "normal", "none"]],
    ["imageSmoothingQuality", ["low", "medium", "high"]],
  ]);
  function style(key: unknown, value: unknown) {
    if (typeof key !== "string") return false;
    if (numeric(value)) {
      if (key === "globalAlpha") return value >= 0 && value <= 1;
      return (
        key === "lineDashOffset" || ((key === "lineWidth" || key === "miterLimit") && value > 0)
      );
    }
    if (key === "imageSmoothingEnabled") return typeof value === "boolean";
    if (
      typeof value !== "string" ||
      value.length > 256 ||
      /[\\;{}]|url\s*\(|var\s*\(|currentcolor/i.test(value)
    )
      return false;
    if (key === "fillStyle" || key === "strokeStyle" || key === "shadowColor")
      return (
        /^(?:#[0-9a-f]{3,8}|[a-z]+|(?:rgba?|hsla?)\([\d.,+% /-]+\))$/i.test(value.trim()) &&
        CSS.supports("color", value) &&
        !/^(inherit|initial|unset|revert)$/i.test(value.trim())
      );
    if (key === "font")
      return !/[()]/.test(value) && /\dpx\s/i.test(value) && CSS.supports("font", value);
    if (key === "letterSpacing" || key === "wordSpacing") return /^-?\d+(\.\d+)?px$/.test(value);
    return choices.get(key)?.includes(value) === true;
  }
  function paint(data: Frame, source: boolean): HTMLCanvasElement | undefined {
    const { version, width, height, commands } = data;
    if (
      (version !== 1 && version !== 2) ||
      !Number.isInteger(width) ||
      !Number.isInteger(height) ||
      width < 1 ||
      height < 1 ||
      width > 4096 ||
      height > 4096 ||
      width * height > 4194304 ||
      !Array.isArray(commands) ||
      commands.length > remainingCommands
    )
      return;
    remainingCommands -= commands.length;
    if (source && (--copies < 0 || (sourcePixels -= width * height) < 0)) return;
    const canvas = doc.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    let depth = 0;
    let painted = false;
    let path: Path2D | undefined;
    const segments = new Set([
      "moveTo",
      "lineTo",
      "rect",
      "quadraticCurveTo",
      "bezierCurveTo",
      "arcTo",
      "arc",
      "ellipse",
      "closePath",
    ]);
    for (const command of commands) {
      if (!Array.isArray(command) || !command.length || command.length > 33) return;
      const [op, ...args] = command;
      if (typeof op !== "string") return;
      if (op === "path2D" && !path && !args.length) {
        path = new Path2D();
        continue;
      }
      if (path && !args.length && (op === "strokePath" || op === "fillPath" || op === "clipPath")) {
        if (op === "strokePath") ctx.stroke(path);
        else if (op === "fillPath") ctx.fill(path);
        else ctx.clip(path);
        painted ||= op !== "clipPath";
        path = undefined;
        continue;
      }
      if (path && !segments.has(op)) return;
      if (op === "gradient" && version === 2) {
        const [key, kind, coords, stops] = args;
        if (
          args.length !== 4 ||
          (key !== "fillStyle" && key !== "strokeStyle") ||
          !Array.isArray(coords) ||
          !coords.every(numeric) ||
          !Array.isArray(stops) ||
          stops.length > 32
        )
          return;
        const [a, b, c, d, e, f] = coords;
        let gradient: CanvasGradient;
        if (kind === "linear" && coords.length === 4)
          gradient = ctx.createLinearGradient(a, b, c, d);
        else if (kind === "radial" && coords.length === 6 && c >= 0 && f >= 0)
          gradient = ctx.createRadialGradient(a, b, c, d, e, f);
        else if (kind === "conic" && coords.length === 3)
          gradient = ctx.createConicGradient(a, b, c);
        else return;
        for (const stop of stops) {
          if (
            !Array.isArray(stop) ||
            stop.length !== 2 ||
            !numeric(stop[0]) ||
            stop[0] < 0 ||
            stop[0] > 1 ||
            !style(key, stop[1])
          )
            return;
          gradient.addColorStop(stop[0], stop[1]);
        }
        if (key === "fillStyle") ctx.fillStyle = gradient;
        else ctx.strokeStyle = gradient;
        continue;
      }
      if (op === "drawImage" && version === 2 && !source) {
        const [snapshot, ...rect] = args;
        if (
          !snapshot ||
          typeof snapshot !== "object" ||
          ![2, 4, 8].includes(rect.length) ||
          !rect.every(numeric)
        )
          return;
        const image = paint(snapshot, true);
        if (!image) return;
        Reflect.apply(ctx.drawImage, ctx, [image, ...rect]);
        painted = true;
        continue;
      }
      if (op === "set") {
        if (args.length !== 2 || !style(args[0], args[1]) || !(args[0] in ctx)) return;
        Reflect.set(ctx, args[0], args[1]);
        continue;
      }
      if (op === "setLineDash") {
        if (!args.every(numeric) || args.some((v) => v < 0)) return;
        ctx.setLineDash(args);
        continue;
      }
      if (op === "arc" || op === "ellipse") {
        const n = op === "arc" ? 5 : 7;
        if (
          (args.length !== n && !(args.length === n + 1 && typeof args[n] === "boolean")) ||
          !args.slice(0, n).every(numeric) ||
          args[2] < 0 ||
          (op === "ellipse" && args[3] < 0)
        )
          return;
      } else if (op === "fill" || op === "clip") {
        if (args.length && !(args.length === 1 && (args[0] === "evenodd" || args[0] === "nonzero")))
          return;
      } else if (op === "fillText" || op === "strokeText") {
        if (
          typeof args[0] !== "string" ||
          args[0].length > 1024 ||
          args.length < 3 ||
          args.length > 4 ||
          !args.slice(1).every(numeric)
        )
          return;
      } else if (
        arities.get(op) !== args.length ||
        !args.every(numeric) ||
        (op === "arcTo" && args[4] < 0)
      )
        return;
      if ((op === "save" && ++depth > 64) || (op === "restore" && --depth < 0)) return;
      if (["fill", "fillRect", "fillText", "stroke", "strokeRect", "strokeText"].includes(op))
        painted = true;
      // Only the operations checked above reach this dispatch.
      Reflect.apply(Reflect.get(path ?? ctx, op), path ?? ctx, args);
    }
    if ((depth || path) && painted) return;
    return canvas;
  }
  try {
    if (new TextEncoder().encode(JSON.stringify(frame)).length > 131072) return;
    return paint(frame, false);
  } catch {
    return;
  }
}
