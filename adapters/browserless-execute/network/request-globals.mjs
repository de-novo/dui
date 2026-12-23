// `Headers`, `Request` and `Response` of the document: Node's own, for the document's objects.
import { define, window } from '../host/sandbox.mjs';
import { documentBody, readBodiesForDocument } from './bodies.mjs';

function bridgeAbortSignal(signal) {
  const controller = new globalThis.AbortController();
  if (signal.aborted) {
    controller.abort(signal.reason);
  } else {
    signal.addEventListener('abort', () => controller.abort(signal.reason), { once: true });
  }
  return controller.signal;
}
function documentUrl(input) {
  if (typeof input !== 'string' && !(window.URL && input instanceof window.URL) && !(input instanceof URL)) return input;
  try {
    return new URL(String(input), window.location.href).href;
  } catch {
    return input;
  }
}
function documentInit(init) {
  if (
    init
    && typeof init === 'object'
    && window.AbortSignal
    && init.signal instanceof window.AbortSignal
    && !(init.signal instanceof globalThis.AbortSignal)
  ) {
    return { ...init, signal: bridgeAbortSignal(init.signal) };
  }
  return init;
}

// `Native` for the document. `construct` creates the object from the document's arguments.
function documentConstructor(Native, construct) {
  const constructor = new Proxy(Native, {
    construct(target, args, newTarget) {
      return construct(args, (nativeArgs, body) => {
        const created = Reflect.construct(target, nativeArgs, newTarget === constructor ? target : newTarget);
        if (body?.type && !created.headers.has('content-type')) created.headers.set('content-type', body.type);
        return created;
      });
    },
  });
  Native.prototype.constructor = constructor;
  readBodiesForDocument(Native);
  return constructor;
}
function requestConstructor() {
  return documentConstructor(globalThis.Request, (args, create) => {
    if (args.length === 0) return create(args);
    const input = documentUrl(args[0]);
    if (args.length === 1) return create([input]);
    const init = documentInit(args[1]);
    const body = documentBody(init?.body);
    return create([input, body ? { ...init, body: body.bytes } : init], body);
  });
}
function responseConstructor() {
  return documentConstructor(globalThis.Response, (args, create) => {
    const body = documentBody(args[0]);
    return create(body ? [body.bytes, ...args.slice(1)] : args, body);
  });
}
export function installRequestGlobals() {
  if (typeof globalThis.Headers !== "undefined") define("Headers", globalThis.Headers);
  if (typeof globalThis.Response !== "undefined") define("Response", responseConstructor());
  if (typeof globalThis.Request !== "undefined") define("Request", requestConstructor());
}
