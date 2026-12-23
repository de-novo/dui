// Pages that lie over each other while one comes, and rows that open: a page below gets darker,
// the one above may have a shadow, and a row slides out from under its own edge.
import { gap, own } from "./motion-table.mjs";
import { partTrack } from "./motion-tracks.mjs";

const percent = (value) => ({ value: value * 100, unit: "percent" });
const constant = (property, value) => ({ property, keyframes: [0, 1].map((offset) => ({ offset, value })) });

/** The two ends of a phase: `away` while the element is not there, `there` while it is. */
const ends = (phase, away, there) => (phase === "enter" ? [away, there] : [there, away]).map((value, offset) => ({ offset, value }));

/** The page below, whose light goes down to `share`. */
function dimmed(share, phase) {
  const light = (amount) => ({ kind: "filters", operations: [{ kind: "brightness", amount }] });
  return [{ property: "filter", keyframes: ends(phase, light(share), light(1)) }];
}

/** The page above. Its `shadow` may be one of the color scheme. */
function covering({ shadow }, { colorScheme }) {
  const above = constant("zIndex", { kind: "number", value: 1 });
  if (!shadow) return [above];
  const { x, y, sigma, color } = own(shadow, colorScheme ?? gap("The shadow depends on the environment: colorScheme")) ?? {};
  return sigma ? [above, constant("boxShadow", { kind: "keyword", value: `${x}px ${y}px ${2 * sigma}px 0px ${color}` })] : [above];
}

/** The element slides out from under its own top edge, where it is cut. */
function opened(phase, platform) {
  const cut = (share) => ({ kind: "clipShape", clips: [{ shape: { inset: { top: percent(share), right: percent(0), bottom: percent(0), left: percent(0) } } }] });
  const moved = ends(phase, [0, { fraction: -1 }], undefined).map(({ offset, value }) => (value ? { offset, value } : { offset }));
  return [partTrack(platform, { part: "translate" }, moved), { property: "clipShape", keyframes: ends(phase, cut(1), cut(0)) }];
}

/** The effect of a rule for a page or a row, or nothing for another rule. */
export function coverEffect(rule, phase, context) {
  if (rule.dims !== undefined) return { tracks: dimmed(rule.dims, phase) };
  // The page is an ordinary one again when nothing moves.
  if (rule.covers) return { tracks: covering(rule.covers, context), fill: "none" };
  return rule.opens ? { tracks: opened(phase, context.platform) } : undefined;
}
