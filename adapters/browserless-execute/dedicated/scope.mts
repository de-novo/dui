// All the interfaces in this context belong to the worker, including the
// URL constructors, dispatch targets and exceptions. There is no Document.
import vm from "node:vm";
import urls from "whatwg-url/webidl2js-wrapper.js";
import event from "jsdom/lib/generated/idl/Event.js";
import target from "jsdom/lib/generated/idl/EventTarget.js";
import message from "jsdom/lib/generated/idl/MessageEvent.js";
import exception from "jsdom/lib/generated/idl/DOMException.js";
// @ts-expect-error jsdom does not ship declarations for its Web IDL wrappers.
import blob from "jsdom/lib/generated/idl/Blob.js";
// @ts-expect-error As above.
import file from "jsdom/lib/generated/idl/File.js";
// @ts-expect-error As above.
import formData from "jsdom/lib/generated/idl/FormData.js";
// @ts-expect-error jsdom does not ship declarations for its internal registries.
import utils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom does not ship declarations for its event bindings.
import errorEvent from "jsdom/lib/generated/idl/ErrorEvent.js";
import { bindParameters } from "../host/parameters.mts";
import { define } from "../host/sandbox.mjs";
import { installTimers } from "../time/virtual-tasks.mjs";
import { fixedNow } from "../host/options.mjs";
import { virtualNow } from "../time/clock.mjs";
import { attribute, clone, receiver, type Globals, type Transfer } from "./messages.mts";
import { scripts, NoScript, Unavailable } from "./scripts.mts";
import { classifyWorker, workers as op } from "../worker-rules.mts";

type Callbacks = {
  id: number;
  send(sender: Globals, data: unknown, options?: Transfer): void;
  close(): void;
  error(error: unknown): void;
  unavailable(error: Unavailable): void;
  timer(): boolean;
};

// Use the global object's own EventTarget. jsdom reports listener exceptions
// for documents, so route exceptions to the owning worker here.
function routeErrors(g: Globals, fail: (error: unknown) => void) {
  const proto = g.EventTarget.prototype;
  const { addEventListener, removeEventListener } = proto;
  const bindings = new WeakMap<EventListenerOrEventListenerObject, EventListener>();
  proto.addEventListener = function (type, listener, options) {
    if (!listener) return;
    let wrapped = bindings.get(listener);
    if (!wrapped) {
      wrapped = function (this: EventTarget, value) {
        try {
          if (typeof listener === "function") Reflect.apply(listener, this, [value]);
          else listener.handleEvent(value);
        } catch (error) {
          fail(error);
        }
      };
      bindings.set(listener, wrapped);
    }
    addEventListener.call(this, type, wrapped, options);
  };
  proto.removeEventListener = function (type, listener, options) {
    const wrapped = listener && bindings.get(listener);
    if (wrapped) removeEventListener.call(this, type, wrapped, options);
  };
}

