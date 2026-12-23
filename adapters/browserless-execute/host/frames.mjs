// The windows of frames. The DOM engine creates them as the document grows, with timers of its own.
import windowFactory from 'jsdom/lib/jsdom/browser/Window.js';
import { installBlobStreams } from '../dom/blob-streams.mjs';
import { timerCode } from '../scripts/timer-code.mjs';
import { installFocusFixup } from '../time/focus-fixup.mjs';
import { installPostMessage } from '../time/messages.mjs';
import { dropTimers, installTimers } from '../time/virtual-tasks.mjs';
import { fixFrameEventTimes } from './event-times.mjs';
import { installPlatformNames } from './platform-names.mjs';
import { languageGlobals } from './realms.mjs';
import { define, window } from './sandbox.mjs';

// What this runtime put on the window of the document, before any script of the application ran.
const additions = new Map();
// Its answers depend on the size of the window, and the size of a frame is not known here.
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

function prepareFrame(frame) {
  installTimers(frame, timerCode(frame));
  installFocusFixup(frame);
  installPostMessage(frame);
  installAdditions(frame);
  installRequests(frame);
  installBlobStreams(frame);
  const { close } = frame;
  frame.close = () => {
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
  collectAdditions();
  prepareFramesOf(window);
  const { createWindow } = windowFactory;
  windowFactory.createWindow = (options) => {
    const created = createWindow(options);
    prepareFrame(created._globalProxy);
    return created;
  };
}
