// The steps of a Flutter `Stepper`. A step does not know its place: the list gives each of them
// its number, whether it is the first or the last, whether it is open and whether the line above
// it belongs to an active step. In a list that lies, the headers stand in one row and the open
// step's content stands below them all.
//
// https://api.flutter.dev/flutter/material/Stepper-class.html
import { isDeepStrictEqual } from "node:util";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const isStep = (value) => !!value && typeof value === "object" && typeof value.type === "string";
/** The facts that hold, each as the number 1. */
const holding = (facts) => Object.fromEntries(Object.entries(facts).filter(([, holds]) => holds).map(([name]) => [name, 1]));

/** The buttons below the content of the open step: those of the app, or the two that Flutter
 * writes itself. A button without a callback is disabled. */
function buttonsOf({ controlsBuilder: own, onStepContinue, onStepCancel }, speaker) {
  if (own != null) return { numbers: {}, slots: { controls: [own].flat() } };
  return {
    numbers: holding({ "can-continue": onStepContinue != null, "can-cancel": onStepCancel != null }),
    slots: { continue: [speaker.say("material.continueButtonLabel")], cancel: [speaker.say("material.cancelButtonLabel")] },
  };
}

function put(found, { numbers, slots }) {
  Object.assign(found.numbers, numbers);
  for (const [slot, items] of Object.entries(slots)) (found.slots[slot] ??= []).push(...items);
}

export const stepsActions = {
  steps(found, value, { given, speaker }) {
    const open = given.currentStep ?? 0;
    if (!Array.isArray(value) || !value.every(isStep) || !Number.isInteger(open)) return false;
    const isLying = lastName(given.type) === "horizontal";
    const argumentsOf = (step) => step?.arguments ?? {};
    const isLabelled = value.some((step) => argumentsOf(step).label != null);
    const buttons = buttonsOf(given, speaker);
    const steps = value.map((step, index) => {
      const isOpen = index === open && !isLying;
      const numbers = holding({
        lying: isLying,
        labelled: isLying && isLabelled,
        "first-step": index === 0,
        "last-step": index === value.length - 1,
        "after-active": argumentsOf(value[index - 1]).isActive === true,
        open: isOpen,
      });
      const place = { numbers: { ...numbers, ...(isOpen ? buttons.numbers : {}) }, slots: { number: [String(index + 1)], ...(isOpen ? buttons.slots : {}) } };
      const { content, ...header } = argumentsOf(step);
      return { ...step, arguments: { ...(isOpen ? { content } : {}), ...header, place } };
    });
    put(found, { numbers: holding({ lying: isLying }), slots: { content: steps } });
    if (!isLying || !value[open]) return;
    const { content } = argumentsOf(value[open]);
    put(found, { ...buttons, slots: { ...(content == null ? {} : { body: [content].flat() }), ...buttons.slots } });
  },
  /** What the list said about the place of this step. */
  place(found, value) {
    if (!value || !isDeepStrictEqual(Object.keys(value).sort(), ["numbers", "slots"])) return false;
    put(found, value);
  },
};
