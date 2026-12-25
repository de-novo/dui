// Leaving with step C: `node:v8` over the host: heap statistics, flags, and promise hooks, which
// the host sets on every context, the windows' too.
import { host, withAbsent } from "./host.cts";

type PromiseHook = (promise: Promise<unknown>, parent?: Promise<unknown>) => void;

interface Hooks {
  init?: PromiseHook;
  before?: PromiseHook;
  after?: PromiseHook;
  settled?: PromiseHook;
}

const active = new Set<Hooks>();

function combined(name: keyof Hooks): PromiseHook | undefined {
  const hooks = [...active]
    .map((entry) => entry[name])
    .filter((hook): hook is PromiseHook => typeof hook === "function");
  if (hooks.length === 0) return undefined;
  return (promise, parent) => {
    for (const hook of hooks) hook(promise, parent);
  };
}

function apply(): void {
  host.setPromiseHooks(
    combined("init"),
    combined("before"),
    combined("after"),
    combined("settled"),
  );
}

const promiseHooks = {
  createHook(hooks: Hooks): () => void {
    const entry = { ...hooks };
    active.add(entry);
    apply();
    return () => {
      active.delete(entry);
      apply();
    };
  },
  onInit: (init: PromiseHook) => promiseHooks.createHook({ init }),
  onBefore: (before: PromiseHook) => promiseHooks.createHook({ before }),
  onAfter: (after: PromiseHook) => promiseHooks.createHook({ after }),
  onSettled: (settled: PromiseHook) => promiseHooks.createHook({ settled }),
};

const exported = withAbsent("v8", {
  getHeapStatistics: () => host.heapStatistics(),
  getHeapSpaceStatistics: () => host.heapSpaceStatistics(),
  getHeapCodeStatistics: () => host.heapCodeStatistics(),
  setFlagsFromString: (flags: string) => host.setFlags(String(flags)),
  promiseHooks,
});
export = exported;
