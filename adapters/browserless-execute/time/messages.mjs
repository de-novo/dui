// Posted messages and message ports on the virtual task queue.
import { define, window } from '../host/sandbox.mjs';
import { clone, installStructuredClone, receiver } from '../dedicated/messages.mts';
import { messages as op } from '../worker-rules.mts';
import {
  TASK_KIND_MESSAGE, TASK_PRIORITY_USER_VISIBLE, enqueueVirtualTask, runningMessageTarget,
} from './virtual-tasks.mjs';

// Posted messages are tasks on the same virtual event loop as timers. They are
// deliberately implemented here rather than bridged to Node's MessageChannel:
// host task ordering is nondeterministic relative to the virtual clock.
function normalizeTransferList(value) {
  if (value == null) return [];
  if (typeof value !== 'string' && typeof value[Symbol.iterator] === 'function') return Array.from(value);
  if (typeof value === 'object' && value.transfer !== undefined) return normalizeTransferList(value.transfer);
  return [];
}
export function cloneMessagePayload(message, transfer = [], target = window) {
  return receiver(target)(clone(window, message, transfer, false, op.WINDOW_CLONE));
}
export function enqueuePostedMessage(target, event, { owner, isCancelled = () => false } = {}) {
  enqueueVirtualTask(() => {
    if (!isCancelled()) target.dispatchEvent(event);
  }, {
    kind: TASK_KIND_MESSAGE,
    priority: TASK_PRIORITY_USER_VISIBLE,
    recurring: runningMessageTarget === target,
    messageTarget: target,
    owner,
  });
}

const messagePortConstructionToken = Symbol('sandbox-message-port');
const messagePortStates = new WeakMap();
function requireMessagePort(port) {
  const state = messagePortStates.get(port);
  if (!state) throw new TypeError("Illegal invocation");
  return state;
}
function messageEventForPort(packet) {
  return new window.MessageEvent('message', {
    data: packet.data,
    ports: packet.ports,
    origin: '',
    lastEventId: '',
    source: null,
  });
}
function enqueuePortMessage(port, packet) {
  enqueuePostedMessage(port, messageEventForPort(packet), { isCancelled: () => requireMessagePort(port).closed });
}
class SandboxMessagePort extends window.EventTarget {
  constructor(token) {
    if (token !== messagePortConstructionToken) throw new TypeError('Illegal constructor');
    super();
    messagePortStates.set(this, {
      entangled: null,
      started: false,
      closed: false,
      pending: [],
      onmessage: null,
      onmessageerror: null,
    });
  }
  postMessage(message, transferOrOptions) {
    const state = requireMessagePort(this);
    if (state.closed) return;
    const target = state.entangled;
    if (!target) return;
    const targetState = requireMessagePort(target);
    if (targetState.closed) return;
    const transfer = normalizeTransferList(transferOrOptions);
    const packet = {
      data: cloneMessagePayload(message, transfer),
      ports: [],
    };
    if (targetState.started) enqueuePortMessage(target, packet);
    else targetState.pending.push(packet);
  }
  start() {
    const state = requireMessagePort(this);
    if (state.closed || state.started) return;
    state.started = true;
    const pending = state.pending;
    state.pending = [];
    for (const packet of pending) enqueuePortMessage(this, packet);
  }
  close() {
    const state = requireMessagePort(this);
    if (state.closed) return;
    state.closed = true;
    state.pending = [];
    const other = state.entangled;
    state.entangled = null;
    if (other) {
      const otherState = messagePortStates.get(other);
      if (otherState?.entangled === this) otherState.entangled = null;
    }
  }
  get onmessage() {
    return requireMessagePort(this).onmessage;
  }
  set onmessage(handler) {
    const state = requireMessagePort(this);
    if (state.onmessage) this.removeEventListener('message', state.onmessage);
    state.onmessage = typeof handler === 'function' ? handler : null;
    if (state.onmessage) this.addEventListener('message', state.onmessage);
    this.start();
  }
  get onmessageerror() {
    return requireMessagePort(this).onmessageerror;
  }
  set onmessageerror(handler) {
    const state = requireMessagePort(this);
    if (state.onmessageerror) this.removeEventListener('messageerror', state.onmessageerror);
    state.onmessageerror = typeof handler === 'function' ? handler : null;
    if (state.onmessageerror) this.addEventListener('messageerror', state.onmessageerror);
  }
}
class SandboxMessageChannel {
  constructor() {
    const port1 = new SandboxMessagePort(messagePortConstructionToken);
    const port2 = new SandboxMessagePort(messagePortConstructionToken);
    messagePortStates.get(port1).entangled = port2;
    messagePortStates.get(port2).entangled = port1;
    Object.defineProperty(this, 'port1', { value: port1, enumerable: true });
    Object.defineProperty(this, 'port2', { value: port2, enumerable: true });
  }
}

function windowPostMessageSyntaxError() {
  return new window.DOMException(
    "Failed to execute 'postMessage' on 'Window': The target origin provided is invalid.",
    'SyntaxError',
  );
}
function originOf(target) {
  let owner = target;
  // A document without an address, about:blank or srcdoc, has the origin of the document around it.
  while (owner.location.protocol === 'about:' && owner.parent !== owner) owner = owner.parent;
  return owner.location.origin;
}
function targetOriginAndTransfer(targetOriginOrOptions, transfer) {
  if (targetOriginOrOptions === undefined) return ['/', transfer];
  if (targetOriginOrOptions !== null && typeof targetOriginOrOptions === 'object' && !Array.isArray(targetOriginOrOptions)) {
    return [String(targetOriginOrOptions.targetOrigin ?? '/'), targetOriginOrOptions.transfer];
  }
  return [String(targetOriginOrOptions), transfer];
}
function acceptedOrigin(targetOrigin) {
  // `/` is the origin of the sender.
  if (targetOrigin === '/') return window.location.origin;
  let origin;
  try {
    origin = new URL(targetOrigin).origin;
  } catch {
    throw windowPostMessageSyntaxError();
  }
  if (origin === 'null') throw windowPostMessageSyntaxError();
  return origin;
}
// Scripts run in the window of the document only, never in one of a frame, so it is the sender
// of every message.
function postMessageTo(target, message, targetOriginOrOptions, transfer) {
  const [targetOrigin, transferInput] = targetOriginAndTransfer(targetOriginOrOptions, transfer);
  if (targetOrigin !== '*' && acceptedOrigin(targetOrigin) !== originOf(target)) return;
  const transferList = normalizeTransferList(transferInput);
  const event = new target.MessageEvent('message', {
    data: cloneMessagePayload(message, transferList, target),
    origin: window.location.origin,
    source: window,
    ports: [],
    lastEventId: '',
  });
  enqueuePostedMessage(target, event, { owner: target });
}
/** Puts the messages to one window on the virtual task queue. */
export function installPostMessage(target) {
  installStructuredClone(target, op.WINDOW_CLONE);
  define('postMessage', (message, targetOriginOrOptions, transfer) => {
    postMessageTo(target, message, targetOriginOrOptions, transfer);
  }, target);
}
export function installMessaging() {
  define('MessagePort', SandboxMessagePort);
  define('MessageChannel', SandboxMessageChannel);
  installPostMessage(window);
}
