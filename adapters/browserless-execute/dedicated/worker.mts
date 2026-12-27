// The ECMAScript host owns live event, realm, module and message handles.
// Rust chooses how the job responds to each event. User code runs only
// inside the same process budget and deterministic virtual event loop.
import {
  rules,
  workers as op,
  workerStatus as rulesStatus,
  classifyWorker,
} from "../worker-rules.mts";
import { define, recordMissingBrowserApi } from "../host/sandbox.mjs";
import { recordThrown } from "../host/errors.mjs";
import { network, type NetworkFact, type WorkerRecord } from "../network/ledger.mjs";
import {
  dropTimers,
  enqueueVirtualTask,
  runningMessageTarget,
  TASK_KIND_MESSAGE,
  TASK_PRIORITY_USER_VISIBLE,
} from "../time/virtual-tasks.mjs";
import { createScope } from "./scope.mts";
import {
  clone,
  receiver,
  attribute,
  type Globals,
  type Packet,
  type Transfer,
} from "./messages.mts";
import { NoScript, Unavailable } from "./scripts.mts";

type Page = Window & typeof globalThis;
let created = 0;
type Job = ReturnType<typeof open>;
const owned = new WeakMap<Page, Set<Job>>();

export function discardFrameWorkers(frame: Page) {
  const jobs = owned.get(frame);
  if (!jobs) return;
  for (const job of jobs) job.terminate();
  owned.delete(frame);
}

function queue(owner: object, target: EventTarget, run: () => void) {
  enqueueVirtualTask(run, {
    owner,
    messageTarget: target,
    recurring: runningMessageTarget === target,
    kind: TASK_KIND_MESSAGE,
    priority: TASK_PRIORITY_USER_VISIBLE,
  });
}

function open(
  page: Page,
  outside: EventTarget,
  address: URL,
  name: string,
  module: boolean,
  receivePage: ReturnType<typeof receiver>,
) {
  const id = created + 1;
  const evidence: WorkerRecord = {
    id,
    name,
    url: address.href,
    type: module ? "module" : "classic",
    status: "new",
    received: 0,
    sent: 0,
    errors: 0,
  };
  (network.workers ??= []).push(evidence);
  const entry: NetworkFact = { type: "Worker", url: address.href, workerId: id };
  network.pending.push(entry);
  const queued: Packet[] = [];
  let state: number = op.NEW;
  let scope: Globals | undefined;
  let reporting = false;
  let receiveWorker: ReturnType<typeof receiver>;
  function command(event: number) {
    const next = rules.dui_worker(state, event, created);
    if (next === op.INVALID) throw new Error("Invalid dedicated worker transition.");
    state = next & op.PHASE;
    evidence.status = rulesStatus[state];
    return next & ~op.PHASE;
  }
  function settle() {
    const index = network.pending.indexOf(entry);
    if (index >= 0) network.pending.splice(index, 1);
  }
  function discard() {
    queued.length = 0;
    if (scope) dropTimers(scope);
  }
  function unavailable(reason: Unavailable) {
    if (command(op.UNAVAILABLE) !== op.BLOCK) return;
    discard();
    entry.reason = reason.message;
    if (!network.pending.includes(entry)) network.pending.push(entry);
    recordMissingBrowserApi("Worker");
  }
  function errorEvent(error: unknown, load: boolean) {
    evidence.errors++;
    queue(page, outside, () => {
      if (command(op.DELIVER_OUT) !== op.DISPATCH) return;
      const event = load
        ? new page.Event("error", { cancelable: true })
        : new page.ErrorEvent("error", {
            message: String(error),
            filename: address.href,
            cancelable: true,
          });
      if (outside.dispatchEvent(event) && !load)
        recordThrown(error, { type: "worker-error", src: address.href }, page);
    });
  }
  function error(error: unknown) {
    if (command(op.ERROR) !== op.REPORT_ERROR) return;
    // A worker's own uncaught error handler may cancel propagation.
    // An exception from that handler cannot dispatch to it recursively.
    if (scope && !reporting) {
      reporting = true;
      try {
        const event = new scope.ErrorEvent("error", {
          error,
          message: String(error),
          filename: address.href,
          cancelable: true,
        });
        if (!scope.dispatchEvent(event)) return;
      } finally {
        reporting = false;
      }
    }
    errorEvent(error, false);
  }
  function send(sender: Globals, value: unknown, transfer?: Transfer) {
    const data = clone(sender, value, transfer);
    if (command(op.FROM_WORKER) !== op.ENQUEUE) return;
    queue(page, outside, () => {
      if (command(op.DELIVER_OUT) === op.DISPATCH) {
        evidence.sent++;
        outside.dispatchEvent(new page.MessageEvent("message", { data: receivePage(data) }));
      }
    });
  }
  function incoming(value: Packet) {
    const g = scope!;
    queue(g, g, () => {
      if (command(op.DELIVER_IN) === op.DISPATCH) {
        evidence.received++;
        g.dispatchEvent(new g.MessageEvent("message", { data: receiveWorker(value) }));
      }
    });
  }
  function ready() {
    if (state !== op.UNSUPPLIED) settle();
    if (command(op.STARTED) !== op.ENABLE) return;
    for (const item of queued) incoming(item);
    queued.length = 0;
  }
  function failed(reason: unknown) {
    if (reason instanceof Unavailable) return unavailable(reason);
    if (state !== op.UNSUPPLIED) settle();
    if (reason instanceof NoScript) {
      if (command(op.LOAD_FAILED) === op.FAIL) {
        discard();
        errorEvent(reason, true);
      }
      return;
    }
    error(reason);
    ready();
  }
  function start() {
    if (command(op.ENTER) !== op.RUN) return;
    try {
      const execution = createScope(address, name, module, {
        id,
        send,
        error,
        unavailable,
        timer: () => command(op.TIMER) === op.DISPATCH,
        close: () => {
          if (command(op.CLOSE) === op.DISCARD) discard();
        },
      });
      scope = execution.global;
      receiveWorker = receiver(scope);
      const promise = execution.start();
      if (promise) promise.then(ready, failed);
      else ready();
    } catch (reason) {
      failed(reason);
    }
  }
  const admission = command(op.START);
  ++created;
  if (admission === op.FETCH) {
    queue(page, outside, start);
  } else {
    entry.reason = "dedicated worker budget";
    recordMissingBrowserApi("Worker");
  }
  return {
    post(value: unknown, options?: Transfer) {
      const data = clone(page, value, options);
      const action = command(op.FROM_PAGE);
      if (action === op.BUFFER) queued.push(data);
      if (action === op.ENQUEUE) incoming(data);
    },
    terminate() {
      if (command(op.TERMINATE) === op.DISCARD) {
        settle();
        discard();
      }
    },
  };
}

