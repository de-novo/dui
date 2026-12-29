import { inputs } from "../input-rules.mts";
// The clocks and the randomness of every window of this process.
import vm from "node:vm";
import { fixPerformanceClock, fixRealmClock, fixedDate } from "../clock.mts";
import { seedHostRandomness } from "../host-randomness.mts";
import { clockInstant, readClockInstant, virtualNow } from "../time/instant-host.mts";
import { seededRandom, unseededOperations } from "../time/randomness.mts";
import { rules } from "../worker-rules.mts";
import { fixedNow, seed } from "./options.mts";

/** The globals of the language itself, as a new context has them. */
export const languageGlobals = new Set<string>();

// These objects let a page see when its garbage goes. So can a Request with a signal.
function noticeCollectionObservers(realm: typeof globalThis) {
  const notice = <T extends object>(
    name: string,
    native: Function & { prototype: T },
    make: (args: unknown[], newTarget: Function) => T,
  ) => {
    const noticed = new Proxy(native, {
      construct(_, args, newTarget) {
        const made = make(args, newTarget);
        rules.dui_memory_observed();
        return made;
      },
    });
    Object.defineProperty(native.prototype, "constructor", { value: noticed });
    Object.defineProperty(realm, name, { value: noticed, configurable: true, writable: true });
  };
  const { WeakRef: Reference, FinalizationRegistry: Registry } = realm;
  notice("WeakRef", Reference, (args, newTarget) => Reflect.construct(Reference, args, newTarget));
  notice("FinalizationRegistry", Registry, (args, newTarget) =>
    watchedRegistry(Registry, args, newTarget),
  );
  watchRegistrations(Registry.prototype);
}

/** What a registry of the page keeps alive. Rust knows each entry by its number. */
interface Watched {
  id: number;
  cleanup: (held: unknown) => void;
  entries: Map<number, { target: WeakRef<WeakKey>; held: unknown }>;
}
const watched = new WeakMap<object, Watched>();
const registries = new Map<number, WeakRef<object>>();
const tokens = new WeakMap<WeakKey, number>();

// The native registry checks the arguments. Its own callback does nothing.
function watchedRegistry(
  native: FinalizationRegistryConstructor,
  [cleanup, ...rest]: unknown[],
  newTarget: Function,
) {
  const callable = typeof cleanup === "function";
  const args = [callable ? () => {} : cleanup, ...rest];
  const registry: FinalizationRegistry<unknown> = Reflect.construct(native, args, newTarget);
  const id = rules.dui_cleanup_open();
  watched.set(registry, { id, cleanup: cleanup as Watched["cleanup"], entries: new Map() });
  registries.set(id, new WeakRef(registry));
  return registry;
}

function watchRegistrations(prototype: FinalizationRegistry<unknown>) {
  const method = <K extends "register" | "unregister">(
    name: K,
    follow: (registry: Watched, args: WeakKey[], answer: unknown) => unknown,
  ) => {
    const value = new Proxy<Function>(prototype[name], {
      apply(native, self, args) {
        const answer: unknown = Reflect.apply(native, self, args);
        const registry = watched.get(self);
        return registry ? follow(registry, args as WeakKey[], answer) : answer;
      },
    });
    Object.defineProperty(prototype, name, { value });
  };
  method("register", ({ id, entries }, [target, held, token]) => {
    let number = token === undefined ? 0 : tokens.get(token);
    if (number === undefined) tokens.set(token, (number = rules.dui_cleanup_token()));
    entries.set(rules.dui_cleanup_register(id, number), { target: new WeakRef(target), held });
  });
  method("unregister", ({ id, entries }, [token]) => {
    const number = tokens.get(token) ?? 0;
    let removed = false;
    for (let entry; number && (entry = rules.dui_cleanup_unregister(id, number)); removed = true)
      entries.delete(entry);
    return removed;
  });
}

/** Calls back for the targets that the collection of this turn has left without a holder. */
export function callBackCollected(remaining: number, fixed: boolean) {
  if (!rules.dui_cleanup_due(remaining, fixed)) return;
  for (let id = 0; (id = rules.dui_cleanup_after(id));) {
    const registry = watched.get(registries.get(id)?.deref() ?? registries);
    if (!registry) {
      registries.delete(id);
      rules.dui_cleanup_close(id);
      continue;
    }
    const { cleanup, entries } = registry;
    // A callback that throws reaches the page like any other error and stops no other one.
    const callBack = () => {
      const entry = rules.dui_cleanup_next(id);
      const held = entries.get(entry)?.held;
      if (entries.delete(entry)) cleanup(held);
    };
    for (const [entry, { target }] of entries) {
      if (target.deref() !== undefined) continue;
      rules.dui_cleanup_gone(id, entry);
      queueMicrotask(callBack);
    }
  }
}

// Replaces every clock and random source an application can reach, before the document
// exists. Each window, also that of a frame, is a new context; its language objects are
// replaced as it is created.
export function fixRealms() {
  globalThis.Date = fixedDate(globalThis.Date, clockInstant);
  fixPerformanceClock(fixedNow, () => virtualNow());
  // DOM engine draws must not advance the application stream.
  seedHostRandomness(inputs.dui_host_seed(seed), (name) => unseededOperations.add(name));
  const { createContext } = vm;
  vm.createContext = (...args) => {
    const realm = createContext(...args) as typeof globalThis & vm.Context;
    for (const name of Object.getOwnPropertyNames(realm)) languageGlobals.add(name);
    fixRealmClock(realm, readClockInstant);
    realm.Math.random = seededRandom;
    noticeCollectionObservers(realm);
    return realm;
  };
}
