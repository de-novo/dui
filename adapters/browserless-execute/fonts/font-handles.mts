// Only the DOM host can resolve live FontFace objects and the CSS grammar.
// Collect all fields before touching the private WebAssembly buffers.
import type { fontGrammars } from "../worker-rules.mts";
export type Descriptor = keyof typeof fontGrammars | "unicodeRange";
import { fontDescriptors, measurement, putUnits, rules } from "../worker-rules.mts";
import { xpath } from "../host/paths.mts";
import { window } from "../host/sandbox.mjs";
import {
  noteNonFiniteLayoutAnswer,
  recordDeterministicMeasurement,
  recordMeasurementRead,
} from "../layout/past-reads.mts";
import { rectObject, unknownRect } from "../run/replay-access.mts";
export { rectObject as rectFrom };

const decoder = new TextDecoder();

export function readRange(raw: string, cssom = false) {
  putUnits(raw);
  const length = rules.dui_font_urange(cssom);
  if (!length) return null;
  return readFontText(length);
}

export function readFontText(length: number) {
  const address = rules.dui_font_text();
  return decoder.decode(new Uint8Array(rules.memory.buffer, address, length));
}

// Snapshot the page's descriptor dictionary before asking the host
// grammar to parse individual values. Only the live getters run here.
export function descriptorInputs(values: Record<string, unknown>) {
  const stretch = values.stretch;
  const width = stretch === undefined ? values.width : stretch;
  return fontDescriptors.map(([name, initial]) => {
    const value = name === "width" ? width : values[name];
    return [name as Descriptor, value ?? initial, initial] as const;
  });
}

interface Descriptors {
  width: string;
  weight: string;
  style: string;
}

interface Request extends Descriptors {
  families: readonly string[];
}

interface Entry extends Descriptors {
  family: string;
  unicodeRange: string;
  constructorErrorName?: string;
}

export function bindFontMatching<T extends object>(
  parse: (input: unknown) => Request,
  internals: WeakMap<T, Entry>,
) {
  return (set: { faces: Set<T> }, font: unknown, text: string) => {
    const request = parse(font);
    const strings = [text, request.style, request.width, request.weight, ...request.families];
    const fields = strings.map((s) => s.length);
    const handles: T[] = [];
    for (const handle of set.faces) {
      const face = internals.get(handle);
      if (!face) continue;
      const values = [
        face.family,
        face.width,
        face.style,
        face.weight,
        face.unicodeRange,
        face.constructorErrorName ?? "",
      ];
      fields.push(...values.map((s) => s.length));
      strings.push(...values);
      handles.push(handle);
    }
    putUnits(strings.join(""));
    const address = rules.dui_font_fields(fields.length);
    if (!address) throw new RangeError("Font descriptor buffer unavailable");
    new Uint32Array(rules.memory.buffer, address, fields.length).set(fields);
    const count = rules.dui_font_match(request.families.length);
    if (count === -2) throw new RangeError("Unresolved font descriptors");
    if (count < 0) return null;
    const indexes = rules.dui_font_indexes();
    const ids = new Uint32Array(rules.memory.buffer, indexes, count);
    return { faces: Array.from(ids, (i) => handles[i]) };
  };
}

export function deterministicTextWidth(
  text: unknown,
  fontSize = measurement.fonts.DEFAULT_PX,
  letterSpacing = 0,
) {
  putUnits(String(text ?? ""));
  return rules.dui_text_width(fontSize, letterSpacing);
}

export function parseCanvasFontSize(font: unknown) {
  putUnits(String(font ?? ""));
  const value = rules.dui_measure_canvas_font_size();
  return Number.isNaN(value) ? null : value;
}

export function parseCanvasLetterSpacing(spacing: unknown, fontSize: number) {
  putUnits(String(spacing ?? ""));
  const value = rules.dui_canvas_spacing(fontSize);
  return Number.isNaN(value) ? null : value;
}

export function measurementFontSize(element: Element) {
  putUnits(element.getAttribute("font-size") ?? "");
  const size = rules.dui_svg_font_size(false);
  if (!Number.isNaN(size)) return size;
  let computed = "";
  try {
    computed = window.getComputedStyle(element).fontSize;
  } catch {
    // An element need not have an available computed style.
  }
  putUnits(computed ?? "");
  return rules.dui_svg_font_size(true);
}

const { shapes } = measurement;
type SvgBox = [number, number, number, number];

// Copy each result before the next DOM access. A getter can ask for
// geometry recursively and overwrite the shared result buffer.
function svgBox(address: number): SvgBox | null {
  if (!address) return null;
  const [x, y, width, height] = new Float64Array(rules.memory.buffer, address, 4);
  return [x, y, width, height];
}

