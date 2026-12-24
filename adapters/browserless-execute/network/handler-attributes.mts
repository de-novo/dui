// Event handler IDL attributes (HTML §8.1.8.1): `request.onload = …` on the prototype of an interface.

type Handler = (this: EventTarget, event: Event) => unknown;

/** Adds `on<name>` for each name. A handler keeps the place in the order of listeners it was first set at. */
export function handlerAttributes(prototype: EventTarget, names: readonly string[]) {
  for (const name of names) {
    const handlers = new WeakMap<object, Handler | null>();
    Object.defineProperty(prototype, `on${name}`, {
      configurable: true,
      enumerable: true,
      get(this: EventTarget) {
        return handlers.get(this) ?? null;
      },
      set(this: EventTarget, value: unknown) {
        if (!handlers.has(this)) {
          this.addEventListener(name, (event) => handlers.get(this)?.call(this, event));
        }
        handlers.set(this, typeof value === "function" ? (value as Handler) : null);
      },
    });
  }
}
