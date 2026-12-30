import { execFileSync } from "node:child_process";
import { resolve } from "node:path";

export type Json = Record<string, any>;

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
