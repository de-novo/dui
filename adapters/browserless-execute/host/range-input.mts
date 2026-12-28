// The DOM implementation owns the control's value, selector invalidation,
// clone and reset steps. Web IDL still checks receivers, converts arguments
// and queues custom element reactions before entering these hooks.
import input from "jsdom/lib/jsdom/living/nodes/HTMLInputElement-impl.js";
import { putText, rangeInput as code, rangeState as state, rules } from "../worker-rules.mts";

type Input = typeof input.implementation.prototype;
type Page = Input["_globalObject"];
const errors = new WeakMap<Page, Pick<Page, "TypeError" | "DOMException">>();

export function bindRangeInput(page: Page) {
  errors.set(page, { TypeError: page.TypeError, DOMException: page.DOMException });
}

const monthDecoder = new TextDecoder();

function serializeMonth(this: Input, value: number) {
  const length = rules.dui_month(value);
  if (length < 0) {
    const { TypeError } = errors.get(this._globalObject) ?? this._globalObject;
    throw new TypeError("Cannot set an infinite month value.");
  }
  return monthDecoder.decode(new Uint8Array(rules.memory.buffer, rules.dui_bytes(), length));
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
  const nativeSteps = new WeakMap<Input, { converted: boolean }>();
  function action(
    node: Input,
    op: number,
    name = "",
    namespace: string | null = null,
    remembered = false,
  ) {
    const mode = rules.dui_range_mode(putText(node.type));
    return rules.dui_range_action(
      op,
      mode,
      putText(name),
      namespace !== null,
      dirty.has(node),
      remembered,
    );
  }
  function assigned(node: Input) {
    if (action(node, state.WRITE) === state.MARK_DIRTY) dirty.add(node);
  }
  function write(node: Input, value: number | string) {
    original.value.set!.call(node, String(value));
    assigned(node);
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
          assigned(this);
        }
      },
    },
    valueAsNumber: {
      ...original.valueAsNumber,
      set(this: Input, value: number) {
        const next = rules.dui_input_number(rules.dui_range_mode(putText(this.type)), value);
        if (next === state.REJECT_NUMBER) {
          const { TypeError } = errors.get(this._globalObject) ?? this._globalObject;
          throw new TypeError("Cannot set an infinite input value.");
        }
        if (next === state.NATIVE) {
          original.valueAsNumber.set!.call(this, value);
          write(this, this._getValue());
          return;
        }
        write(this, select(this, code.SANITIZE, value));
      },
    },
    valueAsDate: {
      ...original.valueAsDate,
      set(this: Input, value: Date | null) {
        original.valueAsDate.set!.call(this, value);
        write(this, this._getValue());
      },
    },
    // Native steps only request serialization when they commit a value.
    // Comparing the strings would miss a successful same-value write.
    _convertNumberToString: {
      ...original._convertNumberToString,
      get(this: Input) {
        const step = nativeSteps.get(this);
        if (step) step.converted = true;
        if (rules.dui_range_mode(putText(this.type)) === state.MONTH) return serializeMonth;
        return original._convertNumberToString.get!.call(this);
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
    const previous =
      action(this, state.BEFORE_CHANGE, name, namespace) === state.REMEMBER
        ? this._getValue()
        : null;
    _attributeChangeSteps.call(this, name, old, value, namespace);
    const next = action(this, state.AFTER_CHANGE, name, namespace, previous !== null);
    switch (next) {
      case state.CLEAR_DIRTY:
        dirty.delete(this);
        return;
      case state.RESTORE:
        restore(this);
        return;
      case state.CURRENT:
      case state.PREVIOUS: {
        const current = next === state.PREVIOUS ? previous : this._getValue();
        original.valueAsNumber.set!.call(this, select(this, code.SANITIZE, parse(current)));
        return;
      }
    }
  };
  prototype._formReset = function () {
    _formReset.call(this);
    dirty.delete(this);
    if (action(this, state.RESET) === state.RESTORE) restore(this);
  };
  prototype._cloningSteps = function (copy) {
    _cloningSteps.call(this, copy);
    if (action(this, state.CLONE) === state.MARK_DIRTY) dirty.add(copy);
  };
  prototype._isStepAligned = function (value) {
    return this.type === "range"
      ? select(this, code.ALIGNED, value) !== 0
      : _isStepAligned.call(this, value);
  };
  prototype._stepUpdate = function (count, up) {
    if (this.type !== "range") {
      const step = { converted: false };
      nativeSteps.set(this, step);
      try {
        _stepUpdate.call(this, count, up);
      } finally {
        nativeSteps.delete(this);
      }
      if (step.converted) write(this, this._getValue());
      return;
    }
    const next = select(this, up ? code.STEP_UP : code.STEP_DOWN, this.valueAsNumber, count);
    if (next === Infinity) {
      const { DOMException } = errors.get(this._globalObject) ?? this._globalObject;
      throw new DOMException("The range has no allowed value step.", "InvalidStateError");
    }
    if (!Number.isNaN(next)) write(this, next);
  };
}
