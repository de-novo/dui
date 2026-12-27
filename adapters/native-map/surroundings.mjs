// Facts of an element whose meaning depends on what stands around it: the safe area of the
// screen, the keyboard, the direction of the text, or another fact of the same element.
// rules/input/native-surroundings.v1.json says which rule reads which inputs. The caller gives
// the surroundings as facts of the platform too, such as `widgets.MediaQueryData.padding`.
// A rule puts facts that the registry converts in their place. What is not given is an error
// with its name, never a guess.
import rules from "../../rules/input/native-surroundings.v1.json" with { type: "json" };
import { androidParentRules } from "./android-parents.mjs";
import { androidPartRules } from "./android-parts.mjs";
import { androidWindowRules } from "./android-windows.mjs";
import { appleAnchorRules } from "./apple-anchors.mjs";
import { appleBackgroundRules } from "./apple-backgrounds.mjs";
import { appleFilterRules } from "./apple-filters.mjs";
import { appleImageRules } from "./apple-images.mjs";
import { appleMaskRules } from "./apple-masks.mjs";
import { applePlaceRules } from "./apple-places.mjs";
import { appleSizeRules } from "./apple-sizes.mjs";
import { appleStrokeRules } from "./apple-strokes.mjs";
import { appleViewRules } from "./apple-views.mjs";
import { appleWeightRules } from "./apple-weights.mjs";
import { callbackRules } from "./callback-results.mjs";
import { carouselRules } from "./carousel-items.mjs";
import { withChosen } from "./chosen-values.mjs";
import { composeDefaultRules } from "./compose-defaults.mjs";
import { composeRules } from "./compose-places.mjs";
import { flutterRules } from "./flutter.mts";
import { notchRules } from "./drawing.mts";
import { directionRules } from "./own-direction.mjs";
import { sixDecimals } from "./rust.mts";
import { edgeRules } from "./edge-texts.mjs";
import { gtkDesktopRules, gtkValues } from "./gtk-desktop.mjs";
import { gtkPlaceRules } from "./gtk-places.mjs";
import { gtkSizeRules } from "./gtk-sizes.mjs";
import { insetRules } from "./screen-insets.mjs";
import { display, measurement } from "./placement.mjs";
import { pairRules } from "./paired-facts.mjs";
import { scrollRules } from "./scroll-facts.mjs";
import { withStateBlocks } from "./state-blocks.mjs";
import { toolbarRules } from "./toolbar-places.mjs";
import { transformedColorRules } from "./transformed-colors.mjs";
import { Missing } from "./missing-fact.mjs";

/** The operations of every module by name. A name that two of them have would hide one. */
function allOf(modules) {
  const entries = modules.flatMap(Object.entries);
  const names = entries.map(([name]) => name);
  const twice = names.find((name, at) => names.indexOf(name) !== at);
  if (twice) throw new Error(`Two rules are called ${twice}`);
  return Object.fromEntries(entries);
}
const OPERATIONS = allOf([
  androidParentRules, androidPartRules, androidWindowRules, appleAnchorRules, appleBackgroundRules, appleFilterRules, appleImageRules, appleMaskRules, applePlaceRules, appleSizeRules, appleStrokeRules, appleViewRules, appleWeightRules, callbackRules, carouselRules,
  composeDefaultRules, composeRules, directionRules, edgeRules, flutterRules,
  gtkDesktopRules, gtkPlaceRules, gtkSizeRules, insetRules, notchRules(Missing), pairRules, scrollRules, toolbarRules, transformedColorRules,
]);
const byInput = new Map();
for (const [platform, { rules: list }] of Object.entries(rules.platforms))
  for (const rule of list) for (const input of rule.inputs) byInput.set(`${platform}/${input}`, rule);

/** The rule that reads an input together with its surroundings, or `undefined`. */
export const surroundingRule = (platform, path) => byInput.get(`${platform}/${path}`);

const bare = (value) => (value !== null && typeof value === "object" && !Array.isArray(value) && Object.keys(value).length === 1 && "value" in value ? value.value : value);

