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
  function locationOf({line, column}) {
    const origin = origins.findLast(sheet => sheet.firstLine <= line);
    const location = {line: line - origin.firstLine + 1, column};
    if (typeof origin.file === 'string' && origin.file.trim()) location.file = origin.file;
    return location;
  }
  const losses = [];
  const plan = buildPlan(model, fragments.join('\n'), assets, (reason, position) => {
    losses.push({...reason, location: locationOf(position)});
  });
  for (const node of plan.nodes) {
    for (const fact of node.facts) {
      fact.source.location = locationOf(fact.source.location);
      if (!fact.source.location.file) {
        fact.diagnostics.push({code: 'unknown-origin', location: fact.source.location});
      }
    }
  }
  return {...plan, losses};
}
