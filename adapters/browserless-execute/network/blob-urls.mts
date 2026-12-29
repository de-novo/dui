// Live File API objects for Window and DedicatedWorkerGlobalScope. Never
// pass an object URL to the host's fetch, file loader or object URL APIs.
import { types } from "node:util";
// @ts-expect-error jsdom does not declare its Web IDL registry.
import idl from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom does not declare its Blob binding.
import blob from "jsdom/lib/generated/idl/Blob.js";
import { sha256Hex } from "../host/digest.mjs";
import { blobs as op } from "../worker-rules.mts";
import { network, type NetworkFact } from "./ledger.mts";
import { Realm, realm } from "./blob-urls/handles.mts";
import { bindRequests } from "./blob-urls/requests.mts";
export { attachBlobFrame, disposeBlobURLs } from "./blob-urls/handles.mts";

export function installBlobURLs(scope: typeof globalThis, root?: object, workerId?: number) {
  const owner = new Realm(scope, root, workerId);
  const { TypeError: Type, DOMException: Exception } = scope;
  const concat = scope.String.prototype.concat;
  const methods = {
    createObjectURL(value: unknown) {
      if (types.isProxy(value) || !blob.is(value)) throw new Type("Expected a Blob or File.");
      const impl = idl.implForWrapper(value);
      if (idl.wrapperForImpl(impl) !== value) throw new Type("Expected a Blob or File.");
      return owner.create(impl._bytes, impl.type, Exception);
    },
    revokeObjectURL(value: unknown) {
      if (!arguments.length) throw new Type("An object URL is required.");
      const text = Reflect.apply(concat, "", [value]);
      const address = URL.parse(text);
      if (address?.protocol === "blob:") owner.revoke(address.href);
    },
  };
  for (const [name, value] of Object.entries(methods)) {
    Object.setPrototypeOf(value, scope.Function.prototype);
    Object.defineProperty(scope.URL, name, {
      value,
      writable: true,
      enumerable: true,
      configurable: true,
    });
  }
  bindRequests(scope, owner, !root);
}

// The entry script's URL record travels from Worker construction to the
// queued start. A failed lookup must not acquire a later registration.
export function acquireBlobScript(page: object, address: URL) {
  if (address.protocol !== "blob:") return;
  const owner = realm(page);
  owner.job.acquired.set(address, owner.acquire(new URL(address.href)));
}

export function releaseBlobScript(page: object, address: URL) {
  if (address.protocol === "blob:") realm(page).job.acquired.delete(address);
}

const decode = TextDecoder.prototype.decode.bind(new TextDecoder());

export function readBlobScript(
  scope: object,
  address: URL,
  fact: NetworkFact,
  classicEntry: boolean,
) {
  if (address.protocol !== "blob:") return;
  const owner = realm(scope);
  const { job } = owner;
  const read = job.acquired.has(address)
    ? job.acquired.get(address)
    : owner.acquire(new URL(address.href));
  job.acquired.delete(address);
  const { code, output } = job.call(
    classicEntry ? op.CLASSIC_ENTRY : op.SCRIPT,
    owner.id,
    read?.id,
    0,
    read?.type,
  );
  const evidence = { ...fact, url: read?.url ?? "blob:", source: "blob" };
  if (code !== op.OK || !read) {
    if (code === op.FAILED) network.failed.push({ ...evidence, reason: output });
    return { reason: output, unavailable: code !== op.FAILED };
  }
  const result = { ...evidence, bytes: read.bytes.byteLength, sha256: sha256Hex(read.bytes) };
  network.answered.push(result);
  return { source: decode(read.bytes) };
}
