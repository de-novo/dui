// The name an interface gives itself (Web IDL §3.7.3): its prototype object has the class string
// of the interface. A page tells platform objects from plain ones by it.

/** Whether `value` was written as a class; a function's prototype can be replaced, a class's not. */
function isClass(value: unknown): value is { prototype: object } {
  return (
    typeof value === "function" &&
    Object.getOwnPropertyDescriptor(value, "prototype")?.writable === false
  );
}

/** Names the interface `value` as the page knows it, unless it has a name of its own. */
export function nameInterface(name: string, value: unknown) {
  if (!isClass(value) || Object.hasOwn(value.prototype, Symbol.toStringTag)) return;
  Object.defineProperty(value.prototype, Symbol.toStringTag, { value: name, configurable: true });
  Object.defineProperty(value, "name", { value: name, configurable: true });
}
