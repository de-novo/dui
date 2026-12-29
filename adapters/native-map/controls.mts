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
import { bindingFor } from "./content.mts";
import { tintAt } from "./app-tint.mts";
import { withModelNames, withOwnConstraints } from "./geometry.mts";
import { content, provide } from "./content-host.mts";
import { themed } from "./theme-arguments.mts";
import { colorReaders, withThemeColors } from "./theme-colors.mts";
import { speakerAt, withLanguage, withWords } from "./local-words.mts";
import { withStoppedValues } from "./stopped-animations.mts";

export { bindingFor };
export const readControl = (node: object) => content("widgets.control", node);
provide({
  tintAt,
  withModelNames,
  withOwnConstraints,
  themed,
  colorReaders,
  withThemeColors,
  speakerAt,
  withLanguage,
  withWords,
  withStoppedValues,
  fail: (message: string) => {
    throw new Error(message);
  },
});
export function controlScreen(
  root: Widget,
  convert: Convert,
): { node: ControlNode; textSelection?: { start: Point; end: Point } } {
  return content("screen.screen", root, convert);
}
export function controlTree(root: Widget, convert: Convert): ControlNode {
  return controlScreen(root, convert).node;
}
