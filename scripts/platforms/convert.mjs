// Offline interchange for a single element's resolved facts, in declaration order.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import {
  convertNativeStyles,
  inputWrites,
  prepareOptionalRecord,
  ruleFor,
  unresolvedValue,
} from "../../adapters/native-map/style-facts.mjs";
import { alignmentDimensions } from "../../adapters/native-map/auto-layout-tree.mjs";
import { controlScreen } from "../../adapters/native-map/controls.mjs";
import { argumentNames, definingInput, filterChain, readElements } from "../../adapters/native-map/inputs.mts";
import { arrangeModifiers } from "../../adapters/native-map/compose-modifiers.mjs";
import { withSurroundings } from "../../adapters/native-map/surroundings.mjs";
import { composeModifiers } from "../../adapters/native-map/native-modifiers.mjs";
import { checkedSdkFact, factProblem, fitArguments, resolveValues, withDeclared } from "../../adapters/native-map/native-values.mjs";
import { foldSelection } from "./selection-highlight.mjs";

const schema = JSON.parse(
  readFileSync(new URL("../../schemas/source-model.v1.schema.json", import.meta.url), "utf8"),
);
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const validate = (name) => ajv.getSchema(schema.$id + "#/$defs/" + name);
const source = validate("styleSource");
const checks = {
  style: validate("styleDeclaration"),
  unresolvedStyle: validate("unresolvedStyle"),
};

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const UNORDERED_REASON = "Unordered attributes set this property and the SDK documents no precedence";
const OUTRANKED_REASON = "An attribute that takes precedence for this property is unresolved";

// The properties an unresolved result leaves unproven, with the precedence they would have.
// A constant write is known whatever the value, so it does not block an equal winner.
function blockedBy(result) {
  const writes = inputWrites(result.input);
  return result.properties ? writes.filter((w) => result.properties.includes(w.property)) : writes;
}

// An entry with `overrides` replaces those properties, whatever other inputs set: Android
// `lineHeight` "will override the values set for lineSpacingExtra and lineSpacingMultiplier".
// In declaration order a later setting of an overridden property changes a value the
// overriding input derived, which the model cannot combine, so it stays unresolved.
function applyOverrides(results, unordered) {
  const moved = [];
  let output = results;
  for (const result of results) {
    const overrides = ruleFor(result.input ?? "")?.overrides;
    if (!overrides) continue;
    const resolved = !!result.style;
    output = output.filter((other) => {
      if (!other.style || other.input === result.input || !overrides.includes(other.style.property))
        return true;
      const after = !unordered && other.index > result.index;
      if (resolved && !after) return false;
      moved.push({
        unresolvedStyle: {
          ...other.style.from,
          reason: resolved
            ? "Changes a value that " + result.input + " overrides; the model cannot combine them"
            : OUTRANKED_REASON,
        },
        index: other.index,
      });
      return false;
    });
  }
  return [...output, ...moved];
}

// Source order of XML attributes carries no meaning. The SDK instead documents which
// attribute wins when several set one property. Order each property's declarations by
// that precedence. Different values from different attributes at the top precedence, or
// an unresolved attribute that would win, leave the property unresolved instead of letting
// source order decide. A platform default (precedence -Infinity) loses to any explicit
// attribute.
function orderByPrecedence(results) {
  const byProperty = new Map();
  const unresolved = [];
  for (const result of results) {
    if (result.style) {
      const list = byProperty.get(result.style.property) ?? [];
      byProperty.set(result.style.property, list);
      list.push(result);
    } else unresolved.push(result);
  }
  const blocked = new Map();
  for (const result of unresolved)
    for (const write of blockedBy(result)) {
      const list = blocked.get(write.property) ?? [];
      blocked.set(write.property, list);
      list.push(write);
    }
  const ordered = [];
  for (const [property, list] of byProperty) {
    list.sort((a, b) => a.precedence - b.precedence);
    const top = list.at(-1).precedence;
    let winners = list.filter((r) => r.precedence === top);
    // A placeholder already states that the value is unresolved.
    if (winners.every((r) => r.placeholder)) {
      ordered.push(...winners);
      continue;
    }
    const tie =
      new Set(winners.map((r) => r.input)).size > 1 &&
      winners.some((r) => !same(r.style.value, winners[0].style.value));
    const outranked = (blocked.get(property) ?? []).some(
      (write) =>
        write.precedence >= top &&
        !(Object.hasOwn(write, "constant") && winners.every((r) => same(r.style.value, write.constant))),
    );
    if (tie || outranked) {
      const reason = tie ? UNORDERED_REASON : OUTRANKED_REASON;
      for (const { style } of winners) unresolved.push({ unresolvedStyle: { ...style.from, reason } });
    } else {
      // Equal winners say the same thing once.
      winners = winners.filter((r, k) => !winners.slice(0, k).some((w) => same(w.style.value, r.style.value)));
      ordered.push(...list.filter((r) => r.precedence !== top), ...winners);
    }
  }
  return [...ordered, ...unresolved];
}

