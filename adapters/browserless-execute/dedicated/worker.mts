import { unsupportedCall } from "../host/unsupported-calls.mts";
// The ECMAScript host owns live event, realm, module and message handles.
// Rust chooses how the job responds to each event. User code runs only
// inside the same process budget and deterministic virtual event loop.
import {
  rules,
  workers as op,
  workerStatus as rulesStatus,
  classifyWorker,
  workerLocation,
} from "../worker-rules.mts";
import { define } from "../host/sandbox.mjs";
// @ts-expect-error The DOM host exposes its document tree through this registry.
import idl from "jsdom/lib/generated/idl/utils.js";
import { recordThrown } from "../host/error-handles.mts";
import { recordWorkerFailure, runWithWorker } from "./rejections.mts";
import { network, type NetworkFact, type WorkerRecord } from "../network/ledger.mts";
import { acquireBlobScript, disposeBlobURLs, releaseBlobScript } from "../network/blob-urls.mts";
import {
  dropTimers,
  enqueueVirtualTask,
  runningMessageTarget,
  TASK_KIND_MESSAGE,
  TASK_PRIORITY_USER_VISIBLE,
} from "../time/timer-arguments.mts";
import { createScope } from "./scope.mts";
import { dispatch, endScope, reportLocal } from "./events.mts";
import {
  clone,
  receiver,
  attribute,
  type Globals,
  type Packet,
  type Transfer,
} from "./messages.mts";
import { NoScript, Unavailable, importFailureTrace } from "./scripts.mts";
import { exceptionStack } from "./serialization.mts";

type Page = Window & typeof globalThis;
let created = 0;
type Job = ReturnType<typeof open>;
type DocumentHandle = { _childDocuments: Set<DocumentHandle> };
const documents = new WeakMap<Page, DocumentHandle>();
const owned = new WeakMap<DocumentHandle, { page: Page; jobs: Set<Job> }>();
const instances = new WeakMap<object, Job>();

export function discardFrameWorkers(frame: Page) {
  const root = documents.get(frame);
  if (!root) return;
  // Window.close and the indexed frame accessors are replaceable. The
  // document tree is owned by the DOM host even after a navigation.
  const pending = [root];
  while (pending.length) {
    const doc = pending.pop()!;
    const owner = owned.get(doc);
    if (!owner) continue;
    owned.delete(doc);
    for (const child of doc._childDocuments) pending.push(child);
    for (const job of owner.jobs) job.terminate();
    owner.jobs.clear();
    dropTimers(owner.page);
  }
}

function queue(owner: object, target: EventTarget, run: () => void) {
  enqueueVirtualTask(run, {
    owner,
    hostCompletion: true,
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
    releaseBlobScript(page, address);
    if (scope) {
      disposeBlobURLs(scope);
      dropTimers(scope);
      endScope(scope);
    }
  }
  function unavailable(reason: Unavailable) {
    if (command(op.UNAVAILABLE) !== op.BLOCK) return;
    discard();
    entry.reason = reason.message;
    if (!network.pending.includes(entry)) network.pending.push(entry);
    unsupportedCall("Worker");
  }
  function messageOf(error: unknown) {
    try {
      return String(error);
    } catch {
      return "exception";
    }
  }
  function listenerFailed(cause: unknown) {
    recordThrown(cause, { type: "worker-listener-error", src: address.href }, page);
  }
  function errorEvent(details?: ErrorEventInit & { message: string }) {
    evidence.errors++;
    queue(page, outside, async () => {
      if (command(op.DELIVER_OUT) !== op.DISPATCH) return;
      if (
        (await dispatch(outside, { type: "error", details }, listenerFailed)) &&
        details &&
        (await dispatch(page, { type: "error", details, forwarded: true }, listenerFailed))
      )
        recordWorkerFailure("worker-error", details.message, address.href);
    });
  }
  function error(error: unknown) {
    if (command(op.ERROR) !== op.REPORT_ERROR) return;
    const trace = importFailureTrace(error) ?? exceptionStack(error);
    const location =
      trace &&
      workerLocation(
        network.answered
          .filter((fact) => fact.workerId === id && fact.source === "local-file")
          .map((fact) => fact.url),
        trace,
      );
    const details = {
      message: "Uncaught " + messageOf(error),
      filename: address.href,
      cancelable: true,
      ...location,
    };
    // A worker's own uncaught error handler may cancel propagation.
    // An exception from that handler cannot dispatch to it recursively.
    if (scope && !reporting) {
      reporting = true;
      try {
        if (!reportLocal(scope, { ...details, error })) return;
      } finally {
        reporting = false;
      }
    }
    errorEvent(details);
  }
  function send(sender: Globals, value: unknown, transfer?: Transfer) {
    const data = clone(sender, value, transfer);
    if (command(op.FROM_WORKER) !== op.ENQUEUE) return;
    queue(page, outside, async () => {
      if (command(op.DELIVER_OUT) === op.DISPATCH) {
        await dispatch(outside, { type: "message", data: receivePage(data) }, listenerFailed);
        evidence.sent++;
      }
    });
  }
  function incoming(value: Packet) {
    const g = scope!;
    queue(g, g, async () => {
      if (command(op.DELIVER_IN) === op.DISPATCH) {
        await dispatch(g, { type: "message", data: receiveWorker(value) }, error);
        evidence.received++;
      }
    });
  }
  function enable(event: number) {
    if (command(event) !== op.ENABLE) return;
    for (const item of queued) incoming(item);
    queued.length = 0;
  }
  function ready() {
    if (state !== op.UNSUPPLIED) settle();
    enable(op.STARTED);
  }
  function failed(reason: unknown) {
    if (reason instanceof Unavailable) return unavailable(reason);
    if (state !== op.UNSUPPLIED) settle();
    const result =
      reason instanceof NoScript
        ? command(op.LOAD_FAILED)
        : module
          ? command(op.MODULE_ERROR)
          : op.REPORT_ERROR;
    if (result === op.FAIL) {
      discard();
      errorEvent();
      return;
    }
    if (result !== op.REPORT_ERROR) return;
    error(reason);
    ready();
  }
  function start() {
    if (command(op.ENTER) !== op.RUN) return;
    try {
      const execution = createScope(address, name, module, {
        id,
        page,
        send,
        error,
        unavailable,
        timer: () => command(op.TIMER) === op.DISPATCH,
        close: () => {
          if (command(op.CLOSE) === op.DISCARD) {
            settle();
            discard();
          }
        },
      });
      scope = execution.global;
      receiveWorker = receiver(scope);
      runWithWorker(scope, () => {
        try {
          const promise = execution.start(() => enable(op.EVALUATE_MODULE));
          if (promise) promise.then(ready, failed);
          else ready();
        } catch (reason) {
          failed(reason);
        }
      });
    } catch (reason) {
      failed(reason);
    }
  }
  const admission = command(op.START);
  ++created;
  if (admission === op.FETCH) {
    acquireBlobScript(page, address);
    queue(page, outside, start);
  } else {
    entry.reason = "dedicated worker budget";
    unsupportedCall("Worker");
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
  const Exception = page.DOMException;
  const jobs = new Set<Job>();
  const doc = page.document;
  const handle = idl.implForWrapper(doc) as DocumentHandle;
  documents.set(page, handle);
  owned.set(handle, { page, jobs });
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
        address = new URL(url, doc.baseURI);
      } catch {
        throw new Exception("Invalid worker URL", "SyntaxError");
      }
      const job = open(page, this, address, name, kind === op.MODULE, receive);
      // An option conversion can remove or navigate the creator's frame.
      if (owned.has(handle)) jobs.add(job);
      else job.terminate();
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
