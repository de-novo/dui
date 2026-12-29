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
import { content } from "./content-host.mts";

export { bindingFor };
export const readControl = (node: object) => content("widgets.control", node);
export function controlScreen(
  root: Widget,
  convert: Convert,
): { node: ControlNode; textSelection?: { start: Point; end: Point } } {
  return content("screen.screen", root, convert);
}
export function controlTree(root: Widget, convert: Convert): ControlNode {
  return controlScreen(root, convert).node;
}