const isModifier = (result) => !!ruleFor(result.input ?? "")?.modifier;

// Run before repeated modifier diagnostics so the layer can sit between
// independent modifiers. Pass the original positions of grouped assignments.
function composeLayerFilters(results, facts) {
  if (!results.some((r) => r.input === "layerShadow" && r.style?.property === "filter")) return results;
  const filters = results.filter((r) => r.style
    ? r.style.property === "filter"
    : r.input && blockedBy(r).some((w) => w.property === "filter"));
  if (filters.length < 2) return results;
  const chain = filterChain({
    filters: filters.map(({ input, index, style }) => ({ input, index, value: style?.value })),
    facts: facts.map((f) => {
      const input = f.platform + "/" + f.path;
      const rule = ruleFor(input);
      return {
        part: rule?.kind === "layerShadow" ? rule.part : undefined,
        modifier: rule?.modifier,
        filter: inputWrites(input).some((w) => w.property === "filter"),
      };
    }),
  });
  const winner = filters.findLast((r) => r.input !== "layerShadow");
  return results.flatMap((r) => {
    if (!filters.includes(r) || !r.style) return [r];
    if (chain.Err) return [{ index: r.index, unresolvedStyle: { ...r.style.from, reason: chain.Err } }];
    return r === winner ? [{ ...r, style: { ...r.style, value: chain.Ok } }] : [];
  });
}

// Facts in declaration order, where the later declaration of a property wins.
function orderFacts(results, facts) {
  // A plain property assignment replaces what an earlier assignment of the same input
  // wrote, even when the later constant writes nothing (`noEffect`) or fewer properties.
  facts.forEach((fact, index) => {
    const input = fact.platform + "/" + fact.path;
    if (!ruleFor(input)?.assigns) return;
    if (results.some((r) => r.index === index && r.unresolvedStyle)) return;
    results = results.filter((r) => !(r.style && r.input === input && r.index < index));
  });
  results = composeLayerFilters(results, facts);
  // Modifiers wrap one another: repeated padding adds up, the outer size constraint wins and
  // transforms compose. One element's declarations cannot express that, so every
  // declaration of a property that two modifier calls set stays unresolved. Equal keywords
  // say the same thing twice.
  const byProperty = new Map();
  for (const result of results) {
    if (!isModifier(result)) continue;
    const properties = result.style ? [result.style.property] : blockedBy(result).map((w) => w.property);
    for (const property of properties) {
      const list = byProperty.get(property) ?? [];
      byProperty.set(property, list);
      list.push(result);
    }
  }
  const repeated = new Set();
  for (const [property, list] of byProperty) {
    if (new Set(list.map((r) => r.index)).size < 2) continue;
    const values = list.map((r) => r.style?.value);
    if (values.every((v) => v?.kind === "keyword" && same(v, values[0]))) continue;
    repeated.add(property);
  }
  const output = [];
  const latest = new Map();
  for (const result of results) {
    if (result.style && isModifier(result) && repeated.has(result.style.property)) {
      output.push({
        unresolvedStyle: { ...result.style.from, reason: "Repeated modifiers compose and are not combined" },
        index: result.index,
      });
      continue;
    }
    output.push(result);
    if (result.style) {
      latest.set(result.style.property, result.style.value);
      continue;
    }
    // A later declaration that cannot be read still replaces the earlier value: the
    // property becomes unresolved instead of keeping the stale one. Modifiers do not
    // simply replace one another and are handled above.
    if (!result.input || isModifier(result) || results.some((r) => r.index === result.index && r.placeholder))
      continue;
    for (const write of blockedBy(result)) {
      if (!latest.has(write.property)) continue;
      if (Object.hasOwn(write, "constant") && same(write.constant, latest.get(write.property))) continue;
      const style = {
        property: write.property,
        value: unresolvedValue(result.unresolvedStyle, result.unresolvedStyle.reason),
        from: sourceOf(result.unresolvedStyle),
      };
      output.push({ style, index: result.index, input: result.input });
      latest.set(write.property, style.value);
    }
  }
  // A platform default comes first, so that any explicit declaration replaces it. Equal
  // defaults from several inputs, such as box sizing from a width and a height, say it once.
  const defaults = output.filter(
    (r, k) =>
      r.default &&
      !output
        .slice(0, k)
        .some((o) => o.default && o.style.property === r.style.property && same(o.style.value, r.style.value)),
  );
  return [...defaults, ...output.filter((r) => !r.default)];
}

