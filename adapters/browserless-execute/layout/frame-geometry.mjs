// Sizes and positions of the elements inside a frame, where the DOM engine answers zero. No layout
// of a frame exists here, so only an element outside its document has a known answer: no box.
import { NUMBER_PROPERTIES, rectObject, unknownRect } from './measured-geometry.mjs';
import { nodeConnected } from './box-lookups.mjs';
import { unknownFrameAnswer } from './reads.mjs';

function answer(element, api, withoutBox, unknown) {
  return nodeConnected.call(element) ? unknownFrameAnswer(element, api, unknown) : withoutBox;
}

/** Gives the elements of a frame geometry that says when it is unknown. */
export function installFrameGeometry(frame) {
  for (const { prototype } of [frame.Element, frame.HTMLElement]) {
    for (const [name, read] of Object.entries({
      getBoundingClientRect() { return answer(this, 'getBoundingClientRect', rectObject(0, 0, 0, 0), unknownRect()); },
      getClientRects() { return answer(this, 'getClientRects', [], [unknownRect()]); },
    })) Object.defineProperty(prototype, name, { configurable: true, writable: true, value: read });
    for (const name of NUMBER_PROPERTIES) {
      Object.defineProperty(prototype, name, {
        configurable: true,
        get() { return answer(this, name, 0, NaN); },
      });
    }
  }
}
