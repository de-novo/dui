/** A structured clone of a message, with what its transfer list names moved into it. */
export declare function cloneMessagePayload(message: unknown, transfer?: Transferable[]): unknown;
/** Fires `event` at `target` in a task of its own, unless it is cancelled by then. */
export declare function enqueuePostedMessage(
  target: EventTarget,
  event: Event,
  options?: { owner?: object; isCancelled?: () => boolean },
): void;
