// Keep native Request conversion, header lists and response bodies in the
// realm. A retained Request carries the same acquisition through cloning.
import { nativeInit } from "./init.mts";
import { installSignalReaders, rememberRequest, cloneWithSignal } from "./signals.mts";
import { servedMode } from "../../host/options.mts";
import { insideRoot } from "../../host/artifacts.mjs";
import { define, recordMissingBrowserApi } from "../../host/sandbox.mjs";
import { blobs as op } from "../../worker-rules.mts";
import { localRequestFile } from "../fetch.mts";
import { network } from "../ledger.mts";
import { fetchRequestFacts } from "../request-facts.mts";
import { responseFor } from "../responses.mts";
import { waitForAnswer } from "../waiting-request.mts";
import type { Realm } from "./handles.mts";

const { Request: NativeRequest, Response: NativeResponse } = globalThis;
const requestURL = Object.getOwnPropertyDescriptor(NativeRequest.prototype, "url")!.get!;
const readMethod = Object.getOwnPropertyDescriptor(NativeRequest.prototype, "method")!.get!;
const readHeaders = Object.getOwnPropertyDescriptor(NativeRequest.prototype, "headers")!.get!;
const readSignal = Object.getOwnPropertyDescriptor(NativeRequest.prototype, "signal")!.get!;
const readIntegrity = Object.getOwnPropertyDescriptor(NativeRequest.prototype, "integrity")!.get!;
const readMode = Object.getOwnPropertyDescriptor(NativeRequest.prototype, "mode")!.get!;
const { get: getHeader, delete: removeHeader } = Headers.prototype;
const { arrayBuffer, clone: cloneResponse, blob: nativeBlob } = NativeResponse.prototype;

function requestAddress(value: unknown): string | undefined {
  if (typeof value !== "object" || value === null) return;
  try {
    return requestURL.call(value);
  } catch {
    return undefined;
  }
}

// Installed once per execution, before page code. Both a prototype call
// and a borrowed method must select the receiver's native slots.
const fetchers = new WeakMap<object, typeof fetch>();
type ResponseBinding = {
  url: string;
  wrap: (response: Response, url: string) => Response;
  Blob: typeof Blob;
  Buffer: typeof ArrayBuffer;
  Bytes: typeof Uint8Array;
};
const answers = new WeakMap<Response, ResponseBinding>();
const responseHeaders = Object.getOwnPropertyDescriptor(NativeResponse.prototype, "headers")!.get!;

function installResponseBindings(owner: Realm) {
  const { immutable, guarded } = owner.job;
  for (const key of ["set", "append", "delete"] as const) {
    const value = new Proxy(Headers.prototype[key], {
      apply(original, target, args) {
        const RealmType = immutable.get(target);
        if (RealmType) throw new RealmType("Headers are immutable.");
        const result = Reflect.apply(original, target, args);
        if (guarded.has(target)) removeHeader.call(target, "range");
        return result;
      },
    });
    Object.defineProperty(Headers.prototype, key, { value });
  }
  const proto = NativeResponse.prototype;
  const { blob: documentBlob, bytes: documentBytes } = proto;
  for (const key of ["type", "url"] as const) {
    const get = Object.getOwnPropertyDescriptor(proto, key)!.get!;
    Object.defineProperty(proto, key, {
      get: new Proxy(get, {
        apply(original, target, args) {
          const fact = answers.get(target);
          return fact
            ? key === "url"
              ? fact.url
              : "basic"
            : Reflect.apply(original, target, args);
        },
      }),
    });
  }
  const methods = {
    clone(this: Response) {
      const copy = cloneResponse.call(this);
      const fact = answers.get(this);
      return fact ? fact.wrap(copy, fact.url) : copy;
    },
    async blob(this: Response) {
      const fact = answers.get(this);
      if (!fact) return documentBlob.call(this);
      const blob = await nativeBlob.call(this);
      return new fact.Blob([await blob.arrayBuffer()], { type: blob.type });
    },
    async arrayBuffer(this: Response) {
      const fact = answers.get(this);
      const content = await arrayBuffer.call(this);
      return fact ? Object.setPrototypeOf(content, fact.Buffer.prototype) : content;
    },
    async bytes(this: Response) {
      const fact = answers.get(this);
      return fact ? new fact.Bytes(await arrayBuffer.call(this)) : documentBytes.call(this);
    },
  };
  for (const [name, value] of Object.entries(methods))
    Object.defineProperty(proto, name, { value });
}

