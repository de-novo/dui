// SDK tags and callables belong to this process. Rust returns indices into
// the current call's arguments, even when the wire reply was cached.
import { problemOf, systemMetrics, typeOf } from "./inputs.mts";
import { call } from "./rust.mts";

export const request = (constructor, value) => call({ constructor, value }) ?? undefined;
const record = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

export function bind(entry, given) {
  const { args: names, given: defaults, options: { points } } = entry;
  if (!names && !defaults && !points) return { ...given };
  const scalars = Object.keys(given).filter((k) => given[k].unit === undefined && Number.isFinite(given[k].value));
  const fields = request("bind", { given: Object.keys(given), names, defaults, points, scalars });
  return Object.fromEntries(Object.entries(fields).map(([name, { source, item, points }]) => {
    const arg = item ?? given[source];
    return [name, points ? { value: arg.value, unit: "dp" } : arg];
  }));
}

export function withDeclared(fact, declared) {
  if (!declared || fact.unit !== undefined) return fact;
  const { value } = fact;
  if (value != null && (!record(value) || typeOf(value) !== undefined || value.api !== undefined)) return fact;
  const keys = request("defaults", { declared: Object.keys(declared), given: Object.keys(value ?? {}) });
  if (!keys) return fact;
  const defaults = Object.fromEntries(keys.map((name) => [name, declared[name]]));
  return { ...fact, value: { ...value, ...structuredClone(defaults) } };
}

function observe(arg, refs, root = false) {
  const value = arg?.value;
  const id = refs.push(arg) - 1;
  const node = { id, kind: typeOf(value), problem: !!problemOf(value), record: record(value) };
  if (Array.isArray(value) && value.length === 4 && value.every(Number.isFinite)) node.channels = value;
  if (!node.record || node.problem) return node;
  const fields = Object.entries(value);
  node.structure = fields.every(([, item]) => record(item) && Object.hasOwn(item, "value"));
  if (root || node.structure || node.kind === "font") {
    node.members = Object.fromEntries(fields.map(([key, item]) => [key, observe(item, refs)]));
  }
  return node;
}

export function fitArguments(fact, known) {
  if (!known || problemOf(fact.value)) return fact;
  const refs = [];
  const unit = fact.unit !== undefined;
  const root = unit ? undefined : observe({ value: fact.value }, refs, true);
  const plan = request("fit", { known: [...known], unit, short: fact.path?.endsWith("(_:)"), root });
  if (!plan) return fact;
  if (plan.length) return { ...fact, value: { length: { value: fact.value, unit: fact.unit } }, unit: undefined };
  const value = Object.fromEntries(Object.entries(plan.fields).map(([name, id]) => [name, refs[id]]));
  const system = fact.environment?.system;
  const metrics = system && plan.metrics && systemMetrics(fact.platform, system, value, plan.style);
  return { ...fact, value: metrics ? { ...value, ...metrics } : value };
}
