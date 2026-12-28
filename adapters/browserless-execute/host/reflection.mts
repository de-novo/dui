// Keep live DOM receivers, page exceptions and conversion hooks in the host.
// Rust selects the IDL conversion and the resulting attribute mutation.
import element from "jsdom/lib/generated/idl/HTMLElement.js";
import reactions from "jsdom/lib/jsdom/living/helpers/custom-elements.js";
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { hiddenKeyword, putText, reflection as code, rules } from "../worker-rules.mts";

type Page = Window & typeof globalThis;

// Read the underlying attributes even if the application shadows a property
// or replaces an accessor. Mounted evidence does not call application code.
export function mountedFlags(node: Element) {
  const impl = idlUtils.implForWrapper(node);
  const hidden = impl.getAttributeNS(null, "hidden");
  const kind =
    hidden === null
      ? code.ABSENT
      : rules.dui_reflect(code.READ_HIDDEN, code.TEXT, 0, putText(hidden));
  const inert = impl.getAttributeNS(null, "inert") !== null;
  const aria = impl.getAttributeNS(null, "aria-hidden");
  return rules.dui_mounted_flags(kind, inert, putText(aria ?? ""));
}

export function installReflection(page: Page) {
  const Type = page.TypeError;
  const { apply } = page.Reflect;
  const concat = page.String.prototype.concat;

  function owner(
    receiver: unknown,
  ): Pick<Element, "getAttributeNS" | "setAttributeNS" | "removeAttributeNS"> {
    // Form and select elements have proxy-backed Web IDL wrappers. Accept
    // only the wrapper that the DOM itself associates with the element.
    try {
      if (element.is(receiver)) {
        const implementation = idlUtils.implForWrapper(receiver);
        if (idlUtils.wrapperForImpl(implementation) === receiver) return implementation;
      }
    } catch {
      // A revoked proxy cannot be inspected. Throw in the accessor's Window.
    }
    throw new Type("Illegal invocation");
  }
  function transfer(operation: number, input: unknown) {
    if (input === undefined || input === null)
      return rules.dui_reflect(operation, code.NULLISH, 0, 0);
    if (typeof input === "string")
      return rules.dui_reflect(operation, code.TEXT, 0, putText(input));
    if (typeof input === "boolean" || typeof input === "number")
      return rules.dui_reflect(operation, code.SCALAR, Number(input), 0);
    return rules.dui_reflect(operation, input === 0n ? code.ZERO_BIGINT : code.OTHER, 0, 0);
  }
  function read(receiver: unknown, name: string, operation: number) {
    const value = owner(receiver).getAttributeNS(null, name);
    switch (transfer(operation, value)) {
      case code.ABSENT:
        return false;
      case code.PRESENT:
        return true;
      case code.UNTIL_FOUND:
        return hiddenKeyword;
      default:
        throw new Error("Invalid attribute read.");
    }
  }
  function write(receiver: unknown, name: string, operation: number, value: unknown) {
    const node = owner(receiver);
    let action = transfer(operation, value);
    if (action === code.TO_STRING) {
      // Call the original realm intrinsic once, after the receiver check.
      // The conversion may throw or reenter either accessor.
      action = transfer(operation, apply(concat, "", [value as string]));
    }
    // Reentering the public setAttributeNS binding would convert the name
    // and value again using the page's mutable String. Keep CEReactions.
    reactions.ceReactionsPreSteps();
    try {
      switch (action) {
        case code.ABSENT:
          return node.removeAttributeNS(null, name);
        case code.PRESENT:
        case code.UNTIL_FOUND:
          return node.setAttributeNS(null, name, action === code.PRESENT ? "" : hiddenKeyword);
        default:
          throw new Error("Invalid attribute write.");
      }
    } finally {
      reactions.ceReactionsPostSteps();
    }
  }

  const accessors = Object.getOwnPropertyDescriptors({
    get hidden() {
      return read(this, "hidden", code.READ_HIDDEN);
    },
    set hidden(input: unknown) {
      write(this, "hidden", code.WRITE_HIDDEN, input);
    },
    get inert() {
      return read(this, "inert", code.READ_BOOLEAN);
    },
    set inert(input: unknown) {
      write(this, "inert", code.WRITE_BOOLEAN, input);
    },
  });
  for (const descriptor of Object.values(accessors)) {
    Object.setPrototypeOf(descriptor.get!, page.Function.prototype);
    Object.setPrototypeOf(descriptor.set!, page.Function.prototype);
  }
  Object.defineProperties(page.HTMLElement.prototype, accessors);
}
