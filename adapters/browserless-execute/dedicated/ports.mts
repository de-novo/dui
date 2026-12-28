// Rust owns entanglement, handle generations, queues and cancellation.
// Keep VM identities and the actual serialized graphs in this job only.
import target from "jsdom/lib/generated/idl/EventTarget.js";
import exception from "jsdom/lib/generated/idl/DOMException.js";
import { recordThrown } from "../host/errors.mjs";
import { define, recordMissingBrowserApi } from "../host/sandbox.mjs";
import {
  dropTimers,
  enqueueVirtualTask,
  runningMessageTarget,
  TASK_KIND_MESSAGE,
  TASK_PRIORITY_USER_VISIBLE,
} from "../time/virtual-tasks.mjs";
import { ports as op, rules } from "../worker-rules.mts";
import { dispatch } from "./events.mts";
import {
  attribute,
  clone,
  receiver,
  type Globals,
  type Packet,
  type Transfer,
} from "./messages.mts";
import { runWithWorker } from "./rejections.mts";

type Realm = {
  id: number;
  global: Globals;
  prototype: object;
  array: object;
  exception: object;
  attributes: Map<string, PropertyDescriptor>;
  report: (error: unknown) => void;
};

const realms = new WeakMap<Globals, Realm>();
const channels = new WeakMap<object, [MessagePort, MessagePort]>();
const handles = new WeakMap<object, { id: number; realm: Realm }>();
const targets = new Map<number, { realm: Realm; port: MessagePort }>();
const packets = new Map<number, Packet>();

function step(action: number, id = 0, arg = 0) {
  return rules.dui_port(action, id, arg);
}

function failure(realm: Realm, message: string, name: string) {
  const error = {};
  exception.setup(error, realm.global, [message, name]);
  return Object.setPrototypeOf(error, realm.exception);
}

function exhausted(realm: Realm): never {
  recordMissingBrowserApi("MessagePort");
  throw failure(realm, "Message channel budget reached.", "QuotaExceededError");
}

export function isPort(value: object) {
  return handles.has(value);
}

export function isChannel(value: object) {
  return channels.has(value);
}

// Called after all observable getters and before moving any backing store.
// A nested structuredClone can already have detached one of these handles.
export function checkPorts(sender: Globals, ports: object[], source?: object) {
  const from = source && handles.get(source)?.id;
  for (const port of ports) {
    if (step(op.VALIDATE, handles.get(port)?.id, from) !== op.VALID)
      throw failure(realms.get(sender)!, "Invalid port transfer.", "DataCloneError");
  }
  if (!source) return op.NONE;
  const to = step(op.PEER, from);
  const target = targets.get(to);
  const recipient = step(op.PREPARE, to, target && ports.includes(target.port) ? 1 : 0);
  if (recipient === op.LIMIT) exhausted(realms.get(sender)!);
  return recipient;
}

// A discarded packet can itself contain ports with paused queues. Drain
// the Rust release lists iteratively, even for deeply nested transfers.
function release() {
  for (let id; (id = step(op.FORGET));) {
    const packet = packets.get(id)!;
    packets.delete(id);
    for (const carried of packet.portIds) step(op.ABANDON, carried);
  }
  for (let id; (id = step(op.CANCEL));) dropTimers(targets.get(id)!.port);
  for (let id; (id = step(op.RELEASE));) targets.delete(id);
}

export function abandonPorts(ids: number[]) {
  for (const id of ids) step(op.ABANDON, id);
  release();
}

export function discardPorts(global: Globals) {
  const realm = realms.get(global);
  if (realm) step(op.DISPOSE, realm.id);
  release();
}

// WorkerGlobalScope.close() lets the running task and its microtasks
// complete. Use a private owner so clearing the worker's own timers cannot
// also retract the cleanup. External termination disposes immediately.
export function finishPortTask(global: Globals) {
  const realm = realms.get(global)!;
  if (!step(op.FINISH_TASK, realm.id)) return;
  release();
  enqueueVirtualTask(() => discardPorts(global), {
    owner: realm,
    messageTarget: realm,
    kind: TASK_KIND_MESSAGE,
    priority: TASK_PRIORITY_USER_VISIBLE,
  });
}

export function transferPorts(ports: object[]) {
  const ids = ports.map((port) => step(op.SHIP, handles.get(port)?.id));
  if (ids.length) release();
  return ids;
}

function bind(realm: Realm, id: number, wrapper: object): MessagePort {
  target.setup(wrapper, realm.global);
  const port = Object.setPrototypeOf(wrapper, realm.prototype) as MessagePort;
  handles.set(port, { id, realm });
  if (id) targets.set(id, { realm, port });
  return port;
}

