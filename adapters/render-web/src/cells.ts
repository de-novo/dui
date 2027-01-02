import { execFileSync } from "node:child_process";
import { resolve } from "node:path";

export type Json = Record<string, any>;

export type CellValue =
  | { kind: "keyword"; keyword: string }
  | { kind: "length"; unit: string; value?: number }
  | { kind: "clamp" }
  | { kind: "number" }
  | { kind: "color" }
  | { kind: "tracks" }
  | { kind: "track"; trackKind: string }
  | { kind: "gridAreas" }
  | { kind: "gridLine" }
  | { kind: "transforms" }
  | { kind: "transform"; operation: string }
  | { kind: "filters" }
  | { kind: "filter"; operation: string }
  | { kind: "fillLayers" }
  | { kind: "clipShape"; shape: string }
  | { kind: "image"; form: string }
  | { kind: "scrollbarColor" }
  | { kind: "fontFeatures" }
  | { kind: "fontVariationAxes" }
  | { kind: "dashPattern" }
  | { kind: "borderSpacing" }
  | { kind: "position"; form: string }
  | { kind: "text" }
  | { kind: "textShadows" }
  | { kind: "inherit" }
  | { kind: "token" }
  | { kind: "unresolved"; text?: string; reason?: string; refinement?: Json };

export type Cell = {
  id: string;
  group: "style" | "when" | "node" | "role" | "motion.trigger" | "motion.easing" | "input";
  property?: string;
  value?: CellValue;
  name?: string;
  replaced?: { geometry: Json; pixels: Json[] };
};

/** What a contrast needs to know about the words of a property. */
export type PropertyAcceptance = { keywords: string[]; freeText: boolean };

export const adapterRoot = resolve(import.meta.dirname, "..");
export const repoRoot = resolve(adapterRoot, "..", "..");
export const validatorBinary = resolve(
  adapterRoot,
  "model-validator/target/debug/dui-render-web-model-validator",
);

export function cellFileName(cell: string): string {
  return `${cell.replaceAll("=", "--").replaceAll(":", "@")}.json`;
}

/** Runs a command of the model validator, which links the model itself, and returns its answer. */
export function askModel(command: string, input?: unknown): Json {
  const stdout = execFileSync(validatorBinary, [command], {
    input: input === undefined ? "" : JSON.stringify(input),
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const parsed = JSON.parse(stdout) as Json;
  if (!parsed.ok) throw new Error(`model validator ${command} failed: ${parsed.error}`);
  return parsed;
}

let values: Json | undefined;

/** The control for a value kind, copied so a scene may change it. */
export function fixedContrast(kind: string): Json | undefined {
  values ??= askModel("values");
  const contrasts = values.contrasts;
  return Object.hasOwn(contrasts, kind) ? structuredClone(contrasts[kind]) : undefined;
}

/** The example of one form of a clip shape or an image, a copy the caller may change. */
export function formValue(kind: "clipShapes" | "images", form: string): Json {
  values ??= askModel("values");
  const value = values[kind][form];
  if (!value) throw new Error(`no ${kind} form ${form}`);
  return structuredClone(value) as Json;
}