function svgNumber(node: Element, name: string, fallback = 0) {
  putUnits(node.getAttribute(name) ?? "");
  return rules.dui_svg_number(fallback);
}

function alignment(node: Element, previous: number) {
  const baseline = node.getAttribute("dominant-baseline");
  const anchor = node.getAttribute("text-anchor");
  putUnits(baseline ?? "");
  const flags = rules.dui_svg_alignment(previous, true, baseline !== null);
  putUnits(anchor ?? "");
  return rules.dui_svg_alignment(flags, false, anchor !== null);
}

function svgText(element: Element) {
  let node = element;
  let x = svgNumber(node, "x");
  let y = svgNumber(node, "y");
  let font = measurementFontSize(node);
  let flags = alignment(node, 0);
  for (let depth = 0; rules.dui_svg_depth(depth, true); depth++) {
    const count = node.childNodes.length;
    if (rules.dui_svg_span(count, false) !== shapes.FIRST_CHILD) break;
    const span = node.firstChild as Element | null;
    putUnits(span?.localName ?? "");
    if (rules.dui_svg_span(count, true) !== shapes.DESCEND) break;
    node = span!;
    x = svgNumber(node, "x", x);
    y = svgNumber(node, "y", y);
    if (node.hasAttribute("font-size")) font = measurementFontSize(node);
    flags = alignment(node, flags);
  }
  const width = deterministicTextWidth(element.textContent, font);
  return svgBox(rules.dui_svg_text(x, y, width, font, flags));
}

function svgShape(node: Element, kind: number) {
  const fields = measurement.attributes[kind];
  if (kind === shapes.PATH || kind === shapes.POINTS) {
    putUnits(node.getAttribute(fields[0]) ?? "");
    return svgBox(rules.dui_svg_shape(kind, 0, 0, 0, 0));
  }
  const [x, y, a, b = 0] = fields.map((name) => svgNumber(node, name));
  return svgBox(rules.dui_svg_shape(kind, x, y, a, b));
}

function svgBounds(node: Element, depth = 0): SvgBox | null {
  if (!rules.dui_svg_depth(depth, false)) return null;
  putUnits(node.localName);
  const kind = rules.dui_svg_kind();
  if (kind === shapes.TEXT) return svgText(node);
  let box = kind === shapes.CONTAINER ? undefined : svgShape(node, kind);
  if (box === null) return null;
  for (const child of node.children) {
    const bounds = svgBounds(child, depth + 1);
    if (!bounds) return null;
    putUnits(child.getAttribute("transform") ?? "");
    const [x = 0, y = 0, w = 0, h = 0] = box ?? [];
    box = svgBox(rules.dui_svg_child(!!box, x, y, w, h, ...bounds));
    if (!box) return null;
  }
  return box ?? svgBox(rules.dui_svg_shape(kind, 0, 0, 0, 0));
}

export function textMeasurementRect(width: number, font: number) {
  const box = svgBox(rules.dui_svg_text(0, font, width, font, 0));
  return box ? rectObject(...box) : unknownRect();
}

export function installSvgMeasurementBridge() {
  const prototype = window.SVGElement?.prototype;
  if (!prototype) return;
  Object.defineProperties(prototype, {
    getBBox: {
      configurable: true,
      writable: true,
      value(this: SVGElement) {
        const box = svgBounds(this);
        if (!box) {
          recordMeasurementRead(this, "getBBox", {
            key: xpath(this),
            pendingReason: measurement.unsupported,
          });
          noteNonFiniteLayoutAnswer(this, "getBBox");
          return unknownRect();
        }
        const rect = rectObject(...box);
        recordDeterministicMeasurement(this, "getBBox", rect);
        return rect;
      },
    },
    getComputedTextLength: {
      configurable: true,
      writable: true,
      value(this: SVGElement) {
        const font = measurementFontSize(this);
        const width = deterministicTextWidth(this.textContent, font);
        recordDeterministicMeasurement(
          this,
          "getComputedTextLength",
          textMeasurementRect(width, font),
        );
        return width;
      },
    },
    getSubStringLength: {
      configurable: true,
      writable: true,
      value(this: SVGElement, start = 0, length?: number) {
        const text = this.textContent ?? "";
        // Resolve application conversion hooks before writing the text.
        const count = +(length ?? 0);
        const first = +start;
        const font = measurementFontSize(this);
        putUnits(text);
        return rules.dui_svg_substring(font, first, count, length !== undefined);
      },
    },
  });
}
