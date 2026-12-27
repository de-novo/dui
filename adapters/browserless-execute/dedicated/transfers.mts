// Web IDL overload resolution can call application getters. Let Rust
// request each operation while the iterator and values stay in this realm.
import { types } from "node:util";
import { messages as op, rules } from "../worker-rules.mts";
import type { Globals } from "./messages.mts";

function tag(value: unknown) {
  if (value === undefined) return op.UNDEFINED;
  if (value === null) return op.NULL;
  if (typeof value === "function") return op.CALLABLE;
  return typeof value === "object" ? op.OBJECT : op.PRIMITIVE;
}

export function transfers(sender: Globals, options: unknown, dictionary: boolean) {
  const buffers: ArrayBuffer[] = [];
  let object = options as object;
  let method: Function;
  let iterator: object;
  let next: Function;
  let result: IteratorResult<ArrayBuffer>;
  let value = options;
  let action = rules.dui_message(dictionary ? op.CLONE : op.POST, tag(value));
  for (;;) {
    switch (action) {
      case op.MEMBER:
        value = object = Reflect.get(object, "transfer");
        break;
      case op.METHOD:
      case op.SEQUENCE:
        value = method = Reflect.get(object, Symbol.iterator);
        break;
      case op.OPEN:
        value = iterator = Reflect.apply(method!, object, []);
        break;
      case op.READ_NEXT:
        value = next = Reflect.get(iterator!, "next");
        break;
      case op.NEXT:
        value = result = Reflect.apply(next!, iterator!, []);
        break;
      case op.DONE:
        action = rules.dui_message(action, result!.done ? op.TRUE : op.PRIMITIVE);
        continue;
      case op.ITEM:
        value = result!.value;
        break;
      case op.SAVE:
        buffers.push(value as ArrayBuffer);
        break;
      case op.FINISH: {
        const seen = new Set<object>();
        for (const handle of buffers) {
          const kind = seen.has(handle)
            ? op.DUPLICATE
            : types.isArrayBuffer(handle)
              ? op.BUFFER
              : op.PLATFORM;
          if (rules.dui_message(op.VALIDATE, kind) !== op.FINISH)
            throw new sender.DOMException("Invalid message transfer.", "DataCloneError");
          seen.add(handle);
        }
        return buffers;
      }
      default:
        throw new sender.TypeError("Expected a transfer list of objects.");
    }
    action = rules.dui_message(action, tag(value));
  }
}
