// The registry and counters are private to this document's Wasm instance.
// Only the VM can retain Blob bytes and associate native Requests with reads.
import { seed } from "../../host/options.mts";
import { recordMissingBrowserApi } from "../../host/sandbox.mjs";
import { blobs as op, createRules, putText } from "../../worker-rules.mts";

export type Read = { id: number; url: string; bytes: Uint8Array; type: string };
const decode = TextDecoder.prototype.decode.bind(new TextDecoder());

export class Job {
  private instance?: ReturnType<typeof createRules>;
  readonly values = new Map<number, Read>();
  readonly acquired = new WeakMap<object, Read | null>();
  readonly immutable = new WeakMap<Headers, TypeErrorConstructor>();
  readonly guarded = new WeakSet<Headers>();
  readonly Request: typeof Request;
  readonly Response: typeof Response;
  readonly Headers: typeof Headers;

  constructor(page: typeof globalThis) {
    this.Request = page.Request;
    this.Response = page.Response;
    this.Headers = page.Headers;
  }

  call(action: number, owner: number, id = 0, value = 0, text = "") {
    const wasm = (this.instance ??= createRules());
    const code = wasm.dui_blob(action, owner, id, value, putText(text, wasm));
    const [length, start, end] = new Float64Array(wasm.memory.buffer, wasm.dui_numbers(), 3);
    const output = decode(new Uint8Array(wasm.memory.buffer, wasm.dui_bytes(), length));
    return { code, start, end, output };
  }
}

const realms = new WeakMap<object, Realm>();

export function realm(scope: object) {
  const owner = realms.get(scope);
  if (!owner) throw new Error("No object URL environment");
  return owner;
}

// XHR retains the URL entry at open. The existing Rust registry checks the
// receiving realm and charges each read against the same budget as fetch.
export function acquireXhrBlob(scope: object, href: string) {
  return realm(scope).acquire(new URL(href));
}

export function readXhrBlob(scope: object, read: Read | null, input: string) {
  const owner = realm(scope);
  return owner.job.call(op.FETCH, owner.id, read?.id ?? 0, 0, input);
}

export function watchXhrRevocations(scope: object, removed: (url: string) => void) {
  realm(scope).removed = removed;
}

export class Realm {
  removed?: (url: string) => void;
  readonly job: Job;
  private registered?: number;
  private readonly register: () => number;
  readonly attach?: () => void;
  private readonly handles = new Set<number>();

  readonly workerId?: number;

  constructor(scope: typeof globalThis, root?: object, workerId?: number) {
    this.workerId = workerId;
    this.job = root ? realm(root).job : new Job(scope);
    realms.set(scope, this);
    if (workerId !== undefined && root) {
      this.register = () => this.job.call(op.WORKER, realm(root).id).code;
    } else {
      const { origin, protocol, pathname } = new URL(scope.location.href);
      const location = origin + "\0" + (protocol === "about:" ? protocol + pathname : "");
      // jsdom links a new frame to its element after creating its global.
      const frame = Object.getOwnPropertyDescriptor(scope, "frameElement")?.get;
      const getAttribute = scope.Element.prototype.getAttribute;
      let parent: Window | null = null;
      let facts = location;
      this.attach = () => {
        if (parent) return;
        const element = frame?.call(scope) as Element | null;
        if (!element) return;
        parent = element.ownerDocument.defaultView;
        const flags = getAttribute.call(element, "sandbox");
        if (flags !== null) facts = location + "\0" + flags;
      };
      if (root) this.attach();
      this.register = () => {
        if (root) this.attach?.();
        return this.job.call(op.DOCUMENT, parent ? realm(parent).id : 0, seed, 0, facts).code;
      };
    }
  }

  get id() {
    if (this.registered === undefined) {
      this.registered = this.register();
      if (!this.registered) recordMissingBrowserApi("blob URL owner limit");
    }
    return this.registered;
  }

  create(bytes: Uint8Array, type: string, Exception: typeof DOMException) {
    const result = this.job.call(op.CREATE, this.id, 0, bytes.byteLength, type);
    if (!result.code) {
      if (result.start === op.DISPOSED)
        throw new Exception("The creating environment was disposed.", "InvalidStateError");
      recordMissingBrowserApi("URL.createObjectURL budget");
      throw new Exception("Object URL budget exceeded.", "QuotaExceededError");
    }
    const { code: id, output: url } = result;
    this.handles.add(id);
    this.job.values.set(id, { id, bytes, type: type.slice(0, result.end), url });
    return url;
  }

  revoke(href: string) {
    const { code } = this.job.call(op.REVOKE, this.id, 0, 0, href);
    if (this.job.values.delete(code)) this.removed?.(href);
  }

  acquire(address: URL) {
    address.hash = "";
    const { code } = this.job.call(op.ACQUIRE, this.id, 0, 0, address.href);
    return this.job.values.get(code) ?? null;
  }

  dispose() {
    // Discarding an unused realm must not allocate a Wasm instance or
    // consume another owner slot. Zero never denotes a live environment.
    if (this.registered) this.job.call(op.DISPOSE, this.registered);
    this.registered = 0;
    for (const id of this.handles) this.job.values.delete(id);
    this.handles.clear();
  }
}

export function disposeBlobURLs(scope: object) {
  realms.get(scope)?.dispose();
}

// Capture the active document's sandbox flags at connection. Changing
// the element's attributes later cannot elevate an already loaded realm.
export function attachBlobFrame(scope: object) {
  realms.get(scope)?.attach?.();
}
