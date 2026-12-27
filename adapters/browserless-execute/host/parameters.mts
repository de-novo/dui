// The Rust worker requests the observable operations in Web IDL order.
// Live values never leave this JS realm. Do not use a JS for-of loop here:
// it would look up the iterator again and close it on abrupt conversion.
import { params, rules } from "../worker-rules.mts";

type Page = Window & typeof globalThis;
// Rust validates each returned handle before requesting a property read.
type Frame = {
  source: unknown;
  method: () => unknown;
  iterator: unknown;
  next: () => unknown;
  result: unknown;
};

function tag(value: unknown) {
  if (value === null || value === undefined) return params.ABSENT;
  if (typeof value === "object") return params.OBJECT;
  if (typeof value === "function") return params.CALLABLE;
  if (typeof value === "symbol") return params.SYMBOL;
  return value === true ? params.TRUE : params.OTHER;
}

// The original binding enumerates the record and normalizes USVStrings.
// Observe each key before the value and coerce in the interface's realm.
function record(source: object, method: unknown, coerce: (value: unknown) => string) {
  return new Proxy(Object.create(null), {
    ownKeys: () => Reflect.ownKeys(source),
    getOwnPropertyDescriptor(_, key) {
      const prop = Reflect.getOwnPropertyDescriptor(source, key);
      if (prop?.enumerable) coerce(key);
      return prop && { configurable: true, enumerable: prop.enumerable };
    },
    get: (_, key) => (key === Symbol.iterator ? method : coerce(Reflect.get(source, key))),
  });
}

export function bindParameters(page: Page) {
  const Type = page.TypeError;
  const concat = page.String.prototype.concat;
  const coerce = (value: unknown) => Reflect.apply(concat, "", [value as string]);
  const Original = page.URLSearchParams;
  function convert(input: unknown) {
    let state = rules.dui_params(params.INPUT, tag(input), 0);
    const rows = { source: input } as Frame;
    const cells = {} as Frame;
    const output: string[][] = [];
    let pair: string[] = [];
    let value: unknown;
    for (;;) {
      const frame = (state & params.INNER) === 0 ? rows : cells;
      switch (state & params.ACTION) {
        case params.METHOD:
          value = frame.method = Reflect.get(frame.source as object, Symbol.iterator);
          break;
        case params.OPEN:
          value = frame.iterator = Reflect.apply(frame.method, frame.source, []);
          break;
        case params.NEXT_METHOD:
          value = frame.next = Reflect.get(frame.iterator as object, "next");
          break;
        case params.NEXT:
          value = frame.result = Reflect.apply(frame.next, frame.iterator, []);
          break;
        case params.DONE:
          value = Boolean(Reflect.get(frame.result as object, "done"));
          break;
        case params.VALUE:
          value = Reflect.get(frame.result as object, "value");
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
        case params.USE_INPUT:
          return input;
        case params.USE_RECORD:
          return record(rows.source as object, value, coerce);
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
          : Object.getPrototypeOf(Reflect.construct(Object, [], newTarget));
      if (args.length) args[0] = convert(args[0]);
      const result = Reflect.construct(target, args);
      return prototype === target.prototype ? result : Object.setPrototypeOf(result, prototype);
    },
  });
  Object.defineProperty(Original.prototype, "constructor", { value: bound });
  Object.defineProperty(page, "URLSearchParams", { value: bound });
}
