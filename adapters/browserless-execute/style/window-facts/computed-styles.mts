// A computed style is worked out when a property is read, with the size of the window of its element.
// @ts-expect-error jsdom ships no types for its own modules.
import resolver from "jsdom/lib/jsdom/living/css/resolve.js";
import { forWindow } from "./environment.mts";
import type { WindowSize } from "./environment.mts";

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