function responseBinding(scope: typeof globalThis, owner: Realm, main: boolean) {
  const { TypeError: Type, Blob, ArrayBuffer: Buffer, Uint8Array: Bytes } = scope;
  if (main) installResponseBindings(owner);
  function wrap(response: Response, url: string): Response {
    owner.job.immutable.set(responseHeaders.call(response), Type);
    answers.set(response, { url, wrap, Blob, Buffer, Bytes });
    return response;
  }
  return wrap;
}

export function bindRequests(scope: typeof globalThis, owner: Realm, main: boolean) {
  const { job, workerId } = owner;
  const { TypeError: Type, Promise: LocalPromise } = scope;
  const concat = scope.String.prototype.concat;
  const wrap = responseBinding(scope, owner, main);
  const fallback = workerId === undefined ? scope.fetch : undefined;
  const baseURL = () => (workerId === undefined ? scope.document.baseURI : scope.location.href);
  function target(input: unknown) {
    const request = requestAddress(input);
    const text: string = request ?? Reflect.apply(concat, "", [input]);
    const base = baseURL();
    const address = URL.parse(text, base);
    if (workerId !== undefined && !address) throw new Type("Invalid worker request URL.");
    const url =
      address && (address.protocol === "blob:" || workerId !== undefined) ? address.href : text;
    return { input: request === undefined ? url : (input as Request), address, base };
  }

  function construct(
    input: Request | string,
    address: URL | null,
    base: string,
    init?: RequestInit,
    constructor: Function = NativeRequest,
  ): Request {
    let request: Request;
    try {
      request = Reflect.construct(
        NativeRequest,
        [input, nativeInit(init, Type, owner, base)],
        constructor,
      );
    } catch (error) {
      if (error instanceof TypeError) throw new Type(error.message);
      throw error;
    }
    rememberRequest(request, scope);
    if (address?.protocol !== "blob:") return request;
    const read = typeof input === "string" ? owner.acquire(address) : job.acquired.get(input);
    job.acquired.set(request, read ?? null);
    if (job.call(op.RANGE_GUARD, owner.id, 0, 0, readMode.call(request)).code) {
      const headers = readHeaders.call(request);
      job.guarded.add(headers);
      removeHeader.call(headers, "range");
    }
    return request;
  }

  const Request: typeof NativeRequest = new Proxy(job.Request, {
    construct(original, args, newTarget) {
      const next = newTarget === Request ? original : newTarget;
      if (!args.length) return Reflect.construct(original, args, next);
      const { address, input, base } = target(args[0]);
      const source = typeof input === "string" && address ? address.href : input;
      return construct(source, address, base, args[1], next);
    },
  });
  if (main) {
    installSignalReaders(scope);
    const methods = {
      clone(this: Request) {
        const copy = cloneWithSignal(this);
        if (job.acquired.has(this)) {
          job.acquired.set(copy, job.acquired.get(this)!);
          if (job.guarded.has(readHeaders.call(this))) job.guarded.add(readHeaders.call(copy));
        }
        return copy;
      },
    };
    Object.defineProperty(Request.prototype, "clone", { value: methods.clone });
    Object.defineProperty(Request.prototype, "constructor", { value: Request });
  }
  define("Request", Request, scope);
  if (workerId !== undefined) {
    define("Response", job.Response, scope);
    define("Headers", job.Headers, scope);
    if (!scope.AbortController) define("AbortController", AbortController, scope);
    if (!scope.AbortSignal) define("AbortSignal", AbortSignal, scope);
    define("ReadableStream", ReadableStream, scope);
  }

  async function reply(request: Request) {
    const signal = readSignal.call(request) as AbortSignal;
    const method = readMethod.call(request) as string;
    const integrity = readIntegrity.call(request) as string;
    const range = getHeader.call(readHeaders.call(request), "range");
    if (signal.aborted) throw signal.reason;
    await Promise.resolve();
    if (signal.aborted) throw signal.reason;
    const read = job.acquired.get(request);
    const input = range === null ? method : method + "\0" + range;
    const result = job.call(op.FETCH, owner.id, read?.id, integrity.length, input);
    const fact = { type: "fetch", source: "blob", url: read?.url ?? "blob:", method, workerId };
    if (result.code === op.UNAVAILABLE || result.code === op.LIMITED) {
      const entry = { ...fact, reason: result.output };
      if (result.code === op.UNAVAILABLE) network.pending.push(entry);
      recordMissingBrowserApi(result.output);
      return waitForAnswer(entry, signal);
    }
    if (!read || result.code === op.FAILED) {
      network.failed.push({ ...fact, reason: result.output });
      throw new Type("Failed to fetch");
    }
    const bytes = read.bytes.subarray(result.start, result.end);
    const [statusText, contentRange] = result.output.split("\0");
    const fields = new Headers({
      "content-length": String(bytes.byteLength),
      "content-type": read.type,
    });
    if (contentRange !== undefined) fields.set("content-range", contentRange);
    const body = new ReadableStream({
      type: "bytes",
      pull(controller) {
        if (signal.aborted) return controller.error(signal.reason);
        if (bytes.byteLength) controller.enqueue(Uint8Array.from(bytes));
        controller.close();
        if (!bytes.byteLength) controller.byobRequest?.respond(0);
      },
    });
    const response = new NativeResponse(body, { status: result.code, statusText, headers: fields });
    const evidence = { ...fact, bytes: bytes.byteLength, status: result.code };
    network.answered.push(evidence);
    return wrap(response, read.url);
  }

  // A non-blob input to a worker can come from the same static build.
  // Reuse the page's checked local loader. No remote or server fallback.
  async function workerInput(
    input: Request | string,
    address: URL,
    base: string,
    init?: RequestInit,
  ) {
    const request = new NativeRequest(input, nativeInit(init, Type, owner, base));
    const signal = readSignal.call(request);
    if (signal.aborted) throw signal.reason;
    const origin = address.protocol + "\0" + address.origin;
    const blocked = servedMode || readIntegrity.call(request).length !== 0;
    if (job.call(op.BUILD_ORIGIN, owner.id, 0, Number(blocked), origin).code === op.OK) {
      const facts = await fetchRequestFacts(request, undefined, address.href);
      if (signal.aborted) throw signal.reason;
      const file = localRequestFile(address.href, facts);
      if (file && insideRoot(file)) {
        const fileAnswer = responseFor(file, address.href);
        const response = new NativeResponse(fileAnswer.body, { headers: fileAnswer.headers });
        network.answered.push({
          type: "fetch",
          url: address.href,
          workerId,
          source: "local-file",
          file,
        });
        return wrap(response, address.href);
      }
    }
    const entry = {
      type: "fetch",
      url: address.protocol,
      workerId,
      reason: "unsupplied worker fetch",
    };
    recordMissingBrowserApi("WorkerGlobalScope.fetch");
    network.pending.push(entry);
    return waitForAnswer(entry, signal);
  }

  const methods = {
    fetch(
      this: unknown,
      value: RequestInfo | URL,
      init: RequestInit | undefined = undefined,
    ): Promise<Response> {
      try {
        const receiver = this ?? scope;
        const handler = fetchers.get(receiver as object);
        if (!handler) throw new Type("Illegal invocation");
        if (!arguments.length) throw new Type("A request is required.");
        if (handler !== methods.fetch)
          return LocalPromise.resolve(Reflect.apply(handler, receiver, [value, init]));
        const { input, address, base } = target(value);
        if (address?.protocol === "blob:") {
          return LocalPromise.resolve(reply(construct(input, address, base, init)));
        }
        if (fallback) return fallback(input, init);
        if (!address) throw new Type("Invalid request URL.");
        return LocalPromise.resolve(workerInput(input, address, base, init));
      } catch (error) {
        return LocalPromise.reject(error);
      }
    },
  };
  fetchers.set(scope, methods.fetch);
  define("fetch", methods.fetch, scope);
}
