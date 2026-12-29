// Connects popover support to the virtual task queue.
import { installPopoverInterfaces, installPopoverSupport } from '../popover.mts';
import { define, window } from '../host/sandbox.mjs';
import { noteControlStateChange } from '../style/cssom-writes.mjs';
import { enqueueVirtualTask, removeTask } from '../time/timer-arguments.mts';

const hooksOf = (target) => ({
  enqueueTask: (callback) => enqueueVirtualTask(callback, { kind: 'popover-toggle', owner: target }),
  cancelTask: (id) => removeTask(id),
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