/** A value with every number in it rounded, so that each version of Node.js gives the same. */
export function rounded(value) {
  if (typeof value === "number") return Number.isFinite(value) ? sixDecimals(value) : value;
  if (Array.isArray(value)) return value.map(rounded);
  return value !== null && typeof value === "object" ? Object.fromEntries(Object.entries(value).map(([name, item]) => [name, rounded(item)])) : value;
}

/** A fact of the screen in physical pixels, from which the platform makes the wanted one. */
function fromScreen(platform, around, wanted) {
  const { ratio, facts = {} } = rules.platforms[platform]?.screen ?? {};
  const own = around.findLast(({ path }) => wanted.some((name) => facts[name] === path));
  const scale = around.findLast(({ path }) => path === ratio)?.value;
  if (!own || !scale) return;
  function pixels(value) {
    if (typeof value === "number") return measurement(value);
    if (!value || typeof value !== "object") return null;
    return Object.fromEntries(Object.entries(value).map(([name, item]) => [name, pixels(item)]));
  }
  return { value: display("screenPoints", { pixels: pixels(own.value), scale: measurement(scale) }) };
}

/** What reads the surroundings: the value of the first of some names that the caller gives.
 * `ifGiven` reads a fact that the platform has a usual value for. */
function reader(platform, given) {
  const nameOf = ({ path, on }) => (on ? `${path}@${on}` : path);
  const around = given.filter((fact) => fact.platform === platform);
  const find = (wanted) => around.findLast((fact) => wanted.includes(nameOf(fact))) ?? fromScreen(platform, around, wanted);
  const read = (names, what) => {
    const found = find([names].flat());
    if (!found) throw new Missing(`It depends on ${what}, and the facts around the element do not include ${[names].flat()[0]}`);
    return bare(found.value);
  };
  return Object.assign(read, { ifGiven: (names) => bare(find([names].flat())?.value) });
}

/** The facts with those of every rule in the place of the facts it reads. */
export function withSurroundings(facts, around = []) {
  const ruleOf = (fact) => surroundingRule(fact.platform, fact.path);
  const held = withStateBlocks(facts, around, (platform) => rules.platforms[platform]?.states);
  let found = withChosen(gtkValues(held), (platform) => rules.platforms[platform]?.values, (platform) => reader(platform, around));
  for (const rule of new Set(found.map(ruleOf))) {
    // An earlier rule may have changed or dropped a fact of this one.
    const read = found.filter((fact) => !fact.dropped && ruleOf(fact) === rule);
    if (!rule || !read.length) continue;
    const [{ platform }] = read;
    const given = (name) => bare(read.findLast(({ path }) => path.endsWith(`.${name}`))?.value);
    const others = found.filter((fact) => !read.includes(fact));
    const named = (name) => others.findLast(({ path }) => path.endsWith(`.${name}`));
    const near = (name) => bare(named(name)?.value);
    const used = new Set(read);
    const take = (name) => used.add(named(name));
    const like = (path, value, more) => ({ ...read[0], unit: undefined, ...more, path, value: rounded(value) });
    try {
      const change = OPERATIONS[rule.by]({ rule, read, given, near, take, facts: found, environment: around, around: reader(platform, around), like });
      if (change.error) throw new Missing(change.error);
      for (const i of change.take ?? []) used.add(found[i]);
      const at = found.indexOf(read[0]);
      // `instead` has facts for the place of a single one, where their order counts.
      const rest = (list, start = 0) => list.flatMap((fact, index) => change.instead?.get(fact) ?? (used.has(fact) ? [] : [change.changes?.[start + index] ?? change.change?.(fact) ?? fact]));
      found = [...rest(found.slice(0, at)), ...(change.gives ?? []), ...rest(found.slice(at), at), ...(change.last ?? [])];
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      found = found.map((fact) => (read.includes(fact) ? { ...fact, value: undefined, problem: error.message } : fact));
    }
  }
  return found.filter((fact) => !fact.dropped);
}
