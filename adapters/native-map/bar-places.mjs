// Where the parts of a bar stand beside each other, which depends on their widths, and what a
// bar leaves for the page under or over it.
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };

export const barRules = {
  /** A title in the middle of its bar, moved aside where a button reaches it. */
  middleOfBar({ rule, read, given, near, around, like }) {
    if (given(read[0].path.split(".").at(-1)) !== true) return {};
    const width = (name, what) => numberOf(around(name, what)?.width, name);
    const [bar, middle] = [width(rule.bar, "the width of the bar"), width(rule.middle, "the width of the title")];
    const [leading, trailing] = [width(rule.leading, "the width of the buttons before the title"), width(rule.trailing, "the width of the buttons after the title")];
    const spacing = numberOf(near(rule.spacing) ?? rule.usual, rule.spacing);
    const centered = (bar - middle) / 2;
    const reaches = centered + middle > bar - trailing;
    const start = reaches ? bar - trailing - middle - spacing : Math.max(centered, leading + spacing);
    return { gives: [like(rule.gives, start, { ...dp, on: rule.on })] };
  },

  /** The page starts under a bar, or goes on behind it. */
  behindBar({ rule, read, given, around, like }) {
    const isBehind = given(read[0].path.split(".").at(-1)) === true;
    const height = numberOf(around(rule.bar, "the height of the bar")?.height, rule.bar);
    return { gives: [like(rule.gives, isBehind ? 0 : height, { ...dp, on: rule.on })] };
  },

  /** The mark under a tab is as wide as the tab, or as its label. */
  tabMark({ rule, given, around, like }) {
    if (given("indicatorSize") === "tab") return { gives: [like(rule.gives, "infinity", { on: rule.on })] };
    return { gives: [like(rule.gives, numberOf(around(rule.label, "the width of the tab label")?.width, rule.label), { ...dp, on: rule.on })] };
  },

  /** An action that takes more than its share of a bar goes to a line of its own. */
  actionLine({ rule, given, around, like }) {
    const [action, bar] = [rule.action, rule.bar].map((name) => numberOf(around(name, "the widths of the bar and of its action")?.width, name));
    if (action / bar <= numberOf(given("actionOverflowThreshold"), "actionOverflowThreshold")) return {};
    return { gives: rule.gives.map(({ path, value, unit, on }) => like(path, value, { unit, on })) };
  },
};
