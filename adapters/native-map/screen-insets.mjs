// The host reads measured edges in source order. Rust selects the winning
// lengths, including minima on edges that do not follow the safe area.
import { Missing } from "./missing-fact.mjs";
import { place } from "./placement.mjs";

const EDGES = ["left", "top", "right", "bottom"];
const lengthOf = (value) => (value === undefined || value === null ? 0 : typeof value === "number" ? value : value.value);

function edgesOf(value, what) {
  const edges = Object.fromEntries(EDGES.map((edge) => [edge, lengthOf(value?.[edge])]));
  if (!Object.values(edges).every(Number.isFinite)) throw new Missing(`${what} is not four lengths`);
  return edges;
}

// Preserve the sign of a zero ratio and exceptional inputs across JSON.
function physical(value) {
  const number = +value;
  if (Object.is(number, -0)) return "-0";
  return Number.isFinite(number) ? number : String(number);
}

export const insetRules = {
  safeArea({ rule, given, around, like }) {
    if (rule.switch && given(rule.switch) === false) return {};
    const enabled = Object.fromEntries((rule.edges ?? EDGES).map((edge) => [edge, given(edge)]));
    const padding = edgesOf(around(rule.padding, "the safe area of the screen"), rule.padding);
    const viewPadding = given("maintainBottomViewPadding") === true ? edgesOf(around(rule.viewPadding, "the safe area under the keyboard"), rule.viewPadding) : undefined;
    const minimum = edgesOf(given("minimum"), "minimum");
    const value = place({ viewport: "safeArea" }, { enabled, edges: rule.edges, padding, viewPadding, minimum });
    return { gives: [like(rule.gives, value, rule.on ? { on: rule.on } : {})] };
  },

  viewLimits({ rule, read, around, like }) {
    const ratio = physical(around(rule.ratio, "the pixels of the screen in one point"));
    const limits = read.map(({ path, value }) => ({ path, value: value === "infinity" ? value : physical(lengthOf(value)) }));
    const sizes = place({ viewport: "viewLimits" }, { ratio, limits });
    for (const size of Object.values(sizes)) if (size.unit && typeof size.value === "string") size.value = Number(size.value);
    return { gives: [like(rule.gives, sizes)] };
  },

  keyboard({ rule, read, given, around, like }) {
    const name = read[0].path.split(".").at(-1);
    if (given(name) === false) return {};
    const insets = edgesOf(around(rule.insets, "the height of the keyboard"), rule.insets);
    return { gives: [like(rule.gives, place({ viewport: "keyboard" }, insets))] };
  },
};
