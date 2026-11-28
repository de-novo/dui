import { rules } from './table.mjs';

// Some web adapters retain a winning CSS declaration until it is painted.
// Native targets need a conversion before they can consume that representation.
function declarationFields(cell, fields) {
  return (cell.cssDeclarationFields ?? []).filter(name => {
    const value = fields[name];
    return value && typeof value.property === 'string' && typeof value.value === 'string'
      && typeof value.important === 'boolean';
  });
}

export function compile(rows = rules) {
  const read = new Map();
  const draw = new Map();
  for (const row of rows) {
    if (draw.has(row.id)) throw Error('Duplicate meaning: ' + row.id);
    draw.set(row.id, row);
    for (const platform of Object.keys(row.platforms)) {
      const cell = row.platforms[platform];
      if (!cell?.read || !cell.draw || !cell.loss) throw Error('Incomplete cell: ' + row.id + '/' + platform);
      if (Object.hasOwn(cell, 'cssDeclarationFields') && (!Array.isArray(cell.cssDeclarationFields) ||
          cell.cssDeclarationFields.some(field => !row.fields.includes(field)))) {
        throw Error('Unregistered CSS declaration field: ' + row.id + '/' + platform);
      }
      const key = platform + '/' + cell.read;
      if (read.has(key)) throw Error('Ambiguous source operation: ' + key);
      read.set(key, row);
    }
  }
  return {
    extract({ platform, operation, values = {}, location }) {
      const key = platform + '/' + operation;
      const row = read.get(key);
      if (!row) return { diagnostics: [{ code:'unsupported-source-operation', key, location }] };
      const fields = {}, residual = {};
      for (const [name,value] of Object.entries(values)) {
        if (row.fields.includes(name)) fields[name] = value;
        else residual[name] = value;
      }
      const diagnostics = Object.keys(residual).map(field => ({code:'platform-specific-field',field,location}));
      const source = {platform,operation,location,residual};
      const declarations = declarationFields(row.platforms[platform], fields);
      if (declarations.length) source.cssDeclarationFields = declarations;
      return { meaning: row.id, fields, source, diagnostics };
    },
    lower(fact, target) {
      const diagnostics = [...(fact.diagnostics ?? [])];
      if (!fact.meaning && diagnostics.length) return { diagnostics };
      const row = draw.get(fact.meaning);
      const cell = row && Object.hasOwn(row.platforms, target) ? row.platforms[target] : undefined;
      const location = fact.source?.location;
      if (!cell) {
        diagnostics.push({code: 'unsupported-target', target, location});
        return { diagnostics };
      }
      if (!Object.hasOwn(row.platforms, fact.source?.platform)) {
        diagnostics.push({code: 'unknown-source-platform', meaning: row.id, location});
        return { diagnostics };
      }
      if (cell.draw === 'unsupported') {
        diagnostics.push({
          code: 'unsupported-target-operation',
          target,
          meaning: row.id,
          detail: cell.loss,
          location: fact.source.location,
        });
        return { diagnostics };
      }
      const sourceCell = row.platforms[fact.source.platform];
      const incompatible = declarationFields(sourceCell, fact.fields ?? {})
        .filter(field => !cell.cssDeclarationFields?.includes(field));
      if (incompatible.length) {
        for (const field of incompatible) {
          diagnostics.push({code:'unconverted-css-declaration', meaning:row.id, field, target, location});
        }
        return {diagnostics};
      }
      if (fact.source.platform !== target) {
        for (const platform of [fact.source.platform,target]) {
          diagnostics.push({code:'check-platform-semantics',platform,detail:row.platforms[platform].loss,location:fact.source.location});
        }
      }
      return {operation:cell.draw, fields:{...fact.fields}, platformFields:fact.source.platform===target?fact.source.residual:{}, diagnostics};
    }
  };
}