// Each placeholder belongs to the serializer's private identity table.
// Upgrade it in place so aliases in Map keys, cycles and event.ports agree.
export function receivePorts(global: Globals, ids: number[], wrappers: object[]) {
  const realm = realms.get(global)!;
  for (const [index, id] of ids.entries()) {
    bind(realm, step(op.RECEIVE, id, realm.id), wrappers[index]);
  }
  if (ids.length) release();
  // MessageEvent.ports is a FrozenArray in the receiving realm. Capture
  // the intrinsic before user code can replace that global's Array.
  return Object.freeze(Object.setPrototypeOf(wrappers, realm.array));
}

async function deliver(id: number) {
  const key = step(op.DELIVER, id);
  if (!key) return;
  const packet = packets.get(key)!;
  packets.delete(key);
  const { port, realm } = targets.get(id)!;
  const data = receiver(realm.global)(packet);
  await dispatch(port, { type: "message", data, ports: packet.portTargets }, realm.report);
}

function schedule(id: number) {
  // Scope cancellation follows the *receiving* port. Use the wrapper as
  // the task owner so a transfer retracts just its old callbacks. Enter
  // the receiving global explicitly for its promise and error handling.
  for (let count = step(op.SCHEDULE, id); count > 0; --count) {
    const { port, realm } = targets.get(id)!;
    enqueueVirtualTask(() => runWithWorker(realm.global, () => deliver(id)), {
      owner: port,
      hostCompletion: true,
      messageTarget: port,
      recurring: runningMessageTarget === port,
      kind: TASK_KIND_MESSAGE,
      priority: TASK_PRIORITY_USER_VISIBLE,
    });
  }
}

function post(realm: Realm, packet: Packet) {
  const key = step(op.POST, packet.recipient);
  if (!key || key === op.LIMIT) {
    abandonPorts(packet.portIds);
    if (key === op.LIMIT) exhausted(realm);
    return;
  }
  packets.set(key, packet);
  schedule(packet.recipient);
}

export function installPorts(
  global: Globals,
  report: (error: unknown) => void = (error) =>
    recordThrown(error, { type: "message-listener-error" }, global),
) {
  if (realms.has(global)) return;
  const Type = global.TypeError;
  function handle(value: object) {
    const handle = handles.get(value);
    if (!handle) throw new Type("Illegal invocation");
    return handle;
  }
  function pair(value: object) {
    const ports = channels.get(value);
    if (!ports) throw new Type("Illegal invocation");
    return ports;
  }
  function start(id: number) {
    step(op.START, id);
    schedule(id);
  }
  class MessagePort extends global.EventTarget {
    constructor() {
      super();
      throw new Type("Illegal constructor");
    }
    postMessage(value: unknown, options: Transfer | undefined = undefined) {
      handle(this);
      if (!arguments.length) throw new Type("A message is required.");
      post(realm, clone(global, value, options, false, this));
    }
    start() {
      start(handle(this).id);
    }
    close() {
      step(op.CLOSE, handle(this).id);
      release();
    }
  }
  const realm = {
    global,
    report,
    id: step(op.REGISTER),
    prototype: MessagePort.prototype,
    array: global.Array.prototype,
    exception: global.DOMException.prototype,
    attributes: new Map<string, PropertyDescriptor>(),
  };
  if (realm.id === op.LIMIT) exhausted(realm);
  realms.set(global, realm);
  class MessageChannel {
    constructor() {
      const first = step(op.PAIR, realm.id);
      if (first === op.LIMIT) exhausted(realm);
      channels.set(this, [bind(realm, first, {}), bind(realm, step(op.PEER, first), {})]);
    }
    get port1() {
      return pair(this)[0];
    }
    get port2() {
      return pair(this)[1];
    }
  }
  Object.setPrototypeOf(MessageChannel, global.Function.prototype);
  Object.setPrototypeOf(MessageChannel.prototype, global.Object.prototype);
  // A borrowed accessor must use the listener slot of the receiving
  // wrapper, even when it came from another frame's prototype.
  function listener(event: string, enable?: (id: number) => void) {
    const name = "on" + event;
    const proto = MessagePort.prototype;
    attribute(proto, event);
    realm.attributes.set(name, Object.getOwnPropertyDescriptor(proto, name)!);
    Object.defineProperty(proto, name, {
      get() {
        const { realm } = handle(this);
        return Reflect.apply(realm.attributes.get(name)!.get!, this, []);
      },
      set(value) {
        const { id, realm } = handle(this);
        Reflect.apply(realm.attributes.get(name)!.set!, this, [value]);
        enable?.(id);
      },
    });
  }
  listener("message", start);
  listener("messageerror");
  for (const proto of [MessagePort.prototype, MessageChannel.prototype]) {
    for (const name of Object.getOwnPropertyNames(proto)) {
      if (name === "constructor") continue;
      const desc = Object.getOwnPropertyDescriptor(proto, name)!;
      for (const fn of [desc.get, desc.set, desc.value]) {
        if (fn) Object.setPrototypeOf(fn, global.Function.prototype);
      }
      Object.defineProperty(proto, name, { enumerable: true });
    }
  }
  define("MessagePort", MessagePort, global);
  define("MessageChannel", MessageChannel, global);
}
