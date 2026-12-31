// A computed style is worked out when a property is read, with the size of the window of its element.
// @ts-expect-error jsdom ships no types for its own modules.
import resolver from "jsdom/lib/jsdom/living/css/resolve.js";
import shorthands from "jsdom/lib/jsdom/living/css/properties/shorthands.js";
// @ts-expect-error jsdom ships no types for its own modules.
import styleStates from "jsdom/lib/jsdom/living/css/utils/style.js";
import { measurement, putUnits, readUnits, rules } from "../../worker-rules.mts";
import { forWindow } from "./environment.mts";
import type { WindowSize } from "./environment.mts";

// jsdom also writes the shorthands of drafts: `min-width` and `min-height` of 0 came back as
// `min-size: 0px`. Chrome 159 has none of these and keeps the single properties.
for (const name of [
  "border-block-end-radius",
  "border-block-start-radius",
  "border-bottom-radius",
  "border-inline-end-radius",
  "border-inline-start-radius",
  "border-left-radius",
  "border-right-radius",
  "border-top-radius",
  "caret",
  "max-size",
  "min-size",
  "text-spacing",
])
  shorthands.delete(name);

const frameSizes = new WeakMap<object, WindowSize>();

/** Computed styles in the document of this frame take the size of the frame. */
export function noteFrameSize(document: object, size: WindowSize) {
  frameSizes.set(document, size);
}

export function sizeStylesByWindow() {
  const { getResolvedPropertyValue } = resolver;
  resolver.getResolvedPropertyValue = (property: string, element: any) => {
    const owner = element.ownerDocument ?? element.element?.ownerDocument;
    const size = owner && frameSizes.get(owner);
    const read = () => getResolvedPropertyValue(property, element);
    return size ? forWindow(size, read) : read();
  };
}

// The engine creates its initial document before a window is available.
// Capture the unwrapped resolver here so a root lookup cannot re-enter
// the SVG presentation layer.
type EngineNode = {
  namespaceURI: string;
  _ownerDocument: { documentElement?: EngineNode };
  getAttributeNS(ns: null, property: string): string | null;
};
const resolvedProperty = resolver.getResolvedPropertyValue as (
  property: string,
  element: EngineNode,
) => string;
const svg = "http://www.w3.org/2000/svg";
const { fonts } = measurement;

function pixelValue(value: number, fallback: string) {
  const length = rules.dui_svg_pixels(value);
  return length ? readUnits(rules.dui_svg_pixel_text(), length) : fallback;
}

function inheritedSize(base: string, scale: number, fallback: string) {
  putUnits(base ?? "");
  return pixelValue(rules.dui_svg_font_base(scale), fallback);
}

export function installSvgFontSizes() {
  resolver.getResolvedPropertyValue = function (property: string, element: EngineNode) {
    const resolved = resolvedProperty(property, element);
    if (!rules.dui_svg_cascade(property === "font-size", !!resolved, element?.namespaceURI === svg))
      return resolved;
    const states = styleStates.getDocumentStyleState(element._ownerDocument).elements;
    let scale = 1;
    for (let node: EngineNode | null = element; ; node = resolver.getInheritanceParent(node)) {
      const declarations = states?.get(node)?.declared?.get(property);
      const step = rules.dui_svg_parent(
        node?.namespaceURI === svg,
        !!declarations,
        !!declarations?.length,
        scale,
      );
      if (step === fonts.BASE) return inheritedSize(resolved, scale, resolved);
      if (step !== fonts.ATTRIBUTE || !node) return resolved;
      const attribute = node.getAttributeNS(null, property);
      if (attribute === null) continue;
      putUnits(attribute);
      const kind = rules.dui_svg_presentation(scale);
      scale = rules.dui_svg_factor();
      if (kind === fonts.PIXELS) return pixelValue(scale, resolved);
      if (kind === fonts.ROOT) {
        const root = element._ownerDocument.documentElement;
        if (root?.namespaceURI !== "http://www.w3.org/1999/xhtml") return resolved;
        return inheritedSize(resolvedProperty(property, root), scale, resolved);
      }
      if (kind !== fonts.INHERIT) return resolved;
    }
  };
}

/** The update client needs the inset declarations before layout resolves auto sides. */
export function clientStyle(view: Window, element: Element): string {
  const { display, position, top, right, bottom, left, width, height } =
    view.getComputedStyle(element);
  return [display, position, top, right, bottom, left, width, height].join("\0");
}