const sourceOf = ({ syntax, text, location }) => ({ syntax, text, location });

// Box sizing from modifier order. Compose lists modifiers from the outside in, SwiftUI from
// the inside out. A size modifier outside every padding sizes the border box; padding
// outside every size modifier adds to a content box. Mixed orders stay unresolved.
function modifierBoxSizing(results, facts) {
  const chain = [];
  facts.forEach((fact, index) => {
    const rule = ruleFor(fact.platform + "/" + fact.path);
    if (rule?.box) chain.push({ box: rule.box, index, fact, outerFirst: rule.modifier === "outer-first" });
  });
  if (!chain.length) return results;
  if (!chain[0].outerFirst) chain.reverse();
  const kinds = chain.map((c) => c.box);
  const firstPadding = kinds.indexOf("padding");
  const lastSize = kinds.lastIndexOf("size");
  if (firstPadding < 0 || lastSize < 0) return results;
  const firstSize = kinds.indexOf("size");
  const lastPadding = kinds.lastIndexOf("padding");
  const size = chain[firstSize];
  const from = size.fact.from;
  let value;
  if (lastSize < firstPadding) value = { kind: "keyword", value: "border-box" };
  else if (lastPadding < firstSize) value = { kind: "keyword", value: "content-box" };
  else {
    const reason = "Size and padding modifiers interleave, so neither box holds the size";
    value = unresolvedValue(from, reason);
    results = [...results, { unresolvedStyle: { ...from, reason }, index: size.index }];
  }
  return [...results, { style: { property: "boxSizing", value, from }, index: size.index }];
}

// The facts of one element. Facts for a part of it, such as the icon of a button, or for a
// runtime state are separate declaration lists: `parts` holds one entry per part and state,
// in the order they first appear, and is absent when the facts set only the element itself.
export function convertElement(facts, sourceForGroup, options) {
  return convertElements([facts], sourceForGroup, options)[0];
}

export function convertElements(elements, sourceForGroup, options = {}) {
  const placed = elements.map((facts) => place(facts, options.around));
  const declared = (fact) => withDeclared(fact, ruleFor(fact.platform + "/" + fact.path)?.declared);
  const rows = readElements(placed, options.values, (facts) => resolveValues(facts.map(declared)));
  return rows.map((facts) => convertPlaced(unstyled(facts), sourceForGroup, options));
}

function place(facts, around) {
  if (!Array.isArray(facts)) throw new Error("Expected an array of native style facts");
  for (const fact of facts) {
    if (
      !fact ||
      typeof fact.platform !== "string" ||
      !fact.platform ||
      fact.platform.includes("/") ||
      typeof fact.path !== "string" ||
      !fact.path ||
      !source(fact.from) ||
      fact.from.location.end < fact.from.location.start
    )
      throw new Error("Invalid native source fact");
    for (const key of ["on", "state"])
      if (fact[key] !== undefined && (typeof fact[key] !== "string" || !fact[key]))
        throw new Error("Invalid native source fact");
  }
  const checked = facts.map((fact) => prepareOptionalRecord(checkedSdkFact(fact)));
  return withSurroundings(alignmentDimensions(checked), around);
}

