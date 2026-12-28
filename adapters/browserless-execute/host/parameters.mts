// The Rust worker requests the observable operations in Web IDL order.
// Live values never leave this JS realm. Do not use a JS for-of loop here:
// it would look up the iterator again and close it on abrupt conversion.
import idl from "whatwg-url/webidl2js-wrapper.js";
// @ts-expect-error The DOM host does not provide types for its Web IDL registry.
import utils from "jsdom/lib/generated/idl/utils.js";
import { params, rules } from "../worker-rules.mts";
import { nameInterface } from "./platform-names.mjs";

type Page = Pick<
  typeof globalThis,
  "TypeError" | "Reflect" | "String" | "Object" | "URLSearchParams"
>;
// Rust validates each returned handle before requesting a property read.
type Frame = {
  source: unknown;
  method: () => unknown;
  iterator: unknown;
  next: () => unknown;
  result: unknown;
};

function tag(value: unknown) {
  if (value === null) return params.ABSENT;
  if (value === undefined) return params.UNDEFINED;
  if (typeof value === "object") return params.OBJECT;
  if (typeof value === "function") return params.CALLABLE;
  if (typeof value === "symbol") return params.SYMBOL;
  return value === true ? params.TRUE : params.OTHER;
}

export function bindParameters(page: Page) {
  const Type = page.TypeError;
  // A revoked proxy can throw even before a user getter runs. Use this
  // Window's own intrinsics for every observable operation on a live handle.
  const { get, apply, ownKeys, getOwnPropertyDescriptor, construct } = page.Reflect;
  const concat = page.String.prototype.concat;
  const toWellFormed = get(page.String.prototype, "toWellFormed") as () => string;
  const coerce = (value: unknown) => apply(toWellFormed, apply(concat, "", [value as string]), []);
  const ObjectType = page.Object;
  // Web IDL conversions use the realm's intrinsics, even if the application
  // subsequently replaces those global properties. Keep the page's binding
  // registry so URL.searchParams and the constructor share one prototype.
  const realm = Object.create(page, {
    [utils.ctorRegistrySymbol]: { value: Reflect.get(page, utils.ctorRegistrySymbol) },
    TypeError: { value: Type },
    String: { value: page.String },
  }) as Page;
  idl.URLSearchParams.install(realm, ["Window", "Worker"]);
  const Original = realm.URLSearchParams;
  nameInterface(Original, "URLSearchParams");
  function convert(input: unknown) {
    let state = rules.dui_params(params.INPUT, tag(input), 0);
    const rows = { source: input } as Frame;
    const cells = {} as Frame;
    const output: string[][] = [];
    let pair: string[] = [];
    let keys: (string | symbol)[] = [];
    let cursor = 0;
    let key: string | symbol | undefined;
    const record = new Map<string, string>();
    let value: unknown;
    for (;;) {
      const frame = (state & params.INNER) === 0 ? rows : cells;
      switch (state & params.ACTION) {
        case params.METHOD:
          value = frame.method = get(frame.source as object, Symbol.iterator);
          break;
        case params.OPEN:
          value = frame.iterator = apply(frame.method, frame.source, []);
          break;
        case params.NEXT_METHOD:
          value = frame.next = get(frame.iterator as object, "next");
          break;
        case params.NEXT:
          value = frame.result = apply(frame.next, frame.iterator, []);
          break;
        case params.DONE:
          value = Boolean(get(frame.result as object, "done"));
          break;
        case params.VALUE:
          value = get(frame.result as object, "value");
          if (frame === rows) cells.source = value;
          break;
        case params.STRING:
          pair.push(coerce(value));
          break;
        case params.FINISH_ENTRY:
          output.push(pair);
          state = rules.dui_params(state, params.ABSENT, pair.length);
          pair = [];
          continue;
        case params.RECORD_KEYS:
          value = keys = ownKeys(rows.source as object);
          break;
        case params.NEXT_KEY:
          value = key = cursor < keys.length ? keys[cursor++] : undefined;
          break;
        case params.ENUMERABLE:
          value = getOwnPropertyDescriptor(rows.source as object, key!)?.enumerable;
          break;
        case params.RECORD_PAIR:
          record.set(coerce(key!), coerce(get(rows.source as object, key!)));
          break;
        case params.USE_INPUT:
          return coerce(input);
        case params.USE_RECORD:
          return [...record];
        case params.USE_PAIRS:
          return output;
        case params.TYPE_ERROR:
          throw new Type("Invalid URLSearchParams sequence.");
        default:
          throw new Error("Unknown Web IDL worker instruction.");
      }
      state = rules.dui_params(state, tag(value), 0);
    }
  }
  const bound: typeof Original = new Proxy(Original, {
    apply() {
      throw new Type("URLSearchParams requires new.");
    },
    construct(target, args, newTarget) {
      // A subclass or proxy may observe prototype access. Use the engine's
      // GetPrototypeFromConstructor exactly once, before consuming the input.
      const prototype =
        newTarget === bound
          ? target.prototype
          : Object.getPrototypeOf(construct(ObjectType, [], newTarget));
      // This IDL factory accepts already converted arguments. Reentering the
      // public constructor would invoke the page's mutable String again.
      // A missing argument must not consult a page's Array.prototype[0].
      const input = args.length ? args[0] : undefined;
      const result = idl.URLSearchParams.create(page, [convert(input)]);
      return prototype === target.prototype ? result : Object.setPrototypeOf(result, prototype);
    },
  });
  Object.defineProperty(Original.prototype, "constructor", { value: bound });
  Object.defineProperty(page, "URLSearchParams", { value: bound });
}
