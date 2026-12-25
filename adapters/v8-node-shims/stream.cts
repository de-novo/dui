// Leaving with step D (our resource loader in Rust): `node:stream` is the readable-stream package,
// Node's own stream code as a package. jsdom loads every resource through undici, whose response
// body extends Node's Readable and reads its state, so a smaller stand-in cannot serve.
import { withAbsent } from "./host.cts";

// readable-stream ships no types; its classes are Node's. Its browser entry, because its main entry
// starts with `require('stream')`, which is this file.
const streams = require("readable-stream/lib/ours/browser.js") as typeof import("node:stream");

/** Node's `Readable.fromWeb`, which the package lacks: a web stream is an async iterable. */
function fromWeb(stream: AsyncIterable<unknown>, options?: object) {
  return streams.Readable.from(stream, { objectMode: false, ...options });
}
Object.defineProperty(streams.Readable, "fromWeb", {
  value: fromWeb,
  configurable: true,
  writable: true,
});

const exported = withAbsent("stream", streams);
export = exported;
