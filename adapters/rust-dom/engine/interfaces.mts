// The interfaces of the page as the worker's own files use them.
import { current } from "./current.mts";

/** The interface with this name. */
export const idl = (name: string) => ({
  name,
  is(value: unknown) {
    // A page's blobs are those of the host, whose bytes the worker's own files cannot read.
    if (name === "Blob" && value instanceof Blob) throw current().refuse("Blob for the worker");
    const matches = current().isKind(value, name);
    if (name === "FormData" && matches) throw current().refuse("FormData as a request body");
    return matches;
  },
  create(_page: object, values: unknown[]): any {
    const { call, member } = current();
    // A page gets a signal from its controller only.
    if (name === "AbortSignal") return call("new_signal", []);
    return member(name, "", 0xffffffff, ...values);
  },
});
export type Interface = ReturnType<typeof idl>;
