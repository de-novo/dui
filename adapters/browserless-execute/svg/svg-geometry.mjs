// SVG bounding boxes and transforms.
import { window } from '../host/sandbox.mjs';
import { rectObject } from '../layout/measured-geometry.mjs';
import { recordDeterministicMeasurement } from '../layout/reads.mjs';
import { deterministicTextWidth, measurementFontSize } from '../text/deterministic-text.mjs';

export function rectFrom(x, y, widthValue, heightValue) {
  return {
    x,
    y,
    width: widthValue,
    height: heightValue,
    top: y,
    right: x + widthValue,
    bottom: y + heightValue,
    left: x,
  };
}
function unionSvgRect(left, right) {
  if (!right || ![right.x, right.y, right.width, right.height].every(Number.isFinite)) return left;
  if (!left) return { ...right };
  const x = Math.min(left.x, right.x);
  const y = Math.min(left.y, right.y);
  return rectFrom(
    x,
    y,
    Math.max(left.x + left.width, right.x + right.width) - x,
    Math.max(left.y + left.height, right.y + right.height) - y,
  );
}
function multiplySvgMatrix(left, right) {
  return {
    a: left.a * right.a + left.c * right.b,
    b: left.b * right.a + left.d * right.b,
    c: left.a * right.c + left.c * right.d,
    d: left.b * right.c + left.d * right.d,
    e: left.a * right.e + left.c * right.f + left.e,
    f: left.b * right.e + left.d * right.f + left.f,
  };
}
function svgTransformMatrix(element) {
  let matrix = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
  const text = element.getAttribute("transform") ?? "";
  for (const match of text.matchAll(/(matrix|translate|scale|rotate)\(([^)]*)\)/g)) {
    const values = match[2]
      .split(/[\s,]+/)
      .filter(Boolean)
      .map(Number);
    let next = null;
    if (match[1] === "matrix" && values.length >= 6)
      next = { a: values[0], b: values[1], c: values[2], d: values[3], e: values[4], f: values[5] };
    if (match[1] === "translate")
      next = { a: 1, b: 0, c: 0, d: 1, e: values[0] || 0, f: values[1] || 0 };
    if (match[1] === "scale")
      next = { a: values[0] ?? 1, b: 0, c: 0, d: values[1] ?? values[0] ?? 1, e: 0, f: 0 };
    if (match[1] === "rotate") {
      const angle = ((values[0] || 0) * Math.PI) / 180;
      const cos = Math.cos(angle);
      const sin = Math.sin(angle);
      next = { a: cos, b: sin, c: -sin, d: cos, e: 0, f: 0 };
      if (values.length >= 3) {
        const [cx, cy] = [values[1], values[2]];
        next = multiplySvgMatrix(
          multiplySvgMatrix({ a: 1, b: 0, c: 0, d: 1, e: cx, f: cy }, next),
          { a: 1, b: 0, c: 0, d: 1, e: -cx, f: -cy },
        );
      }
    }
    if (next) matrix = multiplySvgMatrix(matrix, next);
  }
  return matrix;
}
function transformSvgRect(rect, matrix) {
  const points = [
    [rect.x, rect.y],
    [rect.x + rect.width, rect.y],
    [rect.x, rect.y + rect.height],
    [rect.x + rect.width, rect.y + rect.height],
  ].map(([x, y]) => [
    matrix.a * x + matrix.c * y + matrix.e,
    matrix.b * x + matrix.d * y + matrix.f,
  ]);
  const xs = points.map((point) => point[0]);
  const ys = points.map((point) => point[1]);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return rectFrom(x, y, Math.max(...xs) - x, Math.max(...ys) - y);
}
function svgNumber(element, name, fallback = 0) {
  const value = Number.parseFloat(element.getAttribute(name) ?? "");
  return Number.isFinite(value) ? value : fallback;
}
function svgTextBBox(element) {
  // A single text run may be wrapped in positioning tspans. Resolve its
  // absolute origin from outer to inner before applying the baseline. Mixed
  // inline runs still use the aggregate estimate, not independent origins.
  let x = svgNumber(element, "x"), y = svgNumber(element, "y");
  let fontSize = measurementFontSize(element);
  let baseline = element.getAttribute("dominant-baseline");
  let anchor = element.getAttribute("text-anchor");
  let run = element;
  for (let depth = 0; depth < 32 && run.childNodes.length === 1; depth++) {
    const span = run.firstChild;
    if (span.localName !== "tspan") break;
    run = span;
    x = svgNumber(span, "x", x);
    y = svgNumber(span, "y", y);
    if (span.hasAttribute("font-size")) fontSize = measurementFontSize(span);
    baseline = span.getAttribute("dominant-baseline") ?? baseline;
    anchor = span.getAttribute("text-anchor") ?? anchor;
  }
  const widthValue = deterministicTextWidth(element.textContent ?? "", fontSize);
  const height = fontSize * 1.2;
  x -= anchor === "middle" ? widthValue / 2 : anchor === "end" ? widthValue : 0;
  y -= baseline === "central" ? height / 2 : fontSize;
  return rectFrom(x, y, widthValue, height);
}
// SVG path data stores just one coordinate for H and V. Resolve endpoints
// in the current user space, including repeated arguments and relative moves.
function straightPathBounds(source) {
  const token = /[MmLlHhVvZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/gy;
  let offset = 0, command, x = 0, y = 0, startX = 0, startY = 0, bounds = null;
  function next() {
    while (offset < source.length && /[\s,]/.test(source[offset])) offset++;
    token.lastIndex = offset;
    const part = token.exec(source);
    if (part) offset = token.lastIndex;
    return part?.[0];
  }
  for (;;) {
    let value = next();
    if (value === undefined) return offset === source.length ? bounds : null;
    if (/^[a-z]$/i.test(value)) {
      command = value;
      if (!bounds && !/^[Mm]$/.test(command)) return null;
      if (command === 'z' || command === 'Z') {
        x = startX;
        y = startY;
        command = undefined;
        continue;
      }
      value = next();
    }
    if (!command || !Number.isFinite(Number(value))) return null;
    const relative = command === command.toLowerCase();
    const op = command.toUpperCase();
    if (op !== 'V') x = (relative ? x : 0) + Number(value);
    if (op !== 'H') y = (relative ? y : 0) + Number(op === 'V' ? value : next());
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
    if (op === 'M') {
      startX = x;
      startY = y;
      command = relative ? 'l' : 'L';
    }
    bounds = unionSvgRect(bounds, rectFrom(x, y, 0, 0));
  }
}
function svgShapeBBox(element) {
  const tag = element.localName;
  if (tag === "text" || tag === "tspan") return svgTextBBox(element);
  if (tag === "line") {
    const x = Math.min(svgNumber(element, "x1"), svgNumber(element, "x2"));
    const y = Math.min(svgNumber(element, "y1"), svgNumber(element, "y2"));
    return rectFrom(
      x,
      y,
      Math.abs(svgNumber(element, "x2") - svgNumber(element, "x1")),
      Math.abs(svgNumber(element, "y2") - svgNumber(element, "y1")),
    );
  }
  if (tag === "rect" || tag === "image" || tag === "svg")
    return rectFrom(
      svgNumber(element, "x"),
      svgNumber(element, "y"),
      Math.max(0, svgNumber(element, "width")),
      Math.max(0, svgNumber(element, "height")),
    );
  if (tag === "circle")
    return rectFrom(
      svgNumber(element, "cx") - svgNumber(element, "r"),
      svgNumber(element, "cy") - svgNumber(element, "r"),
      svgNumber(element, "r") * 2,
      svgNumber(element, "r") * 2,
    );
  if (tag === "ellipse")
    return rectFrom(
      svgNumber(element, "cx") - svgNumber(element, "rx"),
      svgNumber(element, "cy") - svgNumber(element, "ry"),
      svgNumber(element, "rx") * 2,
      svgNumber(element, "ry") * 2,
    );
  if (tag === "path" || tag === "polygon" || tag === "polyline") {
    const source =
      tag === "path" ? (element.getAttribute("d") ?? "") : (element.getAttribute("points") ?? "");
    if (tag === 'path') {
      const bounds = straightPathBounds(source);
      if (bounds) return bounds;
    }
    const values = source.match(/-?(?:[0-9]*\.)?[0-9]+(?:e[-+]?[0-9]+)?/gi)?.map(Number) ?? [];
    let rect = null;
    for (let index = 0; index + 1 < values.length; index += 2) {
      rect = unionSvgRect(rect, rectFrom(values[index], values[index + 1], 0, 0));
    }
    return rect;
  }
  return null;
}
function svgBBoxLocal(element, depth = 0) {
  if (depth > 64) return null;
  let rect = svgShapeBBox(element);
  if (!["text", "tspan"].includes(element.localName)) {
    for (const child of element.children)
      rect = unionSvgRect(rect, svgBBoxWithTransform(child, depth + 1));
  }
  return rect ?? rectFrom(0, 0, 0, 0);
}
function svgBBoxWithTransform(element, depth = 0) {
  const rect = svgBBoxLocal(element, depth);
  return transformSvgRect(rect, svgTransformMatrix(element));
}
export function installSvgMeasurementBridge() {
  const prototype = window.SVGElement?.prototype;
  if (!prototype) return;
  Object.defineProperty(prototype, "getBBox", {
    configurable: true,
    writable: true,
    value() {
      const rect = svgBBoxLocal(this);
      recordDeterministicMeasurement(this, "getBBox", rect);
      return rectObject(rect.x, rect.y, rect.width, rect.height);
    },
  });
  Object.defineProperty(prototype, "getComputedTextLength", {
    configurable: true,
    writable: true,
    value() {
      const fontSize = measurementFontSize(this);
      const widthValue = deterministicTextWidth(this.textContent ?? "", fontSize);
      recordDeterministicMeasurement(
        this,
        "getComputedTextLength",
        rectFrom(0, 0, widthValue, fontSize * 1.2),
      );
      return widthValue;
    },
  });
  Object.defineProperty(prototype, "getSubStringLength", {
    configurable: true,
    writable: true,
    value(start = 0, length) {
      const text = this.textContent ?? "";
      const end = length === undefined ? text.length : start + Math.max(0, length);
      return deterministicTextWidth(text.slice(start, end), measurementFontSize(this));
    },
  });
}
