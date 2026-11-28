// Research build-time loader. Native and browser adapters consume its JSON output.
import {readFileSync, readdirSync} from 'node:fs';

const parse = url => JSON.parse(readFileSync(url, 'utf8'));
const meanings = parse(new URL('./meanings.json', import.meta.url));

export function loadRules(directory = new URL('./platforms/', import.meta.url)) {
  const definitions = new Map();
  for (const name of readdirSync(directory).filter(name => name.endsWith('.json')).sort()) {
    const definition = parse(new URL(name, directory));
    if (name !== definition.id + '.json' || !/^[a-z][a-z0-9-]*$/.test(definition.id))
      throw Error('Invalid platform filename or ID: ' + name);
    definitions.set(definition.id, definition);
  }
  function cellsFor(id, ancestors = []) {
    const definition = definitions.get(id);
    if (!definition || ancestors.includes(id)) throw Error('Invalid platform reuse chain: ' + [...ancestors,id].join(' -> '));
    if (definition.reuse) {
      if (definition.cells) throw Error('Platform cannot both reuse and declare cells: ' + id);
      return cellsFor(definition.reuse, [...ancestors,id]);
    }
    if (Object.keys(definition.cells ?? {}).length !== meanings.length ||
        meanings.some(row => !Object.hasOwn(definition.cells ?? {}, row.id)))
      throw Error('Platform must cover the neutral meaning inventory: ' + id);
    return definition.cells;
  }
  const columns = Array.from(definitions.keys(), id => [id,cellsFor(id)]);
  if (!columns.length) throw Error('No platforms registered');
  return meanings.map(({id,fields}) => Object.freeze({
    id, fields:Object.freeze([...fields]),
    platforms:Object.freeze(Object.fromEntries(columns.map(([platform,cells])=>[platform,Object.freeze(cells[id])])))
  }));
}

export const rules = Object.freeze(loadRules());
