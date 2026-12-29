// Bind the live Node converter and media tools to the validated Rust replay plan.
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";

type Fact = { platform: string; path: string; value: unknown };
export type Row = {
  id: string;
  series: string;
  variant: string;
  width: number;
  height: number;
  scale: number;
  index: number;
  facts: {
    width: number;
    height: number;
    name?: string;
    resizable?: boolean;
    template?: string;
    parent: Fact[];
    child: Fact[];
  };
};

const plan: {
  rows: Row[];
  screens: [number, number][];
  actions: Record<string, { baseline: string; redraw: boolean }>;
  cells: Record<string, Record<string, string>>;
  tool: string;
} = JSON.parse(
  execFileSync(
    "cargo",
    ["run", "--locked", "--quiet", "-p", "dui-check", "--example", "apple-proofs", "--", "plan"],
    { cwd: resolve(import.meta.dirname, "../../.."), encoding: "utf8" },
  ),
);
export const screens = plan.screens;
export const recorded = () => plan.rows;
export const baseline = (row: Row) => plan.actions[row.id].baseline;
export const redraw = (row: Row) => plan.actions[row.id].redraw;
export const cell = (row: Row) => plan.cells[row.series][row.variant];
export const checkRows = (rows: Row[]) =>
  execFileSync(plan.tool, ["check-input"], { input: JSON.stringify(rows), stdio: "pipe" });
export const digest = (image: { pixels: Buffer }) =>
  execFileSync(plan.tool, ["digest"], { input: image.pixels, encoding: "utf8" });
