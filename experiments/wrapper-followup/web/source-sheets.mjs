import postcss from 'postcss';
import {buildPlan} from './wrapper.mjs';

export function parseArchiveCss(css) {
  return postcss.parse(css, {from: undefined});
}

// Preserve the boundaries of the supplied archive inputs while using the
// existing selector, layer and source-order rules across all of them.
export function buildNamedPlan(model, sheets, assets = {}) {
  const origins = [];
  const fragments = [];
  let firstLine = 1;
  for (const {file, css} of sheets) {
    // Parse each input independently so an invalid sheet cannot consume the
    // next one. PostCSS normalizes a leading byte-order mark in input.css.
    const sheet = parseArchiveCss(css);
    const source = sheet.source.input.css;
    fragments.push(source);
    origins.push({file, firstLine});
    firstLine += source.split('\n').length;
  }
  const plan = buildPlan(model, fragments.join('\n'), assets);
  for (const node of plan.nodes) {
    for (const fact of node.facts) {
      const combined = fact.source.location;
      const origin = origins.findLast(sheet => sheet.firstLine <= combined.line);
      fact.source.location = {line: combined.line - origin.firstLine + 1, column: combined.column};
      if (typeof origin.file === 'string' && origin.file.trim()) {
        fact.source.location.file = origin.file;
      } else {
        fact.diagnostics.push({code: 'unknown-origin', location: fact.source.location});
      }
    }
  }
  return plan;
}
