// Only the tools need this split. Keep SDK objects in Node until the
// style converter has read them, and apply Rust's edits to the same children.
import { transfer } from "./inputs.mts";

type Fact = { path: string; state?: string; value?: unknown };
type Part = { style?: object[] };
type Control = {
  kind: string;
  variant?: string;
  state?: string[];
  numbers?: object;
  parts?: Part[];
};
type Child = { kind: string; control?: Control; style?: object[] };
type Owner = { platform: string; kind: string };
import { checkedProject } from "./rust.mts";
const ports = { transfer };
const parts = (op: string, ...args: unknown[]) =>
  checkedProject("tree_inputs", op, args, undefined, undefined, ports);
export const factsOfInner = (platform: string, type: string, facts?: Fact[]) =>
  parts("inner", platform, type, facts);
export const factsOfOuter = (platform: string, type: string, facts: Fact[]) =>
  parts("outer", platform, type, facts);
export const splitFacts = (owner: Owner & Control, facts: Fact[]) => parts("split", owner, facts);
export const controlParts = (
  owner: Owner & {
    states?: string[];
    numbers?: object;
    variant?: string;
    icons?: string[];
    facts: Fact[];
  },
  convert: (facts: Fact[]) => object,
  children?: Child[],
) => parts("control", owner, convert, children);
export const shownParts = (list: Part[], type: string, control?: Control) =>
  parts("shown", list, type, control);
export const withChildParts = (list: Part[], children: Child[]) =>
  parts("children", list, children);
