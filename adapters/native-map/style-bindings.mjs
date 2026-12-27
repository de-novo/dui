// SDK identity, exact sibling equality and callbacks stay in the host.
// Pass only the primitive observations that can match a rule constant.
import { hasArguments, hasOnly } from "./inputs.mts";
import { resolve } from "./style-resolution.mjs";

const primitive = (v) => (v !== null && typeof v === "object") || typeof v === "function" || (typeof v === "number" && !Number.isFinite(v)) ? {} : v;
const ownerName = (owner) => typeof owner === "string" ? owner : undefined;
const observed = (value) => Array.isArray(value) ? value.map(primitive) : primitive(value);
const values = (args) => Object.fromEntries(Object.entries(args).map(([k, arg]) => [k, { value: observed(arg?.value) }]));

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

// Retain the original object so only an accepted component is consumed.
// Reading a sibling can invoke an SDK callback, so capture one write at a time.
export function observeWrite(write, bound, fact) {
  const input = write.by?.input;
  const source = input === "@parent" ? fact.parent && { value: fact.parent } : input && fact.siblings?.(input);
  const sibling = write.by && {
    missing: source === undefined, key: String(source?.value),
    exact: typeof source?.value === "string" ? source.value : undefined,
    plain: !source?.problem && source?.unit === undefined,
  };
  const arg = bound.args[write.field ?? ""];
  const same = (other) => !!other && other.value === arg?.value && other.unit === arg?.unit;
  const paired = write.equalInput && fact.direction === undefined && arg && !write.fields
    ? fact.siblings?.(write.equalInput, { own: true }) : undefined;
  const { direction, swapSides = true } = fact;
  return {
    source,
    observed: {
      args: bound.observed, owner: ownerName(fact.owner), sibling, direction, swapSides: !!swapSides,
      equal: same(bound.args[write.equal]), equalInput: same(paired),
    },
  };
}

export function argumentOf({ argument, write }, args) {
  if (!argument.roles) return argument.always ? { value: true } : args[argument.field];
  const roles = Object.entries(argument.roles).map(([role, key]) => [role, args[key]]);
  return { value: { ...write.defaults, ...Object.fromEntries(roles) } };
}
