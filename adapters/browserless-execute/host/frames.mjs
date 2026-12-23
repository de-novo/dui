// The windows of frames. The DOM engine creates them as the document grows, with timers of its own.
import windowFactory from 'jsdom/lib/jsdom/browser/Window.js';
import { timerCode } from '../scripts/timer-code.mjs';
import { installFocusFixup } from '../time/focus-fixup.mjs';
import { dropTimers, installTimers } from '../time/virtual-tasks.mjs';
import { fixFrameEventTimes } from './event-times.mjs';
import { installPlatformNames } from './platform-names.mjs';
import { window } from './sandbox.mjs';

function prepareFrame(frame) {
  installTimers(frame, timerCode(frame));
  installFocusFixup(frame);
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

/** Gives every frame of the document, now and later, the timers and the names of its window. */
export function installFrames() {
  prepareFramesOf(window);
  const { createWindow } = windowFactory;
  windowFactory.createWindow = (options) => {
    const created = createWindow(options);
    prepareFrame(created._globalProxy);
    return created;
  };
}
