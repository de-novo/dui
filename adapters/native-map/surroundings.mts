// Facts of an element whose meaning depends on what stands around it: the safe area of the
// screen, the keyboard, the direction of the text, or another fact of the same element.
// rules/input/native-surroundings.v1.json says which rule reads which inputs. The caller gives
// the surroundings as facts of the platform too, such as `widgets.MediaQueryData.padding`.
// A rule puts facts that the registry converts in their place. What is not given is an error
// with its name, never a guess.
import rules from "../../rules/input/native-surroundings.v1.json" with { type: "json" };
import { androidPartRules } from "./android-parts.mjs";
import { androidWindowRules } from "./android-windows.mjs";
import { appleBackgroundRules, appleMaskRules } from "./modifiers.mts";
import {
  appleChoices,
  appleFilterRules,
  appleImageRules,
  appleSizeRules,
  appleStrokeRules,
  appleViewRules,
  appleWeightRules,
} from "./appearance.mts";
import { applePlaceRules } from "./apple-places.mjs";
import { callbackRules, display, measurement, plan, resolve } from "./observations.mts";
import { flutterRules } from "./flutter.mts";
import { notchRules } from "./drawing.mts";
import { directionRules } from "./own-direction.mjs";
import { project } from "./rust.mts";
import { edgeRules } from "./edge-texts.mjs";
import { gtkDesktopRules, gtkValues } from "./gtk-desktop.mjs";
import { gtkPlaceRules } from "./gtk-places.mjs";
import { gtkSizeRules } from "./gtk-sizes.mjs";
import {
  androidParentRules,
  appleAnchorRules,
  carouselRules,
  composeDefaultRules,
  composeRules,
  insetRules,
  pairRules,
  scrollRules,
  toolbarRules,
} from "./scroll-facts.mts";
import { transformedColorRules } from "./transformed-colors.mjs";
import { Missing } from "./missing-fact.mts";
import { composeChoices } from "./compose-choices.mjs";
import { flutterChoices } from "./flutter-choices.mts";
import { androidValue } from "./android-host.mts";
import { changeRules } from "./content.mts";
import { stoppedValue } from "./stopped-animations.mts";

type Fact = Record<string, any>;
const platforms: Record<string, Fact> = rules.platforms;
const registry = project(
  "surrounding_index",
  [
    androidParentRules,
    androidPartRules,
    androidWindowRules,
    appleAnchorRules,
    appleBackgroundRules,
    appleFilterRules,
    appleImageRules,
    appleMaskRules,
    applePlaceRules,
    appleSizeRules,
    appleStrokeRules,
    appleViewRules,
    appleWeightRules,
    callbackRules,
    carouselRules,
    composeDefaultRules,
    composeRules,
    directionRules,
    edgeRules,
    flutterRules,
    gtkDesktopRules,
    gtkPlaceRules,
    gtkSizeRules,
    insetRules,
    notchRules(Missing),
    pairRules,
    scrollRules,
    toolbarRules,
    transformedColorRules,
  ],
  platforms,
);
if (registry.duplicate) throw new Error(`Two rules are called ${registry.duplicate}`);
export const surroundingRule = (platform: string, path: string) =>
  registry.index[`${platform}/${path}`];
export const rounded = (value: unknown) => project("surrounding_round", value);
const ports = {
  measurement,
  display,
  plan,
  kind: (v: unknown) => typeof v,
  lastName: (path: string) => path.split(".").at(-1),
};
export const withStateBlocks = (
  facts: Fact[],
  around: Fact[],
  tableOf: (platform: string) => unknown,
): Fact[] => project("state_blocks", facts, around, tableOf, ports, null);

function reader(platform: string, around: Fact[]) {
  const find = (names: unknown) =>
    project("surrounding_read", platform, around, names, platforms[platform]?.screen, ports, null);
  const read = (names: unknown, what: string) => {
    const result = find(names);
    if ("missing" in result)
      throw new Missing(
        `It depends on ${what}, and the facts around the element do not include ${result.missing}`,
      );
    return result.value;
  };
  return Object.assign(read, { ifGiven: (names: unknown) => find(names).value });
}

const lookup = (map: Map<object, unknown>, fact: object) => map.get(fact);
export function withSurroundings(facts: Fact[], around: Fact[] = []): Fact[] {
  const held = withStateBlocks(facts, around, (platform) => platforms[platform]?.states);
  let found = withChosen(
    gtkValues(held),
    (platform) => platforms[platform]?.values,
    (platform) => reader(platform, around),
  );
  for (const rule of project("surrounding_rules", found, registry.index)) {
    const { read, others } = project("surrounding_group", found, registry.index, rule);
    if (!read.length) continue;
    const used = new Set(read);
    const given = (name: string) => project("surrounding_named", read, name, false);
    const near = (name: string) => project("surrounding_named", others, name, false);
    const take = (name: string) => used.add(project("surrounding_named", others, name, true));
    const like = (path: string, value: unknown, more?: Fact) =>
      project("surrounding_like", read[0], path, value, more);
    try {
      const change = registry.operations[rule.by]({
        rule,
        read,
        given,
        near,
        take,
        facts: found,
        environment: around,
        around: reader(read[0].platform, around),
        like,
      });
      if (change.error) throw new Missing(change.error);
      const reply = project("surrounding_apply", found, read, [...used], change, lookup);
      if (reply.failed) throw reply.error;
      found = reply.value;
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      found = project("surrounding_problem", found, read, error.message);
    }
  }
  return project("surrounding_finish", found);
}

const selection = {
  choices: { ...appleChoices, ...composeChoices, ...flutterChoices },
  androidValue,
  changeRules,
  stoppedValue,
  resolve,
  serialize: JSON.stringify,
};
export function withChosen(
  facts: Fact[],
  valuesOf: (platform: string) => unknown,
  readerOf: (platform: string) => unknown,
): Fact[] {
  return facts.map((fact) => {
    try {
      const result = project("surrounding_pick", fact, valuesOf, readerOf, selection, null);
      if (result.problem) throw new Missing(result.problem);
      return result.value;
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      return { ...fact, value: undefined, problem: error.message };
    }
  });
}
