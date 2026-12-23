// The dialog close algorithm and the activation of one mapped dialog.
import { createHash } from 'node:crypto';
import { html } from '../host/artifacts.mjs';
import { documentScriptsMode } from '../host/options.mjs';
import { dom, window } from '../host/sandbox.mjs';
import { enqueueVirtualTask, virtualTimers } from '../time/virtual-tasks.mjs';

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
        if (!open.call(this)) return;
        this.dispatchEvent(closingToggle('beforetoggle'));
        if (!open.call(this)) return;
        // Coalesce only the pending toggle for this dialog. Each completed
        // close still dispatches its own event on the virtual task queue.
        const previous = pendingToggle.get(this);
        if (previous !== undefined) virtualTimers.delete(previous);
        pendingToggle.set(this, enqueueVirtualTask(() => {
          pendingToggle.delete(this);
          this.dispatchEvent(closingToggle('toggle'));
        }, dialogTask));
        this.removeAttribute('open');
        if (value !== undefined) this.returnValue = value;
        enqueueVirtualTask(() => this.dispatchEvent(new window.Event('close')), dialogTask);
      },
    });
  }
}

// Only an explicit, source-bound presentation edge can request activation.
// Dispatch the real control, never interpret its handler or infer an open state.
export function mappedDialogActivation(binding) {
  if (!documentScriptsMode || !binding) return null;
  if (createHash('sha256').update(html).digest('hex') !== binding.sha256) return null;
  const doc = window.document;
  const at = (element, offset) => {
    const location = dom.nodeLocation(element);
    return location && Buffer.byteLength(html.slice(0, location.startOffset)) === offset;
  };
  const target = doc.getElementById(binding.id);
  const triggers = [...doc.querySelectorAll('button[aria-controls]')].filter(button =>
    button.getAttribute('aria-controls') === binding.id && at(button, binding.trigger));
  if (!(target instanceof window.HTMLDialogElement) || target.open || !at(target, binding.target)
      || triggers.length !== 1 || [...doc.querySelectorAll('[id]')].filter(e => e.id === binding.id).length !== 1) return null;
  const [button] = triggers;
  let modal = false;
  let activated = false;
  let previous;
  const focusable = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex]';
  // Model only this document's single modal transition. Compositing, focus
  // traversal and inertness outside the dialog remain explicitly unverified.
  const nativeModal = typeof dialogPrototype.showModal === 'function';
  if (!nativeModal) {
    Object.defineProperty(dialogPrototype, 'showModal', {
      configurable: true, writable: true,
      value: function showModal() {
        if (this !== target || !this.isConnected || (this.open && !modal))
          throw new window.DOMException('Unsupported dialog state', 'InvalidStateError');
        if (this.open) return;
        const init = { oldState: 'closed', newState: 'open', cancelable: true };
        const event = typeof window.ToggleEvent === 'function' ? new window.ToggleEvent('beforetoggle', init)
          : Object.assign(new window.Event('beforetoggle', init), { oldState: 'closed', newState: 'open' });
        if (!this.dispatchEvent(event) || this.open || !this.isConnected) return;
        previous = doc.activeElement;
        this.open = true;
        modal = true;
        (this.querySelector('[autofocus]') ?? this.querySelector(focusable) ?? this).focus();
      },
    });
    target.addEventListener('close', () => {
      modal = false;
      if (previous?.isConnected) previous.focus();
    });
    doc.addEventListener('keydown', event => {
      if (modal && target.open && event.key === 'Escape' && !event.defaultPrevented &&
          target.dispatchEvent(new window.Event('cancel', { cancelable: true }))) target.close();
    });
    doc.addEventListener('click', event => {
      if (modal && target.open && !target.contains(event.target)) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    }, true);
  }
  return {
    activate() {
      if (target.open || !button.isConnected || button.disabled || button.closest('[inert],[hidden]') ||
          button.getAttribute('aria-controls') !== target.id) return;
      button.focus();
      button.click();
      activated = target.open && (nativeModal ? target.matches(':modal') : modal);
    },
    evidence() {
      return activated && target.open && target.isConnected && target.id === binding.id &&
        doc.getElementById(binding.id) === target ? binding : undefined;
    },
  };
}
