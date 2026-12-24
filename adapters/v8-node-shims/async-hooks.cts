// Leaving with step C: `node:async_hooks`. undici's classes extend AsyncResource; a resource only
// runs its callbacks, since this host has no async contexts to carry.
import { absent, withAbsent } from "./host.cts";

class AsyncResource {
  readonly type: string;
  constructor(type: string) {
    this.type = type;
  }
  runInAsyncScope<T>(callback: (...args: any[]) => T, thisArg?: unknown, ...args: unknown[]): T {
    return callback.apply(thisArg, args);
  }
  bind<T extends Function>(callback: T): T {
    return callback;
  }
  emitDestroy(): this {
    return this;
  }
  asyncId(): number {
    return 0;
  }
  triggerAsyncId(): number {
    return 0;
  }
  static bind<T extends Function>(callback: T): T {
    return callback;
  }
}

const exported = withAbsent("async_hooks", {
  AsyncResource,
  AsyncLocalStorage: absent("async_hooks.AsyncLocalStorage"),
  createHook: absent("async_hooks.createHook"),
  executionAsyncId: () => 0,
  triggerAsyncId: () => 0,
});
export = exported;
