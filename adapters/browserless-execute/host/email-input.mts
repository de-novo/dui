// Load before jsdom takes its references to the native form helpers. These
// are shared by all Windows. Keep the public bindings, validation callbacks
// and each input's live ValidityState intact.
// @ts-expect-error jsdom has no declarations for its internal form helpers.
import controls from "jsdom/lib/jsdom/living/helpers/form-controls.js";
import { putUnits, readUnits, rules } from "../worker-rules.mts";

interface Input {
  readonly type: string;
  value: string;
  hasAttributeNS(namespace: null, name: string): boolean;
  _attributeChangeSteps(
    name: string,
    before: string | null,
    after: string | null,
    namespace: string | null,
  ): void;
}

const { sanitizeValueByType } = controls;
controls.isValidEmailAddress = (value: string, multiple = false) => {
  putUnits(value);
  return rules.dui_email_valid(multiple) !== 0;
};

controls.sanitizeValueByType = (input: Input, value: string) => {
  if (input.type !== "email") return sanitizeValueByType(input, value);
  const multiple = input.hasAttributeNS(null, "multiple");
  const address = putUnits(value);
  const length = rules.dui_email_sanitize(multiple);
  // Sanitization can only remove code units.
  return length === value.length ? value : readUnits(address, length);
};

// Observe both attribute and IDL writes on the implementation, before
// reactions run. A page can shadow any property on its public wrapper.
export function installEmailInput(prototype: Input) {
  const change = prototype._attributeChangeSteps;
  prototype._attributeChangeSteps = function (name, before, after, namespace) {
    change.call(this, name, before, after, namespace);
    if (namespace !== null || name !== "multiple" || this.type !== "email") return;
    const current = this.value;
    const normalized = controls.sanitizeValueByType(this, current);
    if (rules.dui_email_resanitize(before !== null, after !== null, current !== normalized))
      this.value = normalized;
  };
}
