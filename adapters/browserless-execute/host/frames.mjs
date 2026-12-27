// The windows of frames. The DOM engine creates them as the document grows, with timers of its own.
import windowFactory from 'jsdom/lib/jsdom/browser/Window.js';
import frameElement from 'jsdom/lib/jsdom/living/nodes/HTMLFrameElement-impl.js';
import { installBlobStreams } from '../dom/blob-streams.mjs';
import { installInnerOuterText } from '../dom/inner-text.mjs';
import { installFramePopovers } from '../dom/popover-host.mjs';
import { installImages } from '../images/image-loading.mjs';
import { installFrameGeometry } from '../layout/frame-geometry.mjs';
import { installFrameScrolling } from '../layout/scrolling.mjs';
import { timerCode } from '../scripts/timer-code.mjs';
import { installFocusFixup } from '../time/focus-fixup.mjs';
import { installFrameViewport } from '../style/viewport.mjs';
import { installPostMessage } from '../time/messages.mjs';
import { installScriptAnimations } from '../time/script-animations.mjs';
import { dropTimers, installTimers } from '../time/virtual-tasks.mjs';
import { fixFrameEventTimes } from './event-times.mjs';
import { bindParameters } from './parameters.mts';
import { installReflection } from './reflection.mts';
import { discardFrameWorkers, installDedicatedWorkers } from '../dedicated/worker.mts';
import { installPlatformNames } from './platform-names.mjs';
import { languageGlobals } from './realms.mjs';
import { define, window } from './sandbox.mjs';

// What this runtime put on the window of the document, before any script of the application ran.
const additions = new Map();
// Each frame has one of its own, because its answers depend on the size of the window.
const WINDOW_ONLY = new Set(['matchMedia']);
function collectAdditions() {
  for (const name of Object.getOwnPropertyNames(window)) {
    const { value } = Object.getOwnPropertyDescriptor(window, name);
    if (value !== undefined && !/^\d+$/.test(name) && !languageGlobals.has(name) && !WINDOW_ONLY.has(name)) additions.set(name, value);
  }
}

// Frames share the objects: an application that takes them from a frame gets the same records.
function installAdditions(frame) {
  for (const [name, value] of additions) if (!(name in frame)) define(name, value, frame);
}
// The requests of a frame. Their addresses are relative to its own document.
function installRequests(frame) {
  installDedicatedWorkers(frame);
  const absolute = (address) => {
    try { return new URL(`${address}`, frame.document.baseURI).href; } catch { return address; }
  };
  const isAddress = (input) => typeof input === 'string' || input instanceof window.URL || input instanceof frame.URL;
  const fetch = additions.get('fetch');
  define('fetch', (input, init) => fetch(isAddress(input) ? absolute(input) : input, init), frame);
  define('XMLHttpRequest', class XMLHttpRequest extends additions.get('XMLHttpRequest') {
    open(method, address, ...rest) { return super.open(method, absolute(address), ...rest); }
  }, frame);
  define('WebSocket', additions.get('WebSocket'), frame);
}

// What this runtime adds to the interfaces of elements. Each window has interfaces of its own.
function installElementAdditions(frame) {
  installReflection(frame);
  installInnerOuterText(frame);
  installFramePopovers(frame);
  installScriptAnimations(frame);
  installFrameScrolling(frame);
  installFrameGeometry(frame);
  installImages(frame);
}

function prepareFrame(frame) {
  bindParameters(frame);
  installTimers(frame, timerCode(frame));
  installFocusFixup(frame);
  installPostMessage(frame);
  installFrameViewport(frame);
  installElementAdditions(frame);
  installAdditions(frame);
  installRequests(frame);
  installBlobStreams(frame);
  const { close } = frame;
  frame.close = () => {
    discardFrameWorkers(frame);
    close();
    dropTimers(frame);
  };
  fixFrameEventTimes(frame);
  installPlatformNames(frame);
}
function prepareFramesOf(parent) {
  for (let index = 0; index < parent.length; index += 1) {
    prepareFrame(parent[index]);
    prepareFramesOf(parent[index]);
  }
}

/** Gives every frame of the document, now and later, the timers, the names and the additions of its window. */
export function installFrames() {
  // Removing a frame discards its document even when application code
  // replaces Window.close. Also handle a new document in the same element.
  const prototype = frameElement.implementation.prototype;
  const { _removingSteps, _attributeChangeSteps } = prototype;
  prototype._removingSteps = function (...args) {
    if (this.contentWindow) discardFrameWorkers(this.contentWindow);
    return Reflect.apply(_removingSteps, this, args);
  };
  prototype._attributeChangeSteps = function (...args) {
    const old = this.contentWindow;
    const result = Reflect.apply(_attributeChangeSteps, this, args);
    if (old && this.contentWindow !== old) discardFrameWorkers(old);
    return result;
  };
  bindParameters(window);
  collectAdditions();
  prepareFramesOf(window);
  const { createWindow } = windowFactory;
  windowFactory.createWindow = (options) => {
    const created = createWindow(options);
    prepareFrame(created._globalProxy);
    return created;
  };
}
