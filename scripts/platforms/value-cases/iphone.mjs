// The cases that an iPhone draws: every case of UIKit again and the materials, which are its
// own. The known differences are other ones than under Mac Catalyst.
import phone from "../../../rules/controls/measured/uikit-phone.v1.json" with { type: "json" };
import { BARS } from "./controls.mjs";
import { materials } from "./materials.mjs";
import { popovers } from "./popovers.mjs";

const LABEL = "An iPhone puts the baseline of a label on a whole point, and dui on the device pixel under its place.";
const differences = [
  ["dui does not draw the dark upper edge of pressed letters.", ["text-letterpress"]],
  [LABEL, ["constraint-hugging", "constraint-hugging-last", "constraint-resistance", "constraint-resistance-last", "constraint-glyph-start", "constraint-wrapped", "constraint-baseline", "constraint-last-baseline"]],
  ["The line through words is one point thick on an iPhone and one and a half in dui.", ["text-struck-words"]],
  [BARS.what, ["redacted-lines"]],
];
const gaps = Object.fromEntries(differences.flatMap(([what, names]) => names.map((name) => [name, { of: "dui", what }])));

// The same font calls also run under Catalyst. Supply the runtime recorded
// by the UIKit host, leaving the actual SDK calls and their arguments intact.
const { os, catalyst, idiom } = phone.system;
const environment = { system: { os, catalyst, idiom } };
function withRuntime(node) {
  const facts = node.facts.map(([path, value, unit, more]) =>
    [path, value, unit, { environment, ...more }]);
  return { ...node, facts, ...(node.children ? { children: node.children.map(withRuntime) } : {}) };
}

/// The cases of an iPhone, from those of UIKit: each with its own known difference or none.
export function iphone(uikit) {
  const known = ([name, one]) => {
    const { gap: _ofCatalyst, ...rest } = one;
    rest.root = withRuntime(rest.root);
    return [name, gaps[name] ? { ...rest, gap: gaps[name] } : rest];
  };
  return Object.fromEntries(Object.entries({ ...uikit, ...materials, ...popovers }).map(known));
}