export function createScope(entry: URL, name: string, module: boolean, job: Callbacks) {
  // createContext is the same seeded, fixed-clock factory used for frames.
  const realm = vm.createContext(vm.constants.DONT_CONTEXTIFY, { name: entry.href });
  const g = realm as Globals;
  utils.initCtorRegistry(g);
  for (const binding of [
    target,
    event,
    message,
    errorEvent,
    exception,
    urls.URL,
    urls.URLSearchParams,
    blob,
    file,
    formData,
  ])
    binding.install(g, ["Worker", "DedicatedWorker"]);
  bindParameters(g);
  routeErrors(g, job.error);
  const View = g.Uint8Array;
  define(
    "TextEncoder",
    class extends TextEncoder {
      override encode(input?: string) {
        const bytes = super.encode(input);
        return new View(bytes.buffer, bytes.byteOffset, bytes.length);
      }
    },
    g,
  );
  define("TextDecoder", class extends TextDecoder {}, g);
  class WorkerGlobalScope extends g.EventTarget {
    constructor() {
      super();
      throw new g.TypeError("Illegal constructor");
    }
  }
  class DedicatedWorkerGlobalScope extends WorkerGlobalScope {}
  define("WorkerGlobalScope", WorkerGlobalScope, g);
  define("DedicatedWorkerGlobalScope", DedicatedWorkerGlobalScope, g);
  Object.setPrototypeOf(g, DedicatedWorkerGlobalScope.prototype);
  target.setup(g, g);
  const program = scripts(realm, entry, job.id, job.unavailable);
  const address = new g.URL(entry.href);
  class WorkerLocation extends g.Object {
    constructor() {
      super();
      throw new g.TypeError("Illegal constructor");
    }
    get [Symbol.toStringTag]() {
      return "WorkerLocation";
    }
    toString() {
      return entry.href;
    }
  }
  define("WorkerLocation", WorkerLocation, g);
  const location = Object.create(WorkerLocation.prototype);
  for (const key of [
    "href",
    "origin",
    "protocol",
    "host",
    "hostname",
    "port",
    "pathname",
    "search",
    "hash",
  ] as const)
    Object.defineProperty(WorkerLocation.prototype, key, {
      enumerable: true,
      configurable: true,
      get() {
        if (this !== location) throw new g.TypeError("Illegal invocation");
        return address[key];
      },
    });
  Object.defineProperties(g, {
    self: { value: g, configurable: true },
    name: { value: name, configurable: true },
    location: { value: location, configurable: true },
    origin: { value: entry.origin, configurable: true },
    isSecureContext: {
      value: classifyWorker(op.SCHEME, entry.protocol) === op.SECURE,
      configurable: true,
    },
    performance: { value: { timeOrigin: fixedNow, now: () => virtualNow }, configurable: true },
  });
  for (const type of ["message", "messageerror", "error"]) attribute(g, type, type === "error");
  const receive = receiver(g);
  define(
    "structuredClone",
    function structuredClone(
      value: unknown,
      options: StructuredSerializeOptions | undefined = undefined,
    ) {
      if (arguments.length === 0) throw new g.TypeError("A value is required.");
      return receive(clone(g, value, options, true));
    },
    g,
  );
  define(
    "postMessage",
    function postMessage(value: unknown, options: Transfer | undefined = undefined) {
      if (arguments.length === 0) throw new g.TypeError("A message is required.");
      job.send(g, value, options);
    },
    g,
  );
  define("close", job.close, g);
  define(
    "queueMicrotask",
    (callback: () => void) => {
      if (typeof callback !== "function") throw new g.TypeError("Expected a callback.");
      queueMicrotask(() => {
        try {
          callback();
        } catch (error) {
          job.error(error);
        }
      });
    },
    g,
  );
  const concat = g.String.prototype.concat;
  define(
    "importScripts",
    (...urls: string[]) => {
      const values = urls.map((url) => Reflect.apply(concat, "", [url]));
      if (module) throw new g.TypeError("importScripts is unavailable in a module worker.");
      let resolved: URL[];
      try {
        resolved = values.map((source) => new URL(source, entry));
      } catch {
        throw new g.DOMException("Invalid worker import URL", "SyntaxError");
      }
      for (const url of resolved) {
        try {
          program.importClassic(url);
        } catch (reason) {
          if (reason instanceof Unavailable) job.unavailable(reason);
          if (reason instanceof NoScript || reason instanceof Unavailable)
            throw new g.DOMException(reason.message, "NetworkError");
          throw reason;
        }
      }
    },
    g,
  );
  installTimers(g, (code) => {
    const source = Reflect.apply(concat, "", [code]);
    return () => {
      if (job.timer()) {
        try {
          vm.runInContext(source, realm, { filename: entry.href });
        } catch (error) {
          job.error(error);
        }
      }
    };
  });
  for (const key of ["setTimeout", "setInterval"] as const) {
    const schedule = g[key];
    define(
      key,
      (fn: Function | string, delay?: number, ...args: unknown[]) => {
        if (!job.timer()) return 0;
        if (typeof fn !== "function") return schedule(fn, delay, ...args);
        return schedule(() => {
          if (job.timer()) {
            try {
              Reflect.apply(fn, g, args);
            } catch (error) {
              job.error(error);
            }
          }
        }, delay);
      },
      g,
    );
  }
  const frame = g.requestAnimationFrame;
  define(
    "requestAnimationFrame",
    (fn: FrameRequestCallback) => {
      if (typeof fn !== "function") throw new g.TypeError("A frame callback is required.");
      if (!job.timer()) return 0;
      return frame((time) => {
        if (job.timer()) {
          try {
            fn(time);
          } catch (error) {
            job.error(error);
          }
        }
      });
    },
    g,
  );
  return { global: g, start: () => program.start(module) };
}
