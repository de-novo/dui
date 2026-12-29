// Only the DOM host can resolve live FontFace objects and the CSS grammar.
// Collect all fields before touching the private WebAssembly buffers.
import type { fontGrammars } from "../worker-rules.mts";
export type Descriptor = keyof typeof fontGrammars | "unicodeRange";
import { fontDescriptors, putUnits, rules } from "../worker-rules.mts";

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
