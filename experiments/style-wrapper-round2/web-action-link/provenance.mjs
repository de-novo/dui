import {buildNamedPlan} from "../../wrapper-followup/web/source-sheets.mjs";

// This probe summarizes source ownership for properties accepted by the
// restricted class/layer adapter. A missing file has no attributable winner.
export function assignOrigin(stylesheets, node) {
  const plan = buildNamedPlan({components: [{root: node}]}, stylesheets);
  const winners = [];
  for (const entry of plan.nodes) {
    for (const fact of entry.facts) {
      const {file} = fact.source.location;
      if (!file) continue;
      for (const declaration of Object.values(fact.fields)) {
        const {property, value, important} = declaration;
        winners.push({property, value, file, important});
      }
    }
  }
  if (!winners.length) {
    return {
      status: "unknown-origin",
      reason: "no supplied stylesheet contains the winning declaration",
      winners,
    };
  }
  return {status: "located", winners};
}