export function installDedicatedWorkers(page: Page) {
  const receive = receiver(page);
  const Type = page.TypeError;
  const jobs = new Set<Job>();
  owned.set(page, jobs);
  const instances = new WeakMap<object, Job>();
  function owner(receiver: object) {
    const job = instances.get(receiver);
    if (!job) throw new Type("Illegal invocation");
    return job;
  }
  const concat = page.String.prototype.concat;
  const text = (input: unknown): string => Reflect.apply(concat, "", [input]);
  class Worker extends page.EventTarget {
    constructor(input: string | URL, options: WorkerOptions | undefined = undefined) {
      super();
      if (!arguments.length) throw new Type("A worker script URL is required.");
      const url = text(input);
      if (options != null && typeof options !== "object" && typeof options !== "function")
        throw new Type("Expected a WorkerOptions dictionary.");
      // Web IDL reads dictionary members once, in code-unit order. A getter
      // or a conversion can throw or start a second Worker.
      const credentials = options?.credentials;
      if (
        credentials !== undefined &&
        classifyWorker(op.CREDENTIALS, text(credentials)) === op.REJECT
      )
        throw new Type("Unknown request credentials.");
      const label = options?.name;
      const name = label === undefined ? "" : text(label);
      const type = options?.type;
      const kind = type === undefined ? op.CLASSIC : classifyWorker(op.TYPE, text(type));
      if (kind === op.REJECT) throw new Type("Unknown worker type.");
      let address: URL;
      try {
        address = new URL(url, page.document.baseURI);
      } catch {
        throw new page.DOMException("Invalid worker URL", "SyntaxError");
      }
      const job = open(page, this, address, name, kind === op.MODULE, receive);
      jobs.add(job);
      instances.set(this, job);
    }
    postMessage(value: unknown, options: Transfer | undefined = undefined) {
      const job = owner(this);
      if (!arguments.length) throw new Type("A message is required.");
      job.post(value, options);
    }
    terminate() {
      owner(this).terminate();
    }
  }
  for (const event of ["message", "messageerror", "error"])
    attribute(Worker.prototype, event, false, owner);
  for (const key of ["postMessage", "terminate"] as const) {
    Object.setPrototypeOf(Worker.prototype[key], page.Function.prototype);
    Object.defineProperty(Worker.prototype, key, { enumerable: true });
  }
  define("Worker", Worker, page);
}
