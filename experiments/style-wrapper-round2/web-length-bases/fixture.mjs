// Authored cases and independent reference documents for the length study.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readContext, sha256 } from "../web-context-replay/read.mjs";
import { lowerLength, parseLengthRules } from "./read.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const CASE_IDS = ["em-width", "em-font", "pct", "rem", "mixed", "vw"];
const SCORED = ["em-width", "em-font", "pct", "rem"];

export function loadSource() {
  const css = readFileSync(join(here, "source/lengths.css"), "utf8");
  const context = JSON.parse(readFileSync(join(here, "source/context.json"), "utf8"));
  const oracle = readFileSync(join(here, "source/oracle.html"), "utf8");
  const mixed = readFileSync(join(here, "source/mixed.html"), "utf8");
  const unknown = readFileSync(join(here, "source/unknown.html"), "utf8");
  return { css, context, oracle, mixed, unknown };
}

export function readLengths(css, context) {
  const { rules, diagnostics } = parseLengthRules(css, "lengths.css");
  const byId = new Map();
  for (const rule of rules) {
    const bucket = byId.get(rule.id) || [];
    bucket.push(rule);
    byId.set(rule.id, bucket);
  }

  function px(id, property) {
    const hit = (byId.get(id) || []).find((rule) => rule.property === property && rule.classified.kind === "length" && rule.classified.unit === "px");
    return hit ? hit.classified.value : null;
  }
  function expectPx(id, property, expected, label) {
    const actual = px(id, property);
    if (actual !== expected) diagnostics.push({ code: "context-disagreement", detail: `${label} ${property} is ${actual}, frozen context is ${expected}` });
  }
  expectPx("html", "font-size", context.rootFontPx, "root font");
  expectPx("parent", "width", context.parentWidthPx, "parent width");
  expectPx("parent", "font-size", context.parentFontPx, "parent font");
  for (const id of ["em-width", "rem", "mixed"]) expectPx(id, "font-size", context.childFontPx, id);
  for (const id of ["em-font", "pct", "vw"]) {
    if (px(id, "font-size") != null) diagnostics.push({ code: "context-disagreement", detail: `${id} sets its own px font-size` });
  }

  const page = {};
  for (const rule of byId.get("body") || []) {
    if (rule.property === "margin" && rule.classified.kind === "number") page.marginPx = rule.classified.value;
    if (rule.property === "background" && rule.classified.kind === "color") page.background = rule.classified.value;
    if (rule.property === "font-family" && rule.classified.kind === "ident") page.fontFamily = rule.classified.value;
  }
  const parentPaint = {};
  const parentBg = (byId.get("parent") || []).find((rule) => rule.property === "background" && rule.classified.kind === "color");
  if (parentBg) parentPaint.background = parentBg.classified.value;

  const cases = [];
  for (const id of CASE_IDS) {
    const bucket = byId.get(id) || [];
    const lengths = bucket.filter((rule) => rule.classified.kind === "length" && rule.classified.unit !== "px");
    const localDiagnostics = bucket.filter((rule) => rule.classified.kind === "diagnostic");
    for (const item of localDiagnostics) {
      diagnostics.push({
        code: item.classified.code,
        id,
        property: item.property,
        text: item.classified.text,
        unit: item.classified.unit || null,
        parts: item.classified.parts || null,
      });
    }
    if (!SCORED.includes(id)) continue;
    if (lengths.length !== 1) {
      diagnostics.push({ code: "ambiguous-basis", detail: `${id} has ${lengths.length} relative lengths` });
      continue;
    }
    const chosen = lengths[0];
    const lowered = lowerLength(chosen.classified, chosen.location);
    for (const item of lowered.diagnostics) diagnostics.push({ ...item, id });
    const paint = {};
    for (const rule of bucket) {
      if (rule === chosen) continue;
      if (rule.property === "background" && rule.classified.kind === "color") paint.background = rule.classified.value;
      if (rule.property === "color" && rule.classified.kind === "color") paint.color = rule.classified.value;
      if (rule.property === "height" && rule.classified.kind === "length" && rule.classified.unit === "px") paint.heightPx = rule.classified.value;
      if (rule.property === "width" && rule.classified.kind === "length" && rule.classified.unit === "px") paint.widthPx = rule.classified.value;
      if (rule.property === "font-size" && rule.classified.kind === "length" && rule.classified.unit === "px") paint.ownFontPx = rule.classified.value;
      if (rule.property === "line-height" && rule.classified.kind === "number") paint.lineHeight = rule.classified.value;
    }
    cases.push({
      id,
      property: chosen.property,
      meaning: lowered.meaning,
      operation: lowered.operation,
      fields: lowered.fields,
      paint,
      text: context.text?.[id] || "",
      source: chosen.location,
    });
  }

  return {
    diagnostics,
    page,
    parent: parentPaint,
    cases,
    context: {
      rootFontPx: context.rootFontPx,
      parentWidthPx: context.parentWidthPx,
      parentFontPx: context.parentFontPx,
      childFontPx: context.childFontPx,
    },
  };
}

export function withReference(plan, id, reference) {
  const next = structuredClone(plan);
  const row = next.cases.find((item) => item.id === id);
  if (!row) throw Error(`missing case ${id}`);
  row.fields = { ...row.fields, reference };
  return next;
}

export function swapWidthBases(plan) {
  const next = structuredClone(plan);
  const em = next.cases.find((item) => item.id === "em-width");
  const pct = next.cases.find((item) => item.id === "pct");
  const emReference = em.fields.reference;
  em.fields = { ...em.fields, reference: pct.fields.reference };
  pct.fields = { ...pct.fields, reference: emReference };
  return next;
}

export function completedReplayLabels(css) {
  const model = {
    files: [{ path: "src/lengths.css", language: "css", sha256: sha256(css) }],
    screens: [{ component: "lengths" }],
    components: [{
      id: "lengths",
      root: {
        kind: "element",
        id: "parent",
        tag: "div",
        unresolvedStyle: [{ syntax: "class", text: "parent" }],
        children: ["em-width", "em-font", "pct", "rem", "mixed", "vw"].map((id) => ({
          kind: "element",
          id,
          tag: "div",
          unresolvedStyle: [{ syntax: "class", text: id }],
          children: id === "em-font" ? [{ kind: "text", parts: [{ kind: "literal", value: "Ag" }] }] : [],
        })),
      },
    }],
  };
  const plan = readContext(model, css, "src/lengths.css");
  const lengths = plan.facts.filter((fact) => fact.meaning === "length.resolve" && fact.binding?.role !== "establish-root");
  const fields = lengths.map((fact) => ({
    id: fact.binding?.nodeId || null,
    property: fact.binding?.property || null,
    value: fact.fields.value,
    unit: fact.fields.unit,
    reference: fact.fields.reference,
  }));
  return { fields, diagnostics: plan.diagnostics.map((item) => item.code) };
}
