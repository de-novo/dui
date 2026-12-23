// Connects popover support to the virtual task queue.
import { installPopoverSupport } from '../popover.mjs';
import { define, window } from '../host/sandbox.mjs';
import { noteControlStateChange } from '../style/cssom-writes.mjs';
import { enqueueVirtualTask, virtualTimers } from '../time/virtual-tasks.mjs';

export let popoverSupport;
export function installPopovers() {
  popoverSupport = installPopoverSupport(window, {
    enqueueTask: (callback) => enqueueVirtualTask(callback, { kind: 'popover-toggle' }),
    cancelTask: (id) => virtualTimers.delete(id),
    markVisibilityChanged: noteControlStateChange,
    defineGlobal: define,
  });
}
