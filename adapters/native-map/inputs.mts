// The identity of live SDK objects, and the JSON codec that carries them to Rust
// and back. JSON.stringify and JSON.parse call these hooks for every member.
import { call, kept } from "./rust.mts";

const types = new WeakMap<object, string>();
const problems = new WeakMap<object, string>();
export const typeOf = (value: object) => types.get(value);
export const problemOf = (value: object) => problems.get(value);
function explain(value: object, reason: string) {
  problems.set(value, reason);
  return value;
}

// Opaque SDK objects and callbacks travel by reference for the duration of one
// call, and a failed member stays a problem on that member alone.
function exchange(request: object, widget: boolean) {
  const refs: unknown[] = [];
  // An explicitly supplied callback without a result still has a name.
  // JSON drops undefined keys, including in widgets nested inside a slot.
  const argumentLists = new WeakSet<object>();
  const missing: [object, string][] = [];
  const result = call(
    request,
    function (this: object, key, v) {
      if (widget) {
        if (key === "arguments" && v && typeof v === "object") argumentLists.add(v);
        if (v === undefined && (key === "result" || argumentLists.has(this)))
          return { "\0undefined": true };
      }
      if (
        typeof v === "function" ||
        (v && typeof v === "object" && (types.has(v) || problems.has(v)))
      )
        return { "\0ref": refs.push(v) - 1 };
      return v;
    },
    function (this: object, key, v) {
      if (v && typeof v === "object") {
        if (widget && "\0undefined" in v) {
          missing.push([this, key]);
          return null;
        }
        if ("\0ref" in v) return refs[Number(v["\0ref"])];
        if ("\0error" in v) return explain(Object.freeze({}), String(v["\0error"]));
      }
      return v;
    },
  );
  for (const [owner, key] of missing) Reflect.set(owner, key, undefined);
  return result;
}
// JSON.stringify asks for the SDK type of every object it visits.
function withTypes(_: string, v: unknown) {
  const tag = v && typeof v === "object" && !Array.isArray(v) ? typeOf(v) : undefined;
  return tag ? { ...(v as object), "\0sdk": tag } : v;
}

// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(this: Record<string, unknown>, key: string, value: unknown) {
  return key === "itemAnchor" && this.containerAnchor === value ? undefined : value;
}
Object.assign(kept, {
  exchange,
  withTypes,
  anchor,
  typeOf,
  problemOf,
  explain,
  tag: (value: object, type: string) => types.set(value, type),
  // The token of an Android value that sets nothing. Callers compare its identity.
  nothing: Symbol("sets nothing"),
});
