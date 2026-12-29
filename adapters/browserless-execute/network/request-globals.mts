// Only the host can attach live constructors and native body readers.
// bindRequests installs each Window or worker's final Request binding.
import { define } from "../host/sandbox.mjs";
import { bodyHandle, readBodiesForDocument } from "./bodies.mts";

export function installRequestGlobals() {
  const { Request, Response, Headers } = globalThis;
  define("Headers", Headers);
  define("Request", Request);
  readBodiesForDocument(Request.prototype);
  readBodiesForDocument(Response.prototype);
  const DocumentResponse: typeof Response = new Proxy(Response, {
    construct(original, args, newTarget) {
      const values = args.length ? [bodyHandle(args[0])(), ...args.slice(1)] : args;
      return Reflect.construct(
        original,
        values,
        newTarget === DocumentResponse ? original : newTarget,
      );
    },
  });
  Response.prototype.constructor = DocumentResponse;
  define("Response", DocumentResponse);
}
