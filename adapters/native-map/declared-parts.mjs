// What a widget declares for one of its states or for a part of its own, such as the thumb of a
// slider: the lists in `parts` that a style conversion returns beside the style of the element.
// They are on show or not by the states of the control (`ControlState` of the source model).
const CHILD = /^(?:page|child|item|cell|sliver|row)(?:-(\d+))?$/;
const STATES = new Set(["disabled", "checked", "mixed", "selected", "hovered", "pressed", "focused", "expanded", "error", "indeterminate", "inactive"]);

/** Whether the control is in a state such as `disabled/selected`; `undefined` for a state that no
 * control says. A control that is on is `checked`, also where its toolkit calls it selected. */
function isIn(states, state) {
  const names = state?.split("/") ?? [];
  if (names.some((name) => STATES.has(name) && !states.includes(name) && !(name === "selected" && states.includes("checked")))) return false;
  return names.every((name) => STATES.has(name)) || undefined;
}

/** The declarations of the states that the control is in, and what stays open: a part of a control
 * keeps the style of its look, because the model has no place for another one. */
export function shownParts(parts, type, { state: states = [] } = {}) {
  const found = { style: [], unresolvedStyle: [] };
  for (const { on, state, style = [], unresolvedStyle = [] } of parts) {
    const isShown = isIn(states, state);
    if (isShown === false) continue;
    found.unresolvedStyle.push(...unresolvedStyle);
    if (isShown && !on) found.style.push(...style);
    else for (const { property, from } of style) found.unresolvedStyle.push({ ...from, reason: `The ${property} of ${[on, state].filter(Boolean).join(" in the state ")} of ${type} has no place in the model` });
  }
  return found;
}

/** What a container that is no control declares for its children (the width of a page, the share of
 * a box) goes to them, after their own size, because a container decides last. The rest comes back. */
export function withChildParts(parts, children) {
  return parts.filter(({ on, state, style = [], unresolvedStyle = [] }) => {
    const [name, place] = CHILD.exec(on ?? "") ?? [];
    const dressed = place ? children.slice(place - 1, place) : children;
    if (!name || state || unresolvedStyle.length || dressed.some(({ kind }) => kind !== "element")) return true;
    for (const child of dressed) child.style = [...(child.style ?? []), ...style];
    return false;
  });
}
