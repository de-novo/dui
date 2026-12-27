import type { convertElements } from "../../scripts/platforms/convert.mjs";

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

export function controlTree(root: Widget, convert: Convert): ControlNode;
export function controlScreen(
  root: Widget,
  convert: Convert,
): {
  node: ControlNode;
  textSelection?: { start: Point; end: Point };
};
