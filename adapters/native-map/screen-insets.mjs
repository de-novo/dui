// Widgets that keep clear of the system bars and of the keyboard. The insets are facts of the
// screen; the widget says on which edges it follows them.
import { Missing } from "./missing-fact.mjs";

const EDGES = ["left", "top", "right", "bottom"];
const dp = (value) => ({ value, unit: "dp" });
const lengthOf = (value) => (value === undefined || value === null ? 0 : typeof value === "number" ? value : value.value);

/** Four lengths of a value such as `{ top: 24 }`, where an edge that is left out is zero. */
function edgesOf(value, what) {
  const edges = Object.fromEntries(EDGES.map((edge) => [edge, lengthOf(value?.[edge])]));
  if (!Object.values(edges).every(Number.isFinite)) throw new Missing(`${what} is not four lengths`);
  return edges;
}
const paddingOf = (edges) => Object.fromEntries(EDGES.filter((edge) => edges[edge] > 0).map((edge) => [edge, dp(edges[edge])]));

export const insetRules = {
  /** Padding as wide as the safe area on each edge that the widget asks for, and at least
   * `minimum`. `edges` are the edges when the widget names none. */
  safeArea({ rule, given, around, like }) {
    if (rule.switch && given(rule.switch) === false) return {};
    const edges = (rule.edges ?? EDGES).filter((edge) => given(edge) !== false);
    const insets = { ...edgesOf(around(rule.padding, "the safe area of the screen"), rule.padding) };
    if (given("maintainBottomViewPadding") === true) insets.bottom = edgesOf(around(rule.viewPadding, "the safe area under the keyboard"), rule.viewPadding).bottom;
    const least = edgesOf(given("minimum"), "minimum");
    const wide = Object.fromEntries(EDGES.map((edge) => [edge, Math.max(edges.includes(edge) ? insets[edge] : 0, least[edge])]));
    return { gives: [like(rule.gives, paddingOf(wide), rule.on ? { on: rule.on } : {})] };
  },

  /** The least and greatest size of a window, which its platform counts in physical pixels. */
  viewLimits({ rule, read, around, like }) {
    const ratio = around(rule.ratio, "the pixels of the screen in one point");
    const limits = read.map(({ path, value }) => [path.split(".").at(-1), value === "infinity" ? { value } : dp(lengthOf(value) / ratio)]);
    return { gives: [like(rule.gives, Object.fromEntries(limits))] };
  },

  /** Room for the keyboard under the content of a page. */
  keyboard({ rule, read, given, around, like }) {
    const name = read[0].path.split(".").at(-1);
    if (given(name) === false) return {};
    const { bottom } = edgesOf(around(rule.insets, "the height of the keyboard"), rule.insets);
    return { gives: [like(rule.gives, paddingOf({ bottom }))] };
  },
};
