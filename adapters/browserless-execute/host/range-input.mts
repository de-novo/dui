// The DOM implementation owns the control's value, selector invalidation,
// clone and reset steps. Web IDL still checks receivers, converts arguments
// and queues custom element reactions before entering these hooks.
import input from "jsdom/lib/jsdom/living/nodes/HTMLInputElement-impl.js";
import { putText, rangeInput as code, rules } from "../worker-rules.mts";

type Input = typeof input.implementation.prototype;
type Page = Input["_globalObject"];
const errors = new WeakMap<Page, Pick<Page, "TypeError" | "DOMException">>();

export function bindRangeInput(page: Page) {
  errors.set(page, { TypeError: page.TypeError, DOMException: page.DOMException });
}

function parse(value: string | null, step = false) {
  return rules.dui_range_parse(putText(value ?? ""), step);
}

function select(node: Input, operation: number, value = NaN, count = 0) {
  return rules.dui_range(
    operation,
    parse(node.getAttributeNS(null, "min")),
    parse(node.getAttributeNS(null, "max")),
    parse(node.getAttributeNS(null, "step"), true),
    parse(node.getAttributeNS(null, "value")),
    value,
    count,
  );
}

// One implementation prototype is shared by all Windows. Install before
// parsing, including fragments and the fresh markup twins used in reports.
export function installRangeInput() {
  const prototype = input.implementation.prototype;
  const original = Object.getOwnPropertyDescriptors(prototype);
  const { _attributeChangeSteps, _formReset, _cloningSteps, _stepUpdate, _isStepAligned } =
    prototype;

  // jsdom's dirty flag is private. Track value-mode writes across type
  // changes so constraint edits can use the right source even when a write
  // left the value unchanged. Keep the engine's own flag in sync by using
  // its string setter for edits and its non-dirty numeric setter for defaults.
  const dirty = new WeakSet<Input>();
  const reflected = new Set([
    "button",
    "checkbox",
    "file",
    "hidden",
    "image",
    "radio",
    "reset",
    "submit",
  ]);
  function write(node: Input, value: number) {
    original.value.set!.call(node, String(value));
    dirty.add(node);
  }
  function restore(node: Input) {
    original.valueAsNumber.set!.call(node, select(node, code.DEFAULT));
  }

  Object.defineProperties(prototype, {
    value: {
      ...original.value,
      set(this: Input, value: string) {
        if (this.type === "range") {
          write(this, select(this, code.SANITIZE, parse(value)));
        } else {
          original.value.set!.call(this, value);
          if (!reflected.has(this.type)) dirty.add(this);
        }
      },
    },
    valueAsNumber: {
      ...original.valueAsNumber,
      set(this: Input, value: number) {
        if (this.type !== "range") {
          original.valueAsNumber.set!.call(this, value);
          dirty.add(this);
          return;
        }
        if (!Number.isFinite(value) && !Number.isNaN(value)) {
          const { TypeError } = errors.get(this._globalObject) ?? this._globalObject;
          throw new TypeError("Cannot set an infinite range value.");
        }
        write(this, select(this, code.SANITIZE, value));
      },
    },
    _minimum: {
      ...original._minimum,
      get(this: Input) {
        return this.type === "range"
          ? select(this, code.MINIMUM)
          : original._minimum.get!.call(this);
      },
    },
    _maximum: {
      ...original._maximum,
      get(this: Input) {
        return this.type === "range"
          ? select(this, code.MAXIMUM)
          : original._maximum.get!.call(this);
      },
    },
  });

  prototype._attributeChangeSteps = function (name, old, value, namespace) {
    const entering = namespace === null && name === "type" && this.type === "range";
    const previous = entering && dirty.has(this) ? this._getValue() : null;
    _attributeChangeSteps.call(this, name, old, value, namespace);
    if (namespace !== null) return;
    if (name === "type" && reflected.has(this.type)) dirty.delete(this);
    if (this.type !== "range" || !["type", "value", "min", "max", "step"].includes(name)) return;
    if (!dirty.has(this)) return restore(this);
    const current = parse(previous ?? this._getValue());
    original.valueAsNumber.set!.call(this, select(this, code.SANITIZE, current));
  };
  prototype._formReset = function () {
    _formReset.call(this);
    dirty.delete(this);
    if (this.type === "range") restore(this);
  };
  prototype._cloningSteps = function (copy) {
    _cloningSteps.call(this, copy);
    if (dirty.has(this)) dirty.add(copy);
  };
  prototype._isStepAligned = function (value) {
    return this.type === "range"
      ? select(this, code.ALIGNED, value) !== 0
      : _isStepAligned.call(this, value);
  };
  prototype._stepUpdate = function (count, up) {
    if (this.type !== "range") return _stepUpdate.call(this, count, up);
    const next = select(this, up ? code.STEP_UP : code.STEP_DOWN, this.valueAsNumber, count);
    if (next === Infinity) {
      const { DOMException } = errors.get(this._globalObject) ?? this._globalObject;
      throw new DOMException("The range has no allowed value step.", "InvalidStateError");
    }
    if (!Number.isNaN(next)) write(this, next);
  };
}
