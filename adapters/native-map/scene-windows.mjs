// The size of a window of SwiftUI. Measured on macOS 26.5 with a window that opens: `defaultSize` is
// the size of the whole window with its title bar, and never smaller than what the content needs. A
// window that is zoomed takes the ideal size of its content when the scene asks for that. Once a
// person has given the window a size, that one holds (`frame`).
import { Missing } from "./missing-fact.mjs";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

const LEAST = { width: "minWidth", height: "minHeight" };

export const sceneWindowActions = {
  /** The size with which a window opens, or one side of it. `rule` names the arguments that take its
   * place. */
  opensAt(found, value, { rule: { side, frame, zoomed }, given }) {
    const [width, height] = Array.isArray(value) ? value : [value?.width, value?.height];
    const sides = Object.entries(side ? { [side]: value } : { width, height });
    if (!sides.every(([, length]) => Number.isFinite(length))) return false;
    if (given[frame] !== undefined || given[zoomed] === true) return;
    for (const [name, length] of sides) found.style.push([name, length], [LEAST[name], "min-content"]);
  },

  /** The size that a zoomed window takes. */
  zoomsTo(found, value, { rule, given }) {
    if (given[rule.frame] !== undefined || given[rule.zoomed] !== true) return;
    if (lastName(value) !== "fitToContent") throw new Missing("The size of the screen, which a zoomed window fills");
    found.style.push(["width", "max-content"], ["height", "max-content"]);
  },
};
