import type { convertElements } from "./offline-styles.mts";

type Facts = Parameters<typeof convertElements>[0][number];
type Output = ReturnType<typeof convertElements>[number];
type Convert = (facts: Facts) => Output;
type Widget = {
  platform: string;
  type: string;
  location: { file: string; line: number; column: number };
  arguments?: object;
  facts?: Facts;
};
type Point = { node: string; offset: number };
export type ControlNode = {
  id: string;
  control?: {
    kind: string;
    state?: string[];
    parts?: { part: string; state?: string[]; style: Output["style"] }[];
    slots?: Record<string, string[]>;
  };
  children?: ControlNode[];
  style?: Output["style"];
  unresolvedStyle?: { reason: string; text: string }[];
};

// Turns the facts of a platform widget into the `control` of a source-model element. The
// table rules/controls/bindings.v1.json says which class is which control and what its
// arguments mean; the look tables next to it say what the control looks like.
import {
  barSlots,
  settled,
  windowAt,
  arranged,
  listContent,
  layout,
  contextual,
  withoutLimit,
  selectIn,
} from "./tree.mts";
import { bindingFor, changeRules, contentRules, lookOf, nameIn, themeRules } from "./content.mts";
import { plan } from "./observations.mts";
import { tintAt } from "./app-tint.mts";
import { withModelNames, withOwnConstraints } from "./geometry.mts";
import { dates } from "./calendar-interop.mts";
import { asCall, withContentColors } from "./content-host.mts";
import { iconsInside, usualIcons, withIcons } from "./icon-host.mts";
import { defaultContent, readContent, withSelected } from "./content-host.mts";
import { themed } from "./theme-arguments.mts";
import { colorReaders, withThemeColors } from "./theme-colors.mts";
import { withInlineContent } from "./rich-text.mts";
import { withFlutterStyles, withWheelBands } from "./flutter.mts";
import { speakerAt, withLanguage, withWords } from "./local-words.mts";
import { withRoute, withImpliedParts, withDeviceParts, composedArguments } from "./device.mts";
import {
  shownParts,
  withChildParts,
  controlParts,
  factsOfInner,
  factsOfOuter,
  splitFacts,
} from "./parts.mts";
import {
  atPlace,
  statesAt,
  declarations,
  dialogSlots,
  offeredRoom,
  withLastLetter,
  entryControl,
  prepare,
  readControl,
  withBetween,
  withFacts,
} from "./widgets.mts";
import { withStoppedValues } from "./stopped-animations.mts";
import { withParts } from "./tables.mts";

export { bindingFor, readControl };

import { checkedProject } from "./rust.mts";
const ports = {
  barSlots,
  settled,
  windowAt,
  arranged,
  listContent,
  layout,
  contextual,
  withoutLimit,
  selectIn,
  bindingFor,
  changeRules,
  contentRules,
  lookOf,
  nameIn,
  themeRules,
  plan,
  tintAt,
  withModelNames,
  withOwnConstraints,
  calendarOf: dates.bind(undefined, "calendarOf"),
  calendarParts: dates.bind(undefined, "calendarParts"),
  asCall,
  withContentColors,
  iconsInside,
  usualIcons,
  withIcons,
  defaultContent,
  readContent,
  withSelected,
  themed,
  colorReaders,
  withThemeColors,
  withInlineContent,
  withFlutterStyles,
  withWheelBands,
  speakerAt,
  withLanguage,
  withWords,
  withRoute,
  withImpliedParts,
  withDeviceParts,
  composedArguments,
  shownParts,
  withChildParts,
  controlParts,
  factsOfInner,
  factsOfOuter,
  splitFacts,
  atPlace,
  statesAt,
  declarations,
  dialogSlots,
  offeredRoom,
  withLastLetter,
  entryControl,
  prepare,
  readControl,
  withBetween,
  withFacts,
  withStoppedValues,
  withParts,
  map: () => new Map(),
  record: (map: Map<unknown, unknown>, key: unknown, value: unknown) => map.set(key, value),
  items: (source: Iterable<unknown>) => [...source],
  remove: (row: Record<string, unknown>, key: string) => delete row[key],
  fail: (message: string) => {
    throw new Error(message);
  },
  names: (platform: string) => (type: string, rules: Record<string, unknown>) =>
    nameIn(platform, type, rules),
  bindingKind: (platform: string) => (node: object) =>
    checkedProject("control_screen", "binding-kind", node, platform, undefined, ports),
  composer: (platform: string) => (node: object) =>
    checkedProject("control_screen", "compose", node, platform, undefined, ports),
};
export function controlScreen(
  root: Widget,
  convert: Convert,
): { node: ControlNode; textSelection?: { start: Point; end: Point } } {
  return checkedProject("control_screen", "screen", root, convert, undefined, ports);
}
export function controlTree(root: Widget, convert: Convert): ControlNode {
  return controlScreen(root, convert).node;
}
