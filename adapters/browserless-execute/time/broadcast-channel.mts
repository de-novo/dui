// BroadcastChannel (HTML §9.5): what is posted to a name reaches every other open channel of that name.
import { define, window } from "../host/sandbox.mjs";
import { handlerAttributes } from "../network/handler-attributes.mts";
import { posting as op, rules } from "../worker-rules.mts";
import {
  TASK_KIND_MESSAGE,
  TASK_PRIORITY_USER_VISIBLE,
  enqueueVirtualTask,
  runningMessageTarget,
} from "./timer-arguments.mts";

type Page = Window & typeof globalThis;

export function installBroadcastChannel(page: Page = window) {
  // One page runs here, so the channels of its origin are the channels of this set, in the order they were made.
  const open = new Set<BroadcastChannel>();

  class BroadcastChannel extends page.EventTarget {
    readonly #name: string;
    constructor(name: string) {
      if (arguments.length === 0) throw new page.TypeError("A BroadcastChannel needs a name.");
      super();
      this.#name = String(name);
      open.add(this);
    }
    get name() {
      return this.#name;
    }
    postMessage(message: unknown) {
      if (arguments.length === 0) throw new page.TypeError("There is no message to post.");
      if (rules.dui_broadcast_step(op.SEND, open.has(this), false, false) === op.CLOSED) {
        throw new page.DOMException("The channel is closed.", "InvalidStateError");
      }
      // A message that cannot be cloned is an error even when nobody listens.
      const serialized = cloneMessagePayload(message);
      for (const channel of open) {
        const target = rules.dui_broadcast_step(
          op.RECEIVE,
          true,
          channel === this,
          channel.#name === this.#name,
        );
        if (target !== op.QUEUE) continue;
        const data = cloneMessagePayload(serialized);
        const event = new page.MessageEvent("message", { data, origin: page.location.origin });
        enqueuePostedMessage(channel, event, {
          isCancelled: () =>
            rules.dui_broadcast_step(op.DELIVER, open.has(channel), false, false) !== op.FIRE,
        });
      }
    }
    close() {
      open.delete(this);
    }
    get [Symbol.toStringTag]() {
      return "BroadcastChannel";
    }
  }
  handlerAttributes(BroadcastChannel.prototype, ["message", "messageerror"]);
  define("BroadcastChannel", BroadcastChannel, page);
}

// Structured cloning and live event targets stay in their originating
// realm. Rust advances each channel and requests an effect per transition.
function transfers(input: unknown): Transferable[] {
  if (input == null) return [];
  const sequence =
    typeof input !== "string" &&
    typeof (input as Iterable<unknown>)[Symbol.iterator] === "function";
  const kind = rules.dui_post_transfers(sequence, typeof input === "object");
  if (kind === op.SEQUENCE) return Array.from(input as Iterable<Transferable>);
  const options = input as { transfer?: unknown };
  if (kind === op.TRANSFER && options.transfer !== undefined) return transfers(options.transfer);
  return [];
}

export function cloneMessagePayload(message: unknown, transfer: Transferable[] = []) {
  return globalThis.structuredClone(message, transfer.length ? { transfer } : undefined);
}

type Delivery = { owner?: object; isCancelled?: () => boolean };

export function enqueuePostedMessage(
  target: EventTarget,
  event: Event,
  { owner, isCancelled }: Delivery = {},
) {
  enqueueVirtualTask(
    () => {
      if (!isCancelled?.()) target.dispatchEvent(event);
    },
    {
      kind: TASK_KIND_MESSAGE,
      priority: TASK_PRIORITY_USER_VISIBLE,
      recurring: runningMessageTarget === target,
      messageTarget: target,
      owner,
    },
  );
}

const token = Symbol("sandbox-message-port");
type Pair = { state: number };
type Port = {
  pair: Pair;
  end: number;
  peer: SandboxMessagePort | null;
  pending: unknown[];
  message: EventListener | null;
  messageerror: EventListener | null;
};

const ports = new WeakMap<SandboxMessagePort, Port>();

function portOf(port: SandboxMessagePort) {
  const state = ports.get(port);
  if (!state) throw new TypeError("Illegal invocation");
  return state;
}

function step(port: Port, operation: number) {
  const result = rules.dui_port_step(port.pair.state, port.end, operation);
  port.pair.state = rules.dui_port_pair(result);
  return rules.dui_port_effect(result);
}

function enqueue(port: SandboxMessagePort, data: unknown) {
  const event = new window.MessageEvent("message", {
    data,
    ports: [],
    origin: "",
    source: null,
    lastEventId: "",
  });
  enqueuePostedMessage(port, event, {
    isCancelled: () => step(portOf(port), op.DELIVER) !== op.FIRE,
  });
}

