// Keep native Request conversion, header lists and response bodies in the
// realm. A retained Request carries the same acquisition through cloning.
// @ts-expect-error jsdom does not declare its signal binding.
import signalBinding from "jsdom/lib/generated/idl/AbortSignal.js";
import { servedMode } from "../../host/options.mjs";
import { insideRoot } from "../../host/artifacts.mjs";
import { define, recordMissingBrowserApi } from "../../host/sandbox.mjs";
import { blobs as op } from "../../worker-rules.mts";
import { localRequestFile } from "../fetch.mjs";
import { network } from "../ledger.mjs";
import { fetchRequestFacts } from "../request-facts.mjs";
import { responseFor } from "../responses.mjs";
import { waitForAnswer } from "../waiting-request.mts";
import type { Realm } from "./handles.mts";

const { Request: NativeRequest, Response: NativeResponse } = globalThis;
const cloneRequest = NativeRequest.prototype.clone;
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

// Read the dictionary exactly when the platform asks for each member,
// including inherited properties. Reading or spreading init in advance
// can revoke the URL or run a user getter more than once.
function nativeInit(init: RequestInit | undefined) {
  if (!init || (typeof init !== "object" && typeof init !== "function")) return init;
  return new Proxy(Object.create(null), {
    get(_target, name) {
      if (name === "dispatcher") return undefined;
      const value = Reflect.get(init, name);
      if (name !== "signal" || !signalBinding.is(value)) return value;
      const controller = new AbortController();
      if (value.aborted) controller.abort(value.reason);
      else value.addEventListener("abort", () => controller.abort(value.reason), { once: true });
      return controller.signal;
    },
  });
}

function responseBinding(scope: typeof globalThis, owner: Realm, main: boolean) {
  const { TypeError: Type, Blob: LocalBlob, ArrayBuffer: Buffer, Uint8Array: Bytes } = scope;
  const { immutable, guarded } = owner.job;
  if (main) {
    // Guard the list itself, including calls through Headers.prototype.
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
  }
  function wrap(response: Response, url: string): Response {
    immutable.set(response.headers, Type);
    const methods = {
      clone(this: Response) {
        return wrap(cloneResponse.call(this), url);
      },
      async blob(this: Response) {
        const blob = await nativeBlob.call(this);
        return new LocalBlob([await blob.arrayBuffer()], { type: blob.type });
      },
      async arrayBuffer(this: Response) {
        return Object.setPrototypeOf(await arrayBuffer.call(this), Buffer.prototype);
      },
      async bytes(this: Response) {
        return new Bytes(await methods.arrayBuffer.call(this));
      },
    };
    for (const [name, value] of Object.entries(methods))
      Object.defineProperty(response, name, { value, configurable: true, writable: true });
    Object.defineProperties(response, {
      type: { value: "basic", configurable: true },
      url: { value: url, configurable: true },
    });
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
  function target(input: unknown) {
    const request = requestAddress(input);
    const text: string = request ?? Reflect.apply(concat, "", [input]);
    const base = workerId === undefined ? scope.document.baseURI : scope.location.href;
    const address = URL.parse(text, base);
    if (workerId !== undefined && !address) throw new Type("Invalid worker request URL.");
    const url =
      address && (address.protocol === "blob:" || workerId !== undefined) ? address.href : text;
    return { input: request === undefined ? url : (input as Request), address };
  }

  function construct(
    input: Request | string,
    address: URL,
    init?: RequestInit,
    constructor: Function = NativeRequest,
  ): Request {
    let request: Request;
    try {
      request = Reflect.construct(NativeRequest, [input, nativeInit(init)], constructor);
    } catch (error) {
      if (error instanceof TypeError) throw new Type(error.message);
      throw error;
    }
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
      const { address, input } = target(args[0]);
      if (address?.protocol === "blob:") return construct(input, address, args[1], next);
      return Reflect.construct(original, [input, ...args.slice(1)], next);
    },
  });
  if (main) {
    const methods = {
      clone(this: Request) {
        const copy = cloneRequest.call(this);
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
  async function workerInput(input: Request | string, address: URL, init?: RequestInit) {
    const request = new NativeRequest(input, nativeInit(init));
    const signal = readSignal.call(request);
    if (signal.aborted) throw signal.reason;
    const origin = address.protocol + "\0" + address.origin;
    const blocked = servedMode || readIntegrity.call(request).length !== 0;
    if (job.call(op.BUILD_ORIGIN, owner.id, 0, Number(blocked), origin).code === op.OK) {
      const facts = await fetchRequestFacts(request, undefined, address.href);
      if (signal.aborted) throw signal.reason;
      const file = localRequestFile(address.href, facts);
      if (file && insideRoot(file)) {
        const response = responseFor(file);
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
    fetch(value: RequestInfo | URL, init: RequestInit | undefined = undefined): Promise<Response> {
      try {
        const { input, address } = target(value);
        if (address?.protocol === "blob:") {
          return LocalPromise.resolve(reply(construct(input, address, init)));
        }
        if (fallback) return fallback(input, init);
        if (!address) throw new Type("Invalid request URL.");
        return LocalPromise.resolve(workerInput(input, address, init));
      } catch (error) {
        return LocalPromise.reject(error);
      }
    },
  };
  define("fetch", methods.fetch, scope);
}
