import { types } from "node:util";

export function realmFor<Realm>(
  callback: MutationCallback,
  fallback: Realm,
  realms: WeakMap<object, Realm>,
  objectRealms: WeakMap<object, Realm>,
) {
  // A proxy may run a descriptor trap even when hidden behind another
  // proxy. Neither inspect it nor assume its target created the callback.
  if (types.isProxy(callback)) return fallback;

  // GetPrototypeFromConstructor falls back to the constructor's intrinsic
  // Object.prototype when the new target supplies a non-object prototype.
  // Only Object runs. The callback (including a bound constructor) is
  // never called, and its mutable prototype chain need not be consulted.
  // https://tc39.es/ecma262/#sec-getprototypefromconstructor
  try {
    const slot = Object.getOwnPropertyDescriptor(callback, "prototype");
    let source = callback;
    if (slot && !slot.configurable && !slot.writable) {
      // A proxy cannot hide a frozen data property. Binding gives us a
      // constructor without its own prototype. Bind reads name and length,
      // so supply only data values, never a getter or inherited property.
      const guarded = new Proxy(callback, {
        get: (fn, key) => Object.getOwnPropertyDescriptor(fn, key)?.value,
      });
      source = Reflect.apply(Function.prototype.bind, guarded, [null]);
    }
    const target = new Proxy(source, { get: () => null });
    const object = Reflect.construct(Object, [], target);
    const realm = objectRealms.get(Object.getPrototypeOf(object));
    if (realm) return realm;
  } catch {
    // Arrows and methods cannot be used as new targets.
  }

  let proto: object | null = callback;
  while (proto && !types.isProxy(proto)) {
    const realm = realms.get(proto);
    if (realm) return realm;
    proto = Object.getPrototypeOf(proto);
  }
  return fallback;
}
