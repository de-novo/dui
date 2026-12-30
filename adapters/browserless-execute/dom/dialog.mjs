// The dialog close algorithm and the activation of one mapped dialog.
import { rules, dom as action } from '../worker-rules.mts';
import { html } from '../host/artifacts.mjs';
import { sha256Hex } from '../host/digest.mjs';
import { documentScriptsMode } from '../host/options.mts';
import { dom, window } from '../host/sandbox.mjs';
import { enqueueVirtualTask, removeTask } from '../time/timer-arguments.mts';

// The DOM reflects dialog.open but lacks the non-modal close algorithm.
// Closing an already closed dialog is common during initial rendering.
const dialogPrototype = window.HTMLDialogElement?.prototype;
export function installDialogClose() {
  if (dialogPrototype && typeof dialogPrototype.close !== 'function') {
    const open = Object.getOwnPropertyDescriptor(dialogPrototype, 'open').get;
    const values = new WeakMap();
    const pendingToggle = new WeakMap();
    const dialogTask = { kind: 'dialog' };
    function closingToggle(type) {
      const init = { oldState: 'open', newState: 'closed', source: null };
      return typeof window.ToggleEvent === 'function'
        ? new window.ToggleEvent(type, init)
        : Object.assign(new window.Event(type), init);
    }
    if (!('returnValue' in dialogPrototype)) {
      Object.defineProperty(dialogPrototype, 'returnValue', {
        configurable: true,
        enumerable: true,
        get() {
          open.call(this);
          return values.get(this) ?? '';
        },
        set(value) {
          open.call(this);
          values.set(this, `${value}`);
        },
      });
    }
    Object.defineProperty(dialogPrototype, 'close', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function close(result = undefined) {
        const value = result === undefined ? undefined : `${result}`;
        if (rules.dui_dialog_close(open.call(this), false, false) !== action.DIALOG_BEFORE) return;
        this.dispatchEvent(closingToggle('beforetoggle'));
        // Coalesce only the pending toggle for this dialog. Each completed
        // close still dispatches its own event on the virtual task queue.
        const previous = pendingToggle.get(this);
        const step = rules.dui_dialog_close(open.call(this), true, previous !== undefined);
        if (step === action.DIALOG_IGNORE) return;
        if (step === action.DIALOG_REPLACE) removeTask(previous);
        pendingToggle.set(this, enqueueVirtualTask(() => {
          pendingToggle.delete(this);
          this.dispatchEvent(closingToggle('toggle'));
        }, dialogTask));
        this.removeAttribute('open');
        dom.markModal?.(this, false);
        if (value !== undefined) this.returnValue = value;
        enqueueVirtualTask(() => this.dispatchEvent(new window.Event('close')), dialogTask);
      },
    });
  }
}

// Only an explicit, source-bound presentation edge can request activation.
// Dispatch the real control, never interpret its handler or infer an open state.
export function mappedDialogActivation(binding) {
  if (!binding || !rules.dui_dialog_source(documentScriptsMode, sha256Hex(html) === binding.sha256)) return null;
  const doc = window.document;
  const at = (element, offset) => {
    const location = dom.nodeLocation(element);
    return location && Buffer.byteLength(html.slice(0, location.startOffset)) === offset;
  };
  const target = doc.getElementById(binding.id);
  const triggers = [...doc.querySelectorAll('button[aria-controls]')].filter(button =>
    button.getAttribute('aria-controls') === binding.id && at(button, binding.trigger));
  if (!rules.dui_dialog_binding(
    target instanceof window.HTMLDialogElement, !!target?.open, !!target && !!at(target, binding.target),
    triggers.length, [...doc.querySelectorAll('[id]')].filter(e => e.id === binding.id).length)) return null;
  const [button] = triggers;
  let previous;
  const focusable = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex]';
  // Model only this document's single modal transition. Compositing, focus
  // traversal and inertness outside the dialog remain explicitly unverified.
  const nativeModal = typeof dialogPrototype.showModal === 'function';
  if (!nativeModal) {
    Object.defineProperty(dialogPrototype, 'showModal', {
      configurable: true, writable: true,
      value: function showModal() {
        const step = rules.dui_dialog_show(this === target, this === target && this.isConnected, this === target && this.open);
        if (step === action.DIALOG_THROW)
          throw new window.DOMException('Unsupported dialog state', 'InvalidStateError');
        if (step !== action.DIALOG_BEFORE) return;
        const init = { oldState: 'closed', newState: 'open', cancelable: true };
        const event = typeof window.ToggleEvent === 'function' ? new window.ToggleEvent('beforetoggle', init)
          : Object.assign(new window.Event('beforetoggle', init), { oldState: 'closed', newState: 'open' });
        if (rules.dui_dialog_commit(this.dispatchEvent(event), this.open, this.isConnected) !== action.DIALOG_OPEN) return;
        previous = doc.activeElement;
        this.open = true;
        rules.dui_dialog_opened();
        // Only the DOM in Rust answers `:modal`.
        dom.markModal?.(this, true);
        (this.querySelector('[autofocus]') ?? this.querySelector(focusable) ?? this).focus();
      },
    });
    target.addEventListener('close', () => {
      if (rules.dui_dialog_closed(!!previous?.isConnected) === action.DIALOG_RESTORE) previous.focus();
    });
    doc.addEventListener('keydown', event => {
      if (rules.dui_dialog_modal() && rules.dui_dialog_event(target.open, false, false, event.key === 'Escape', event.defaultPrevented) === action.DIALOG_CANCEL &&
          target.dispatchEvent(new window.Event('cancel', { cancelable: true }))) target.close();
    });
    doc.addEventListener('click', event => {
      if (rules.dui_dialog_modal() && rules.dui_dialog_event(target.open, true, target.open && target.contains(event.target), false, false) === action.DIALOG_BLOCK) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    }, true);
  }
  return {
    activate() {
      if (!rules.dui_dialog_trigger(target.open, button.isConnected, button.disabled,
          !!button.closest('[inert],[hidden]'), button.getAttribute('aria-controls') === target.id)) return;
      button.focus();
      button.click();
      rules.dui_dialog_clicked(target.open, nativeModal, nativeModal && target.open && target.matches(':modal'));
    },
    evidence() {
      return rules.dui_dialog_activated() && rules.dui_dialog_evidence(target.open, target.isConnected, target.id === binding.id,
        doc.getElementById(binding.id) === target) ? binding : undefined;
    },
  };
}
