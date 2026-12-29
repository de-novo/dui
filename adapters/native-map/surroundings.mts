// Live bindings of the facts whose meaning depends on what stands around the
// element. The registry holds the rule functions of every platform.
import rules from "../../rules/input/native-surroundings.v1.json" with { type: "json" };
import { around as run, appleChoices } from "./appearance.mts";
import * as appearance from "./appearance.mts";
import * as visual from "./visual-context.mts";
import * as scroll from "./scroll-facts.mts";
import { gtkDesktopRules, gtkPlaceRules, gtkSizeRules, gtkValues } from "./gtk-context.mts";
import { androidPartRules, androidWindowRules, composeChoices } from "./android-context.mts";
import { androidValue } from "./android-host.mts";
import { appleBackgroundRules, appleMaskRules } from "./modifiers.mts";
import { callbackRules, display, measurement, plan, resolve } from "./observations.mts";
import { flutterRules } from "./flutter.mts";
import { notchRules } from "./drawing.mts";
import { Missing } from "./missing-fact.mts";
import { changeRules } from "./content.mts";
import { stoppedValue } from "./stopped-animations.mts";

type Fact = Record<string, any>;
const modules = [
  appearance.appleFilterRules,
  appearance.appleImageRules,
  appearance.appleSizeRules,
  appearance.appleStrokeRules,
  appearance.appleViewRules,
  appearance.appleWeightRules,
  visual.applePlaceRules,
  visual.directionRules,
  visual.edgeRules,
  visual.transformedColorRules,
  scroll.androidParentRules,
  scroll.appleAnchorRules,
  scroll.carouselRules,
  scroll.composeDefaultRules,
  scroll.composeRules,
  scroll.insetRules,
  scroll.pairRules,
  scroll.scrollRules,
  scroll.toolbarRules,
  androidPartRules,
  androidWindowRules,
  appleBackgroundRules,
  appleMaskRules,
  callbackRules,
  flutterRules,
  gtkDesktopRules,
  gtkPlaceRules,
  gtkSizeRules,
  notchRules(Missing),
];
const ports = {
  appleChoices,
  composeChoices,
  gtkValues,
  androidValue,
  changeRules,
  stoppedValue,
  resolve,
  serialize: JSON.stringify,
  measurement,
  display,
  plan,
  kind: (value: unknown) => typeof value,
  lookup: (map: Map<object, unknown>, fact: object) => map.get(fact),
};
const world = run("surrounded.world", undefined, modules, rules.platforms, ports);
export const withStateBlocks = (
  facts: Fact[],
  around: Fact[],
  tableOf: (platform: string) => unknown,
): Fact[] => run("surrounded.blocks", world, facts, around, tableOf);
export const withSurroundings = (facts: Fact[], around?: Fact[]): Fact[] =>
  run("surrounded.facts", world, facts, around);
