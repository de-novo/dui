// Whether threads of this process still work for the server entry, such as a file read. When
// that ends depends on the machine, so virtual time stands still until it did.
import { createHook } from "node:async_hooks";
import { putUnits, rules } from "./server-rules.mts";

// A codec of `node:zlib` lives longer than its work: each asynchronous write is a request,
// which ends when the codec calls back. The classes of the codecs are not public, so each
// is found by its first object.
const codecClasses = new WeakSet<object>();
function watchCodec(codec: object) {
  const prototype = Object.getPrototypeOf(codec);
  if (codecClasses.has(prototype)) return;
  codecClasses.add(prototype);
  const { write } = prototype;
  prototype.write = function trackedWrite(this: { getAsyncId(): number }, ...args: unknown[]) {
    rules.dui_server_request(this.getAsyncId(), true);
    return Reflect.apply(write, this, args);
  };
}

// What the rules say of each type of resource: 1 works until its callback, 2 is a codec.
const kinds = new Map<string, number>();
function kindOf(type: string) {
  let kind = kinds.get(type);
  if (kind === undefined) {
    putUnits(type);
    kind = rules.dui_server_resource(type.length);
    kinds.set(type, kind);
  }
  return kind;
}

export function watchHostWork() {
  createHook({
    trackPromises: false,
    init(id, type, _trigger, resource) {
      const kind = kindOf(type);
      if (kind === 1) rules.dui_server_request(id, true);
      else if (kind === 2) watchCodec(resource);
    },
    // The callback of a codec can start its next write.
    before(id) {
      rules.dui_server_request(id, false);
    },
    destroy(id) {
      rules.dui_server_request(id, false);
    },
  }).enable();
}

/** Counts work that Node 26 shows to no hook: the operations of `fs.promises`. */
export async function trackHostWork<T>(promise: Promise<T>) {
  rules.dui_server_promise(true);
  try {
    return await promise;
  } finally {
    rules.dui_server_promise(false);
  }
}
