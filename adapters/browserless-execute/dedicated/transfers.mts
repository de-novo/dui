// Web IDL overload resolution can call application getters. Let Rust
// request each operation while the iterator and values stay in this realm.
import { types } from "node:util";
import { streamBrand, type Stream } from "./streams.mts";
import { messages as op, rules } from "../worker-rules.mts";

export type Intrinsics = {
  TypeError: TypeErrorConstructor;
  get: typeof Reflect.get;
  apply: typeof Reflect.apply;
  dataError(message: string): DOMException;
};

function tag(value: unknown) {
  if (value === undefined) return op.UNDEFINED;
  if (value === null) return op.NULL;
  if (typeof value === "function") return op.CALLABLE;
  return typeof value === "object" ? op.OBJECT : op.PRIMITIVE;
}

export function transfers(
  sender: Intrinsics,
  options: unknown,
  dictionary: boolean,
  validation: number,
) {
  const { get, apply } = sender;
  const handles: Transferable[] = [];
  let object = options as object;
  let method: Function;
  let iterator: object;
  let next: Function;
  let result: IteratorResult<Transferable>;
  let value = options;
  let action = rules.dui_message(dictionary ? op.CLONE : op.POST, tag(value));
  for (;;) {
    switch (action) {
      case op.MEMBER:
        value = object = get(object, "transfer");
        break;
      case op.METHOD:
      case op.SEQUENCE:
        value = method = get(object, Symbol.iterator);
        break;
      case op.OPEN:
        value = iterator = apply(method!, object, []);
        break;
      case op.READ_NEXT:
        value = next = get(iterator!, "next");
        break;
      case op.NEXT:
        value = result = apply(next!, iterator!, []);
        break;
      case op.DONE:
        action = rules.dui_message(action, get(result!, "done") ? op.TRUE : op.PRIMITIVE);
        continue;
      case op.ITEM:
        value = get(result!, "value");
        break;
      case op.SAVE:
        handles.push(value as Transferable);
        break;
      case op.FINISH: {
        const listed = new Set<object>();
        const buffers: ArrayBuffer[] = [];
        const streams: Stream[] = [];
        for (const handle of handles) {
          const kind = listed.has(handle)
            ? op.DUPLICATE
            : types.isArrayBuffer(handle)
              ? op.BUFFER
              : streamBrand(handle);
          switch (rules.dui_message(validation, kind)) {
            case op.FINISH:
              buffers.push(handle as ArrayBuffer);
              break;
            case op.SAVE_STREAM:
              streams.push({ handle, kind });
              break;
            default:
              throw sender.dataError("Invalid message transfer.");
          }
          listed.add(handle);
        }
        return { buffers, streams, listed };
      }
      default:
        throw new sender.TypeError("Expected a transfer list of objects.");
    }
    action = rules.dui_message(action, tag(value));
  }
}
