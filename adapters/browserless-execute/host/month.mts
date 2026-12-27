// Keep the public Web IDL receiver check and unrestricted double conversion.
// The shared implementation sees the live type after any page coercion.
import { rules } from "../worker-rules.mts";

interface Input {
  readonly _globalObject: typeof globalThis;
  readonly type: string;
  readonly _convertNumberToString: (value: number) => string;
  value: string;
  valueAsNumber: number;
}

const errors = new WeakMap<typeof globalThis, TypeErrorConstructor>();
const decoder = new TextDecoder();

export function bindMonth(page: typeof globalThis) {
  errors.set(page, page.TypeError);
}

function serialize(this: Input, value: number) {
  const length = rules.dui_month(value);
  if (length < 0) {
    const Type = errors.get(this._globalObject) ?? this._globalObject.TypeError;
    throw new Type("Cannot set an infinite month value.");
  }
  return decoder.decode(new Uint8Array(rules.memory.buffer, rules.dui_bytes(), length));
}

export function installMonth(prototype: Input) {
  const { valueAsNumber, _convertNumberToString } = Object.getOwnPropertyDescriptors(prototype);
  Object.defineProperties(prototype, {
    valueAsNumber: {
      ...valueAsNumber,
      set(this: Input, value: number) {
        if (this.type === "month") {
          // A script write sets the native dirty flag, even for the same value.
          this.value = serialize.call(this, value);
        } else {
          valueAsNumber.set!.call(this, value);
        }
      },
    },
    // Native stepUp and stepDown use the same number-to-string conversion.
    _convertNumberToString: {
      ..._convertNumberToString,
      get(this: Input) {
        return this.type === "month" ? serialize : _convertNumberToString.get!.call(this);
      },
    },
  });
}
