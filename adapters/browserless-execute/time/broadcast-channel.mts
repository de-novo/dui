// BroadcastChannel (HTML §9.5): what is posted to a name reaches every other open channel of that name.
import { define, window } from "../host/sandbox.mjs";
import { handlerAttributes } from "../network/handler-attributes.mts";
import { cloneMessagePayload, enqueuePostedMessage } from "./messages.mjs";

type Page = Window & typeof globalThis;

export function installBroadcastChannel(page: Page = window) {
  // One page runs here, so the channels of its origin are the channels of this set, in the order they were made.
  const open = new Set<BroadcastChannel>();

  class BroadcastChannel extends page.EventTarget {
    readonly #name: string;
    constructor(name: string) {
      if (arguments.length === 0) throw new page.TypeError("A BroadcastChannel needs a name.");
      super();
      this.#name = String(name);
      open.add(this);
    }
    get name() {
      return this.#name;
    }
    postMessage(message: unknown) {
      if (arguments.length === 0) throw new page.TypeError("There is no message to post.");
      if (!open.has(this)) {
        throw new page.DOMException("The channel is closed.", "InvalidStateError");
      }
      // A message that cannot be cloned is an error even when nobody listens.
      const serialized = cloneMessagePayload(message);
      for (const channel of open) {
        if (channel === this || channel.#name !== this.#name) continue;
        const data = cloneMessagePayload(serialized);
        const event = new page.MessageEvent("message", { data, origin: page.location.origin });
        enqueuePostedMessage(channel, event, { isCancelled: () => !open.has(channel) });
      }
    }
    close() {
      open.delete(this);
    }
    get [Symbol.toStringTag]() {
      return "BroadcastChannel";
    }
  }
  handlerAttributes(BroadcastChannel.prototype, ["message", "messageerror"]);
  define("BroadcastChannel", BroadcastChannel, page);
}
