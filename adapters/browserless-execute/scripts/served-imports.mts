// A rejected dynamic import names the importer in its stack. Keep the loader's
// identity through serialization without trusting properties of a thrown object.
import { moduleLoadError } from "../host/artifacts.mjs";
import { servedFile } from "../network/served-origin.mts";
import { answersModule, moduleDestination, type ModuleType } from "./module-types.mts";

type Refusal = { repaired: boolean };
const pending = new Map<string, Refusal>();
const accepted = new WeakSet<object>();
const refusals = new WeakMap<object, Refusal>();

export function servedImport(url: URL, type: ModuleType): string {
  const key = type + " " + url.pathname;
  const served = servedFile(url.href, moduleDestination(type));
  if (!served || !answersModule(type, served.type)) {
    const error = moduleLoadError(
      served
        ? `${url.href} is ${served.type ?? "of no type"}, not a ${type} module`
        : `the local server has no module ${url.href}`,
    );
    const refusal = pending.get(key) ?? { repaired: false };
    pending.set(key, refusal);
    refusals.set(error, refusal);
    throw error;
  }
  // Resolving a cached version again does not load a repair.
  if (accepted.has(served)) return served.file;
  accepted.add(served);
  const refusal = pending.get(key);
  if (refusal) {
    refusal.repaired = true;
    pending.delete(key);
  }
  return served.file;
}

export function withImportEvidence<T extends object>(error: object, record: T): T {
  const refusal = refusals.get(error);
  if (refusal) refusals.set(record, refusal);
  return record;
}

export function importRepaired(record: object): boolean | undefined {
  return refusals.get(record)?.repaired;
}
