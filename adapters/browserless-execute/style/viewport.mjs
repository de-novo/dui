// The viewport, the screen and the media features of the windows of this execution.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { height, width } from '../host/options.mts';
import { define, window } from '../host/sandbox.mjs';
import { unknownFrameAnswer } from '../layout/past-reads.mts';
import { noteFrameSize } from './window-facts/computed-styles.mts';
import { mediaMatcher } from './window-facts/match-media.mts';
import { selectedMedia } from './window-facts/selected-media.mts';

// The render-web verification profile emulates one screen of the requested
// dimensions. jsdom's zero-size Screen would disagree with the CSS cascade.
function installScreen(target) {
  Object.defineProperties(target.screen, {
    width: { value: width, configurable: true },
    height: { value: height, configurable: true },
  });
}

// The media of an execution stay as they are: the listeners of `matchMedia` are never called.
export function installViewportGlobals() {
  define('innerWidth', width);
  define('innerHeight', height);
  installScreen(window);
  define('matchMedia', mediaMatcher(window, { width, height }, selectedMedia));
}

// The content box of the element that holds a frame is the viewport of the frame (HTML §15.4.1).
function frameLength(frame, metric, sides) {
  const element = frame.frameElement;
  if (!element) return unknownFrameAnswer(undefined, metric, NaN);
  const style = frame.parent.getComputedStyle(element);
  const padding = sides.map((side) => style.getPropertyValue(`padding-${side}`) || '0px');
  if (!padding.every((value) => /^[\d.]+(px)?$/.test(value))) return unknownFrameAnswer(element, metric, NaN);
  return padding.reduce((length, value) => length - Number.parseFloat(value), element[metric]);
}
/** The size and the media of a frame, which a layout of the document around it gives. */
export function installFrameViewport(frame) {
  const size = {
    get width() { return frameLength(frame, 'clientWidth', ['left', 'right']); },
    get height() { return frameLength(frame, 'clientHeight', ['top', 'bottom']); },
  };
  Object.defineProperty(frame, 'innerWidth', { configurable: true, get: () => size.width });
  Object.defineProperty(frame, 'innerHeight', { configurable: true, get: () => size.height });
  installScreen(frame);
  noteFrameSize(idlUtils.implForWrapper(frame.document), size);
  define('matchMedia', mediaMatcher(frame, size, selectedMedia), frame);
}
