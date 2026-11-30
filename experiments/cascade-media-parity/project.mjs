// Reduce extract_at_width models to declaration value and source provenance.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const model = JSON.parse(readFileSync(join(root, "evidence/model.json"), "utf8"));

function declarations(value) {
  const found = [];
  const visit = (node) => {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node)) {
      node.forEach(visit);
      return;
    }
    if (Array.isArray(node.style)) {
      for (const declaration of node.style) {
        found.push({
          property: declaration.property ?? null,
          value: declaration.value ?? null,
          from: declaration.from ?? null,
        });
      }
    }
    for (const child of Object.values(node)) visit(child);
  };
  visit(value);
  return found;
}

const summary = {};
for (const [name, project] of Object.entries(model)) {
  const widths = {};
  for (const [width, extracted] of Object.entries(project.widths)) {
    if (extracted.error) {
      widths[width] = { error: extracted.error };
      continue;
    }
    const css = project.css;
    const rows = declarations(extracted).map((row) => {
      const location = row.from?.location ?? null;
      const slice =
        location && Number.isInteger(location.start) && Number.isInteger(location.end)
          ? css.slice(location.start, location.end)
          : null;
      return {
        property: row.property,
        value: row.value,
        syntax: row.from?.syntax ?? null,
        text: row.from?.text ?? null,
        location,
        slice,
        sliceMatchesText: slice === row.from?.text,
      };
    });
    widths[width] = { declarations: rows };
  }
  summary[name] = { cssSha256: project.cssSha256, tsxSha256: project.tsxSha256, widths };
}

writeFileSync(join(root, "evidence/model-summary.json"), `${JSON.stringify(summary, null, 2)}\n`);
process.stdout.write(`${JSON.stringify(summary, null, 2)}\n`);