function convertPlaced(all, sourceForGroup, options) {
  const groups = new Map([["[null,null]", []]]);
  for (const fact of all) {
    const key = JSON.stringify([fact.on ?? null, fact.state ?? null]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(fact);
  }
  const [output, ...parts] = [...groups].map(([key, group]) => {
    const [on, state] = JSON.parse(key);
    return {
      ...(on ? { on } : {}),
      ...(state ? { state } : {}),
      ...convertTarget(group, sourceForGroup, options, enclosing(all, on, state)),
    };
  });
  return foldSelection(parts.length ? { ...output, parts } : output);
}

// An input set on the element replaces the same input of its style resource.
function unstyled(facts) {
  const key = (fact) => JSON.stringify([fact.path, fact.on ?? null, fact.state ?? null]);
  const set = new Set(facts.filter((fact) => !fact.styled).map(key));
  return facts.filter((fact) => !fact.styled || !set.has(key(fact)));
}

// The facts of the element that a part belongs to and of the state-independent form.
function enclosing(facts, on, state) {
  const outer = (fact) =>
    (fact.on === undefined || on === fact.on || !!on?.startsWith(fact.on + "/")) &&
    (fact.state === undefined || fact.state === state) &&
    !(on === (fact.on ?? null) && state === (fact.state ?? null));
  return facts.filter(outer);
}

// Fits resolved SDK values to the arguments the entry reads. An entry with `inherit` takes
// one argument from another fact, such as the bold weight of the element's own font.
function prepareFact(fact, facts) {
  const rule = ruleFor(fact.platform + "/" + fact.path);
  let next = fitArguments(fact, argumentNames(fact.platform + "/" + fact.path));
  if (rule?.inherit) {
    const { field, inputs, member } = rule.inherit;
    const source = facts.findLast((f) => inputs.includes(definingInput(f.platform + "/" + f.path)));
    const value = source?.value?.[member] ?? source?.value?.[field];
    if (value) next = { ...next, value: { ...next.value, [field]: value } };
  }
  const problem = factProblem(next);
  return problem ? { ...next, problem } : next;
}

function convertTarget(facts, sourceForGroup, { unordered = false }, others) {
  const output = { style: [], unresolvedStyle: [] };
  // What a rule of the surroundings calculated for the model, which no input of a platform says.
  const ready = facts.filter((fact) => fact.model).map((fact) => ({ style: { ...fact.model, from: fact.from }, index: facts.indexOf(fact) }));
  facts = facts.filter((fact) => !fact.model);
  // A `derived` input computes its value from other inputs of the element, such as a tint
  // over the surface color, so it follows them whatever the declaration order.
  const derived = (fact) => !!ruleFor(fact.platform + "/" + fact.path)?.derived;
  facts = [...facts.filter((fact) => !derived(fact)), ...facts.filter(derived)];
  facts = facts.map((fact) => prepareFact(fact, facts));
  let results = applyOverrides(convertNativeStyles(facts, sourceForGroup, others), unordered);
  if (!unordered) ({ results, facts } = arrangeModifiers(results, facts));
  results = modifierBoxSizing(results, facts);
  results = unordered ? orderByPrecedence(results) : orderFacts(composeModifiers(results), facts);
  for (const result of [...ready, ...results]) {
    for (const key of ["style", "unresolvedStyle"]) {
      const item = result[key];
      if (!item) continue;
      if (!checks[key](item)) throw new Error(ajv.errorsText(checks[key].errors));
      output[key].push(item);
    }
  }
  return output;
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  // A list is the facts of one element; an object is a tree of widgets.
  const input = JSON.parse(readFileSync(0, "utf8"));
  // With `--state` the tree comes with what its screen's state says, such as the selected text.
  const { node, ...state } = Array.isArray(input) ? { node: convertElement(input) } : controlScreen(input, convertElement);
  console.log(JSON.stringify(process.argv.includes("--state") ? { node, ...state } : node));
}
