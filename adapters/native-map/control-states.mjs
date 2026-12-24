// The states of a control of UIKit, by which an application gives titles, images and colors
// (`UIControl.State`). A state without a value of its own shows the one for `normal`.
// https://developer.apple.com/documentation/uikit/uibutton/setimage(_:for:)
const nameOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const STATES = [["isEnabled", false, "disabled"], ["isHighlighted", true, "highlighted"], ["isSelected", true, "selected"]];

/** The states of a call, in one word: `disabled`, `highlighted+selected`, `normal`. */
const wordOf = (value) => [value].flat().map(nameOf).sort().join("+") || "normal";

const shownState = (given) => STATES.filter(([name, value]) => given[name] === value).map(([, , state]) => state).sort().join("+") || "normal";

/** The setter calls of a control in the order in which they count: those for the state that shows
 * come last, and those for a state that does not show are left out. `ruleOf` finds the rule of a
 * call, whose `inState` names the argument with the state. */
export function callsInState(calls, ruleOf, given) {
  const shown = shownState(given);
  const stateOf = (call) => {
    const { inState } = ruleOf(call.name) ?? {};
    return inState && wordOf(call.arguments?.[inState]);
  };
  const isShown = (call) => stateOf(call) === shown && shown !== "normal";
  return [...calls.filter((call) => [undefined, "normal"].includes(stateOf(call))), ...calls.filter(isShown)];
}
