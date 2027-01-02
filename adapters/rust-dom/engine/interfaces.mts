// The interfaces of the page as the worker's own files use them.
import { ownerOf } from "./current.mts";

const NOTHING = 0xffffffff;

/** The interface with this name. */
export const idl = (name: string) => ({
  name,
  is(value: unknown) {
    return ownerOf(value)?.isKind(value, name) ?? false;
  },
  create(scope: object, values: unknown[]): any {
    const { call, member } = ownerOf(scope)!;
    // A page gets a signal from its controller only.
    if (name === "AbortSignal") return call("new_signal", []);
    return member(name, "", NOTHING, ...values);
  },
  /** The scope of a worker has its interfaces from the start. */
  install() {},
  /** Makes a plain object the object of this interface. */
  setup(plain: object, scope: object, values: unknown[]) {
    const own = ownerOf(scope)!;
    // The scope itself is an `EventTarget` already.
    if (plain !== scope) own.become(plain, own.make(name, values));
  },
});
export type Interface = ReturnType<typeof idl>;
