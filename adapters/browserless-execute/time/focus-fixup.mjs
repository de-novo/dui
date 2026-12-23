// Moves the focus away from an element that can no longer have it, with the next frame (HTML
// §8.1.7.3, update the rendering). The DOM engine does this after 16 ms of the host's time.
import focusing from 'jsdom/lib/jsdom/living/helpers/focusing.js';
import { window } from '../host/sandbox.mjs';
import { virtualNow } from './clock.mjs';

const FRAME_MS = 16;
// The time of the frame that checks each document. This is no task: nothing waits for it, and
// it makes no state of the page.
const dueTimes = new Map();

export function installFocusFixup(target = window) {
  const { _document: document } = target;
  target._requestFocusFixup = () => {
    if (!dueTimes.has(document)) dueTimes.set(document, virtualNow + FRAME_MS);
  };
}

/** Runs the checks of all frames up to `time`, and tells whether one moved the focus. */
export function runFocusFixups(time) {
  let moved = false;
  for (const [document, due] of dueTimes) {
    if (due > time) continue;
    dueTimes.delete(document);
    if (document._isDestroyed) continue;
    const focused = document._lastFocusedElement;
    focusing.focusFixup(document);
    moved ||= document._lastFocusedElement !== focused;
  }
  return moved;
}
