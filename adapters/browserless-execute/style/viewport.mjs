// The viewport, the screen and the media features of the windows of this execution.
import { state } from '../host/artifacts.mjs';
import { height, width } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import { unknownFrameAnswer } from '../layout/reads.mjs';

export const preferredColorScheme = state.media?.['prefers-color-scheme'] === 'dark' ? 'dark' : 'light';
// Standalone probes use the same baseline as MediaEnvironment::default.
const selectedMedia = {
  'prefers-color-scheme': preferredColorScheme,
  'forced-colors': state.media?.['forced-colors'] ?? 'none',
  'prefers-contrast': state.media?.['prefers-contrast'] ?? 'no-preference',
  hover: state.media?.hover ?? 'hover',
  pointer: state.media?.pointer ?? 'fine',
  'prefers-reduced-motion': state.media?.['prefers-reduced-motion'] ?? 'no-preference',
};
const screenSize = { width, height };

function mediaArmMatches(arm, viewportSize) {
  const negate = /^not\s+/.test(arm);
  const q = arm.replace(/^(?:only|not)\s+/, '');
  let matches = !/^print(?:\s|$)/.test(q);
  for (const [, bound, device, axis, raw] of q.matchAll(/\(\s*(?:(min|max)-)?(device-)?(width|height)\s*:\s*(\d*\.?\d+)px\s*\)/g)) {
    const actual = (device ? screenSize : viewportSize)[axis];
    const px = Number(raw);
    matches &&= bound === 'min' ? actual >= px : bound === 'max' ? actual <= px : actual === px;
  }
  for (const [, feature, expected] of q.matchAll(/\(\s*(hover|pointer|prefers-reduced-motion|prefers-color-scheme|prefers-contrast|forced-colors)\s*(?::\s*([^()]*?))?\s*\)/g)) {
    const selected = selectedMedia[feature];
    matches &&= expected === undefined
      ? selected !== 'none' && selected !== 'no-preference'
      : selected === expected;
  }
  return negate ? !matches : matches;
}
function installMatchMedia(target, viewportSize) {
  define('matchMedia', (query) => {
    const matches = String(query).toLowerCase().split(',').some((arm) => mediaArmMatches(arm.trim(), viewportSize));
    return {
      media: query, matches, onchange: null,
      addEventListener() {}, removeEventListener() {},
      addListener() {}, removeListener() {}, dispatchEvent() { return false; },
    };
  }, target);
}
// The render-web verification profile emulates one screen of the requested
// dimensions. jsdom's zero-size Screen would disagree with the CSS cascade.
function installScreen(target) {
  Object.defineProperties(target.screen, {
    width: { value: width, configurable: true },
    height: { value: height, configurable: true },
  });
}

// Browser APIs jsdom deliberately does not implement. These are stubs, not answers:
// observers never fire unless application code explicitly invokes its own callback.
export function installViewportGlobals() {
  define('innerWidth', width);
  define('innerHeight', height);
  installScreen(window);
  if (!window.matchMedia) installMatchMedia(window, screenSize);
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
  installMatchMedia(frame, size);
}
