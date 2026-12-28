// Native streams hold runtime state. Capture their accessors before the
// application can replace a constructor, shadow a property or change a realm.
import { types } from "node:util";
import { messages as op, rules } from "../worker-rules.mts";
import type { Intrinsics } from "./transfers.mts";

const readable = Object.getOwnPropertyDescriptor(TransformStream.prototype, "readable")!.get!;
const writable = Object.getOwnPropertyDescriptor(TransformStream.prototype, "writable")!.get!;
const readLock = Object.getOwnPropertyDescriptor(ReadableStream.prototype, "locked")!.get!;
const writeLock = Object.getOwnPropertyDescriptor(WritableStream.prototype, "locked")!.get!;
const brands = new Map<object, [number, () => unknown]>([
  [ReadableStream.prototype, [op.READABLE, readLock]],
  [WritableStream.prototype, [op.WRITABLE, writeLock]],
  [TransformStream.prototype, [op.TRANSFORM, readable]],
]);

export function streamBrand(handle: object) {
  for (let p: object | null = handle; p && !types.isProxy(p); p = Object.getPrototypeOf(p)) {
    const binding = brands.get(p);
    if (!binding) continue;
    try {
      Reflect.apply(binding[1], handle, []);
      return binding[0];
    } catch {
      return op.PLATFORM;
    }
  }
  return op.PLATFORM;
}

export type Stream = { handle: Transferable; kind: number };

// Check the current lock state after all getters and before transferring
// anything. A transform consumes both endpoints, including in mixed lists.
export function checkStreams(realm: Intrinsics, streams: Stream[]) {
  const seen = new Set<object>();
  for (const { handle, kind } of streams) {
    let action = rules.dui_message(op.CHECK_STREAM, kind);
    while (action !== op.FINISH) {
      if (action === op.DATA_ERROR) throw realm.dataError("Invalid stream transfer.");
      const reading = action === op.CHECK_READABLE || action === op.CHECK_TRANSFORM;
      const endpoint =
        kind === op.TRANSFORM ? Reflect.apply(reading ? readable : writable, handle, []) : handle;
      const locked = Reflect.apply(reading ? readLock : writeLock, endpoint, []);
      const fact = seen.has(endpoint) ? op.DUPLICATE : locked ? op.LOCKED : op.UNLOCKED;
      seen.add(endpoint);
      action = rules.dui_message(action, fact);
    }
  }
}

let transferred = false;
export function moveHandles(buffers: ArrayBuffer[], streams: Stream[]) {
  const handles = [...buffers, ...streams.map((stream) => stream.handle)];
  if (!handles.length) return [];
  const moved = structuredClone(handles, { transfer: handles });
  if (streams.length) transferred = true;
  return moved;
}

// Native stream transfers can keep internal message ports open after the
// document has closed. The terminal report is synchronously on disk by now,
// and a follow session only reaches here after the command loop has ended.
export function finishHostTransfers(served: boolean) {
  if (served || transferred) {
    process.stdout.write("", () => process.exit(process.exitCode ?? 0));
  }
}
