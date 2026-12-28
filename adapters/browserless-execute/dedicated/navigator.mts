// Bind the same job inputs to separate JS objects in each Window and worker.
// Capture primitives before the first page script, including for later frames.
import { defaultLocale, hardwareConcurrency } from "../determinism.mjs";
import { state } from "../host/artifacts.mjs";
import { define } from "../host/sandbox.mjs";
import { navigatorProfile as profile, rules } from "../worker-rules.mts";
import type { Globals } from "./messages.mts";

const environment = state.environment as
  | { language?: unknown; navigatorOnLine?: unknown }
  | undefined;
const declaredLanguage = environment?.language;
const declaredOnline = environment?.navigatorOnLine;
const language = [defaultLocale, declaredLanguage][
  rules.dui_navigator_language(typeof declaredLanguage === "string" ? declaredLanguage.length : 0)
];
const onLine = Boolean(
  rules.dui_navigator_online(typeof declaredOnline === "boolean", declaredOnline === true),
);

type Attributes = Record<string, unknown>;
type Receivers = WeakMap<object, Attributes>;
const windows: Receivers = new WeakMap();
const navigators: Receivers = new WeakMap();
const workers: Receivers = new WeakMap();
const workerNavigators: Receivers = new WeakMap();

// Web IDL attribute getters use their own realm's TypeError and default a
// null or undefined receiver to that realm's global. A borrowed Window getter
// can be used on another Window, but must return that Window's own objects.
function bind(
  g: Globals,
  holder: object,
  receivers: Receivers,
  instance: object,
  values: Attributes,
) {
  const Type = g.TypeError;
  receivers.set(instance, values);
  for (const key of Object.keys(values)) {
    const name = `get ${key}`;
    const get = {
      [name](this: object | null | undefined) {
        const facts = receivers.get(this ?? g);
        if (!facts) throw new Type("Illegal invocation");
        return facts[key];
      },
    }[name];
    Object.setPrototypeOf(get, g.Function.prototype);
    Object.defineProperty(holder, key, { get, enumerable: true, configurable: true });
  }
}

function facts(g: Globals) {
  for (const key of profile.unexposedGlobals) Reflect.deleteProperty(g, key);
  const languages = Object.freeze(g.Array.of(language));
  return { ...profile.identity, language, languages, onLine, hardwareConcurrency };
}

export function installWindowNavigator(page: Window & typeof globalThis, isSecureContext: boolean) {
  const navigator = page.navigator;
  bind(page, page.Navigator.prototype, navigators, navigator, facts(page));
  bind(page, page, windows, page, {
    navigator,
    isSecureContext,
    crossOriginIsolated: profile.crossOriginIsolated,
  });
}

export function installWorkerNavigator(
  g: Globals,
  scopePrototype: object,
  isSecureContext: boolean,
) {
  const Type = g.TypeError;
  // A class would throw a host TypeError before entering the constructor
  // when called without new. Both forms must throw in the worker realm.
  function WorkerNavigator() {
    throw new Type("Illegal constructor");
  }
  Object.setPrototypeOf(WorkerNavigator, g.Function.prototype);
  Object.setPrototypeOf(WorkerNavigator.prototype, g.Object.prototype);
  Object.defineProperty(WorkerNavigator, "prototype", { writable: false });
  define("WorkerNavigator", WorkerNavigator, g);
  const navigator = Object.create(WorkerNavigator.prototype);
  bind(g, WorkerNavigator.prototype, workerNavigators, navigator, facts(g));
  bind(g, scopePrototype, workers, g, {
    navigator,
    isSecureContext,
    crossOriginIsolated: profile.crossOriginIsolated,
  });
}

export function isWorkerNavigator(value: object) {
  return workerNavigators.has(value);
}
