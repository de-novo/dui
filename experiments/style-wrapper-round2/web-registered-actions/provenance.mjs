// Named-sheet provenance through the shared PostCSS planner.
// Sheet identity and parser failures are returned as that planner produced them.

import { buildNamedPlan } from "../../wrapper-followup/web/source-sheets.mjs";

export function readSheets(model, sheets, assets) {
  return buildNamedPlan(model, sheets, assets);
}

export function supportedFacts(plan) {
  const facts = [];
  for (const node of plan?.nodes || []) {
    for (const fact of node.facts || []) {
      facts.push({
        id: node.id,
        draw: fact.draw,
        fields: fact.fields,
        location: fact.source?.location ?? null,
        diagnostics: fact.diagnostics || [],
      });
    }
  }
  return facts;
}

export function unresolvedSections(plan) {
  return (plan?.diagnostics || []).filter((item) => typeof item === "string" && item.includes("unsupported"));
}
