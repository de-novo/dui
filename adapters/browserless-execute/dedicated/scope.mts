// All the interfaces in this context belong to the worker, including the
// URL constructors, dispatch targets and exceptions. There is no Document.
import vm from "node:vm";
import urls from "whatwg-url/webidl2js-wrapper.js";
import event from "jsdom/lib/generated/idl/Event.js";
import target from "jsdom/lib/generated/idl/EventTarget.js";
import message from "jsdom/lib/generated/idl/MessageEvent.js";
import exception from "jsdom/lib/generated/idl/DOMException.js";
// @ts-expect-error jsdom has no declarations for these IDL factories.
import abortController from "jsdom/lib/generated/idl/AbortController.js";
// @ts-expect-error As above.
import abortSignal from "jsdom/lib/generated/idl/AbortSignal.js";
// @ts-expect-error jsdom does not ship declarations for its Web IDL wrappers.
import blob from "jsdom/lib/generated/idl/Blob.js";
// @ts-expect-error As above.
import file from "jsdom/lib/generated/idl/File.js";
import formData from "jsdom/lib/generated/idl/FormData.js";
// @ts-expect-error jsdom does not ship declarations for its internal registries.
import utils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom does not ship declarations for its event bindings.
import errorEvent from "jsdom/lib/generated/idl/ErrorEvent.js";
import { bindParameters } from "../host/parameters.mts";
import { acquireBlobScript, installBlobURLs } from "../network/blob-urls.mts";
import { define } from "../host/sandbox.mjs";
import { installTimers } from "../time/timer-arguments.mts";
import { fixedNow } from "../host/options.mts";
import { virtualNow } from "../time/instant-host.mts";
import { attribute, clone, receiver, type Globals, type Transfer } from "./messages.mts";
import { scripts, NoScript, Unavailable, importFailure } from "./scripts.mts";
import { installWorkerRejections } from "./rejections.mts";
import { globalBindings } from "./global.mts";
import { trustworthyOrigin } from "../worker-rules.mts";
import { installPlatformNames } from "../host/platform-names.mjs";

