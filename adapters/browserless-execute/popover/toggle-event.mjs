// `ToggleEvent` and the task that fires `toggle` (HTML §6.12.1).
import { elementState } from './state.mjs';
import { retarget } from './tree.mjs';

const toggleEventData = new WeakMap();

export function installToggleEvent(window, defineGlobal) {
  if (typeof window.ToggleEvent === 'function') return;
  class SandboxToggleEvent extends window.Event {
    constructor(type, init = {}) {
      super(type, init);
      const source = init.source ?? null;
      if (source !== null && !(source instanceof window.Element)) {
        throw new TypeError("Failed to construct 'ToggleEvent': source is not an Element or null");
      }
      toggleEventData.set(this, {
        oldState: String(init.oldState ?? ''),
        newState: String(init.newState ?? ''),
        source,
      });
    }
    get oldState() {
      return toggleEventData.get(this)?.oldState ?? '';
    }
    get newState() {
      return toggleEventData.get(this)?.newState ?? '';
    }
    get source() {
      const data = toggleEventData.get(this);
      if (!data) return null;
      return retarget(data.source, this.currentTarget);
    }
  }
  Object.defineProperty(SandboxToggleEvent.prototype, Symbol.toStringTag, { value: 'ToggleEvent' });
  defineGlobal('ToggleEvent', SandboxToggleEvent);
}
export function createToggleEvent(window, type, init) {
  return new window.ToggleEvent(type, init);
}
export function queuePopoverToggleEventTask({ window, enqueueTask, cancelTask }, element, oldState, newState, source) {
  const state = elementState(element);
  if (state.toggleTaskTracker) {
    oldState = state.toggleTaskTracker.oldState;
    cancelTask(state.toggleTaskTracker.task);
    state.toggleTaskTracker = null;
  }
  let task = 0;
  task = enqueueTask(() => {
    if (state.toggleTaskTracker?.task === task) state.toggleTaskTracker = null;
    element.dispatchEvent(createToggleEvent(window, 'toggle', { oldState, newState, source }));
  });
  state.toggleTaskTracker = { task, oldState };
}
