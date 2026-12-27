// SDK identity, exact sibling equality and callbacks stay in the host.
// Pass only the primitive observations that can match a rule constant.
import { hasArguments, hasOnly, nativeGaps } from "./inputs.mts";
import { resolve } from "./style-resolution.mjs";

const primitive = (v) => (v !== null && typeof v === "object") || typeof v === "function" || (typeof v === "number" && !Number.isFinite(v)) ? {} : v;
const ownerName = (owner) => typeof owner === "string" ? owner : undefined;
const observed = (value) => Array.isArray(value) ? value.map(primitive) : primitive(value);
const values = (args) => Object.fromEntries(Object.entries(args).map(([k, arg]) => [k, { value: observed(arg?.value) }]));

export function chosen(write, siblings, parent, target) {
  if (!write.by) return write;
  const { input, cases } = write.by;
  const sibling = input === "@parent" ? parent && { value: parent } : siblings?.(input);
  const choice = resolve("choose", {
    by: write.by, target, gap: nativeGaps.get(input), missing: sibling === undefined,
    key: String(sibling?.value), exact: typeof sibling?.value === "string" ? sibling.value : undefined,
    plain: !sibling?.problem && sibling?.unit === undefined,
  });
  if (!choice) return;
  if (choice.status === "inert") return null;
  return { ...write, ...cases[choice.key], by: undefined, choice: choice.key, ...(choice.component ? { component: sibling } : {}) };
}

export function optional(rule, value) {
  const args = Object.values(value ?? {});
  return resolve("optional", {
    null: value === null, undefined: args.includes(undefined), valid: !!hasArguments(rule.input, value),
    args: args.map((arg) => arg === null || (hasOnly(arg, ["value"]) && arg.value === null)),
  });
}

export function argumentsOf(rule, fact) {
  const { value, unit } = fact;
  const named = value && typeof value === "object" && !Array.isArray(value) ? value : {};
  const valid = !!hasArguments(rule.input, value) && Object.values(named).every((arg) => hasOnly(arg, ["value", "unit"]) && Object.hasOwn(arg, "value"));
  const plan = resolve("arguments", { rule, args: values(named), unit: unit !== undefined, absent: value == null, undefined: value === undefined, valid });
  if (!plan) return;
  const args = plan.status === "whole" ? { "": { value, unit } } : { ...named, ...plan.changed };
  return { args, observed: values(args) };
}

export function argumentOf(write, bound, fact, side) {
  const arg = write.always ? { value: true } : bound.args[write.field ?? ""];
  const same = (other) => !!other && other.value === arg?.value && other.unit === arg?.unit;
  const sibling = side.changes && fact.direction === undefined && write.equalInput && arg && !write.fields
    ? fact.siblings?.(write.equalInput, { own: true }) : undefined;
  const plan = resolve("argument", {
    write, args: bound.observed, owner: ownerName(fact.owner), mirrored: !!side.changes, direction: fact.direction,
    equal: same(bound.args[write.equal]), equalInput: same(sibling),
  });
  if (!plan) return;
  if (plan.status === "omit") return null;
  if (!plan.roles) return plan.always ? { value: true } : bound.args[plan.field];
  const roles = Object.entries(plan.roles).map(([role, key]) => [role, bound.args[key]]);
  return { value: { ...write.defaults, ...Object.fromEntries(roles) } };
}

export const decision = (write, args, owner, value, reads) => resolve("decision", { write, args, owner: ownerName(owner), value: observed(value), reads });