type Callbacks = {
  id: number;
  page: Window & typeof globalThis;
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
  const bindings = new WeakMap<EventListenerOrEventListenerObject, EventListener>();
  function bind(listener: EventListenerOrEventListenerObject) {
    const wrapped = function (this: EventTarget, value: Event) {
      try {
        if (typeof listener === "function") Reflect.apply(listener, this, [value]);
        else listener.handleEvent(value);
      } catch (error) {
        fail(error);
      }
    };
    bindings.set(listener, wrapped);
    return wrapped;
  }
  for (const name of ["addEventListener", "removeEventListener"] as const) {
    const operation = proto[name];
    // Only swap live callbacks. The realm's IDL binding must see missing
    // arguments, invalid values and option getters even for a null listener.
    const routed = {
      [name](this: EventTarget, ...args: unknown[]) {
        const listener = args[1] as EventListenerOrEventListenerObject | null;
        if (typeof listener === "function" || (listener && typeof listener === "object")) {
          args[1] =
            bindings.get(listener) ?? (name === "addEventListener" ? bind(listener) : listener);
        }
        return Reflect.apply(operation, this, args);
      },
    }[name];
    Object.setPrototypeOf(routed, g.Function.prototype);
    Object.defineProperty(routed, "length", { value: operation.length });
    proto[name] = routed;
  }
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
    abortSignal,
    abortController,
    urls.URL,
    urls.URLSearchParams,
    blob,
    file,
    formData,
  ])
    binding.install(g, ["Worker", "DedicatedWorker"]);
  bindParameters(g);
  const Type = g.TypeError;
  const Exception = g.DOMException;
  // The standalone Web IDL installer does not connect DOMException to
  // this realm's Error. Its native stringifier and brand depend on it.
  Object.setPrototypeOf(Exception.prototype, g.Error.prototype);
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
      throw new Type("Illegal constructor");
    }
  }
  class DedicatedWorkerGlobalScope extends WorkerGlobalScope {}
  define("WorkerGlobalScope", WorkerGlobalScope, g);
  define("DedicatedWorkerGlobalScope", DedicatedWorkerGlobalScope, g);
  Object.setPrototypeOf(g, DedicatedWorkerGlobalScope.prototype);
  target.setup(g, g);
  const prototype = WorkerGlobalScope.prototype;
  const { expose, brand, installOperations } = globalBindings(g, prototype);
  installWorkerRejections(g, entry.href, job.timer, job.error);
  const program = scripts(realm, entry, job.id, job.unavailable);
  const address = new g.URL(entry.href);
  class WorkerLocation extends g.Object {
    constructor() {
      super();
      throw new Type("Illegal constructor");
    }
    get [Symbol.toStringTag]() {
      return "WorkerLocation";
    }
    toString() {
      if (this !== location) throw new Type("Illegal invocation");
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
        if (this !== location) throw new Type("Illegal invocation");
        return address[key];
      },
    });
  expose(prototype, "self", g);
  expose(g, "name", name, true);
  expose(prototype, "location", location);
  expose(prototype, "origin", entry.origin, true);
  expose(
    prototype,
    "isSecureContext",
    entry.protocol === "blob:"
      ? entry.origin !== "null" && trustworthyOrigin(new URL(entry.origin))
      : trustworthyOrigin(entry),
  );
  expose(prototype, "performance", { timeOrigin: fixedNow, now: () => virtualNow() }, true);
  installBlobURLs(g, job.page, job.id);
  for (const type of ["message", "messageerror"]) attribute(g, type, false, brand);
  for (const type of [
    "error",
    "languagechange",
    "online",
    "offline",
    "unhandledrejection",
    "rejectionhandled",
  ])
    attribute(prototype, type, type === "error", brand);
  const receive = receiver(g);
  define(
    "structuredClone",
    function structuredClone(
      value: unknown,
      options: StructuredSerializeOptions | undefined = undefined,
    ) {
      if (arguments.length === 0) throw new Type("A value is required.");
      return receive(clone(g, value, options, true));
    },
    g,
  );
  define(
    "postMessage",
    function postMessage(value: unknown, options: Transfer | undefined = undefined) {
      if (arguments.length === 0) throw new Type("A message is required.");
      job.send(g, value, options);
    },
    g,
  );
  define("close", job.close, g);
  define(
    "reportError",
    function reportError(error: unknown) {
      if (!arguments.length) throw new Type("An error is required.");
      job.error(error);
    },
    g,
  );
  define(
    "queueMicrotask",
    (callback: () => void) => {
      if (typeof callback !== "function") throw new Type("Expected a callback.");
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
      if (module) throw new Type("importScripts is unavailable in a module worker.");
      let resolved: URL[];
      try {
        resolved = values.map((source) => new URL(source, entry));
      } catch {
        throw new Exception("Invalid worker import URL", "SyntaxError");
      }
      for (const url of resolved) acquireBlobScript(g, url);
      for (const url of resolved) {
        try {
          program.importClassic(url);
        } catch (reason) {
          if (reason instanceof Unavailable) job.unavailable(reason);
          if (reason instanceof NoScript || reason instanceof Unavailable)
            throw importFailure(new Exception(reason.message, "NetworkError"));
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
          program.timer(source);
        } catch (error) {
          job.error(error);
        }
      }
    };
  });
  const calls = new WeakMap<Function, (...args: unknown[]) => void>();
  for (const key of ["setTimeout", "setInterval"] as const) {
    const schedule = g[key];
    define(
      key,
      (fn: Function | string, delay?: number, ...args: unknown[]) => {
        if (!job.timer()) return 0;
        if (typeof fn !== "function") return schedule(fn, delay, ...args);
        // Preserve the scheduler's callback identity across rescheduling.
        let invoke = calls.get(fn);
        if (!invoke) {
          invoke = (...values: unknown[]) => {
            if (job.timer()) {
              try {
                Reflect.apply(fn, g, values);
              } catch (error) {
                job.error(error);
              }
            }
          };
          calls.set(fn, invoke);
        }
        return schedule(invoke, delay, ...args);
      },
      g,
    );
  }
  const frame = g.requestAnimationFrame;
  define(
    "requestAnimationFrame",
    (fn: FrameRequestCallback) => {
      if (typeof fn !== "function") throw new Type("A frame callback is required.");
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
  installOperations();
  installPlatformNames(g);
  return { global: g, start: (started: () => void) => program.start(module, started) };
}
