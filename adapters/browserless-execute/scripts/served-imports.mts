// A rejected dynamic import names the importer in its stack. Keep the loader's
// identity through serialization without trusting properties of a thrown object.
import { moduleLoadError } from "../host/artifacts.mjs";
import { servedFile } from "../network/served-origin.mts";
import { putUnits, rules, scriptTypes } from "../worker-rules.mts";
import { moduleDestination, type ModuleType } from "./module-types.mts";

type Refusal = { key: string; generation: number; missingEntry: boolean };
const accepted = new WeakSet<object>();
const refusals = new WeakMap<object, Refusal>();

export function servedImport(url: URL, type: ModuleType, role: string): string {
  const key = type + " " + url.pathname;
  const served = servedFile(url.href, moduleDestination(type));
  putUnits(key + (served?.type ?? ""));
  const generation = rules.dui_served_import(
    key.length,
    scriptTypes.indexOf(type),
    !!served && accepted.has(served),
  );
  if (!served || generation !== 0) {
    const error = moduleLoadError(
      served
        ? `${url.href} is ${served.type ?? "of no type"}, not a ${type} module`
        : `the local server has no module ${url.href}`,
    );
    refusals.set(error, { key, generation, missingEntry: !served && role === "entry" });
    throw error;
  }
  accepted.add(served);
  return served.file;
}

export function withImportEvidence<T extends object>(error: object, record: T): T {
  const refusal = refusals.get(error);
  if (refusal) {
    refusals.set(record, refusal);
    if (refusal.missingEntry) Object.assign(record, { missingModule: "entry" });
  }
  return record;
}

export function importRepaired(record: object): boolean | undefined {
  const refusal = refusals.get(record);
  if (!refusal) return undefined;
  putUnits(refusal.key);
  return !!rules.dui_import_repaired(refusal.generation);
}
