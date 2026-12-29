// Keep live VM handles in their creation realm. A native Request or stream
// exposes a DOM signal, and a request dictionary accepts only a real signal.
import { types } from "node:util";
// @ts-expect-error jsdom does not declare its signal binding.
import signalBinding from "jsdom/lib/generated/idl/AbortSignal.js";
// @ts-expect-error jsdom does not publish its registry types.
import idl from "jsdom/lib/generated/idl/utils.js";
import { rules } from "../../worker-rules.mts";

const { AbortController: Controller } = globalThis;
const realms = new WeakMap<Request, typeof globalThis>();
const signals = new WeakMap<AbortSignal, AbortSignal>();

export function rememberRequest(request: Request, scope: typeof globalThis) {
  realms.set(request, scope);
}

// Node 22 consults the public getter while cloning. Give that synchronous
// operation its own signal to follow, including when it is already aborted.
// Keep the current receiver on the stack so other requests remain in the DOM.
const clone = Request.prototype.clone;
let cloning: Request | undefined;

export function cloneWithSignal(source: Request) {
  const previous = cloning;
  cloning = source;
  try {
    const copy = clone.call(source);
    const scope = realms.get(source);
    if (scope) realms.set(copy, scope);
    return copy;
  } finally {
    cloning = previous;
  }
}

export function installSignalReaders(page: typeof globalThis) {
  for (const proto of [Request.prototype, WritableStreamDefaultController.prototype]) {
    const get = Object.getOwnPropertyDescriptor(proto, "signal")!.get!;
    Object.defineProperty(proto, "signal", {
      get: new Proxy(get, {
        apply(original, target, args) {
          const native = Reflect.apply(original, target, args) as AbortSignal;
          if (target === cloning) return native;
          const previous = signals.get(native);
          if (previous) return previous;
          const signal = signalBinding.create(realms.get(target) ?? page, []);
          signals.set(native, signal);
          const handle = idl.implForWrapper(signal);
          const abort = () => handle._signalAbort(native.reason);
          if (native.aborted) abort();
          else {
            native.addEventListener("abort", abort, { once: true });
            // Node's Request follows its source weakly, so a collection can lose the abort.
            rules.dui_memory_observed();
          }
          return signal;
        },
      }),
    });
  }
}

export function signalValue(value: unknown, Type: TypeErrorConstructor) {
  if (value === null) return null;
  if (typeof value !== "object" || types.isProxy(value) || !signalBinding.is(value))
    throw new Type("Expected an AbortSignal.");
  const handle = idl.implForWrapper(value);
  if (idl.wrapperForImpl(handle) !== value) throw new Type("Expected an AbortSignal.");
  // The DOM abort steps precede event dispatch. A synthetic event must
  // neither cancel the request nor consume its actual cancellation hook.
  const controller = new Controller();
  const abort = () => controller.abort(handle.reason);
  if (handle.aborted) abort();
  else handle._addAlgorithm(abort);
  return controller.signal;
}