function listen(
  port: SandboxMessagePort,
  type: "message" | "messageerror",
  handler: EventListener | null,
) {
  const state = portOf(port);
  if (state[type]) port.removeEventListener(type, state[type]);
  state[type] = typeof handler === "function" ? handler : null;
  if (state[type]) port.addEventListener(type, state[type]);
}

class SandboxMessagePort extends window.EventTarget {
  constructor(key: symbol) {
    if (key !== token) throw new TypeError("Illegal constructor");
    super();
  }
  postMessage(message: unknown, transferOrOptions?: unknown) {
    const sender = portOf(this);
    const target = sender.peer;
    if (step(sender, op.SEND) !== op.CLONE || !target) return;
    const data = cloneMessagePayload(message, transfers(transferOrOptions));
    const receiver = portOf(target);
    const effect = step(receiver, op.RECEIVE);
    if (effect === op.QUEUE) enqueue(target, data);
    if (effect === op.BUFFER) receiver.pending.push(data);
  }
  start() {
    const port = portOf(this);
    if (step(port, op.START) !== op.FLUSH) return;
    const pending = port.pending;
    port.pending = [];
    for (const data of pending) enqueue(this, data);
  }
  close() {
    const port = portOf(this);
    if (step(port, op.CLOSE) !== op.DETACH) return;
    port.pending = [];
    if (port.peer) portOf(port.peer).peer = null;
    port.peer = null;
  }
  get onmessage() {
    return portOf(this).message;
  }
  set onmessage(value: EventListener | null) {
    listen(this, "message", value);
    this.start();
  }
  get onmessageerror() {
    return portOf(this).messageerror;
  }
  set onmessageerror(value: EventListener | null) {
    listen(this, "messageerror", value);
  }
}

class SandboxMessageChannel {
  constructor() {
    const pair = { state: op.NEW };
    const port1 = new SandboxMessagePort(token);
    const port2 = new SandboxMessagePort(token);
    const connect = (peer: SandboxMessagePort, end: number): Port => ({
      pair,
      end,
      peer,
      pending: [],
      message: null,
      messageerror: null,
    });
    ports.set(port1, connect(port2, op.LEFT));
    ports.set(port2, connect(port1, op.RIGHT));
    Object.defineProperty(this, "port1", { value: port1, enumerable: true });
    Object.defineProperty(this, "port2", { value: port2, enumerable: true });
  }
}

function targetOptions(input: unknown, transfer: unknown): [string, unknown] {
  const kind = rules.dui_post_arguments(
    input === undefined,
    input !== null && typeof input === "object",
    Array.isArray(input),
  );
  if (kind === op.SENDER) return ["/", transfer];
  if (kind === op.OPTIONS) {
    const options = input as WindowPostMessageOptions;
    return [String(options.targetOrigin ?? "/"), options.transfer];
  }
  return [String(input), transfer];
}

function originOf(owner: Window) {
  while (owner.location.protocol === "about:" && owner.parent !== owner) owner = owner.parent;
  return owner.location.origin;
}

function accepts(target: Window, name: string) {
  const kind = rules.dui_post_target(name.length === 1 ? name.charCodeAt(0) : 0);
  let origin = window.location.origin;
  if (kind === op.PARSE) {
    origin = URL.parse(name)?.origin ?? "null";
  }
  const valid = kind !== op.PARSE || origin !== "null";
  const same = kind !== op.ANY && valid && origin === originOf(target);
  const effect = rules.dui_post_origin(kind, valid, same);
  if (effect === op.INVALID) {
    throw new window.DOMException(
      "Failed to execute 'postMessage' on 'Window': The target origin provided is invalid.",
      "SyntaxError",
    );
  }
  return effect === op.QUEUE;
}

// Initial blank Rust DOM frames inherit the page origin and share its event factory.
// Recheck their backing view on delivery, including removal during structured clone.
export function installPostMessage(
  target: Page,
  blank?: { MessageEvent: typeof MessageEvent; detached: () => boolean },
) {
  define(
    "postMessage",
    (message: unknown, options: unknown, transfer: unknown) => {
      const [name, input] = targetOptions(options, transfer);
      if (!accepts(blank ? window : target, name) || blank?.detached()) return;
      const Message = blank ? blank.MessageEvent : target.MessageEvent;
      const event = new Message("message", {
        data: cloneMessagePayload(message, transfers(input)),
        origin: window.location.origin,
        source: window,
        ports: [],
        lastEventId: "",
      });
      enqueuePostedMessage(target, event, { owner: target, isCancelled: blank?.detached });
    },
    target,
  );
}

export function installMessaging() {
  define("MessagePort", SandboxMessagePort);
  define("MessageChannel", SandboxMessageChannel);
  installPostMessage(window);
}
