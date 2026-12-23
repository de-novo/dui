// Connects popover support to the virtual task queue.
import { installPopoverInterfaces, installPopoverSupport } from '../popover.mjs';
import { define, window } from '../host/sandbox.mjs';
import { noteControlStateChange } from '../style/cssom-writes.mjs';
import { enqueueVirtualTask, virtualTimers } from '../time/virtual-tasks.mjs';

const hooksOf = (target) => ({
  enqueueTask: (callback) => enqueueVirtualTask(callback, { kind: 'popover-toggle', owner: target }),
  cancelTask: (id) => virtualTimers.delete(id),
  markVisibilityChanged: noteControlStateChange,
  defineGlobal: (name, value) => define(name, value, target),
});

export let popoverSupport;
export function installPopovers() {
  popoverSupport = installPopoverSupport(window, hooksOf(window));
}
/** Gives the elements of a frame their popovers. */
export function installFramePopovers(frame) {
  installPopoverInterfaces(frame, hooksOf(frame));
}
