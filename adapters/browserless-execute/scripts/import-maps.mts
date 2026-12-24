// Import maps (HTML, "import maps"): what a module specifier stands for on a page.

type SpecifierMap = Map<string, string | null>;
export type ImportMap = { imports: SpecifierMap; scopes: Map<string, SpecifierMap> };

export const emptyImportMap = (): ImportMap => ({ imports: new Map(), scopes: new Map() });

// Schemes with which a URL can be taken apart at its slashes (URL Standard, "special scheme").
const SPECIAL = new Set(["ftp:", "file:", "http:", "https:", "ws:", "wss:"]);

/** The URL that a specifier names by itself, or null for a bare one. */
export function urlLikeSpecifier(specifier: string, base: string): URL | null {
  if (/^\.{0,2}\//.test(specifier))
    return URL.canParse(specifier, base) ? new URL(specifier, base) : null;
  return URL.canParse(specifier) ? new URL(specifier) : null;
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

function specifierMap(value: unknown, base: string, name: string): SpecifierMap {
  if (!isObject(value)) throw new TypeError(`Import map: "${name}" must be an object`);
  const map: SpecifierMap = new Map();
  for (const [key, address] of Object.entries(value)) {
    if (key === "") continue;
    const url = typeof address === "string" ? urlLikeSpecifier(address, base) : null;
    const usable = url && (!key.endsWith("/") || url.href.endsWith("/"));
    map.set(urlLikeSpecifier(key, base)?.href ?? key, usable ? url.href : null);
  }
  return map;
}

/** Throws a SyntaxError or a TypeError for a text that is no import map. */
export function parseImportMap(text: string, base: string): ImportMap {
  const parsed: unknown = JSON.parse(text);
  if (!isObject(parsed)) throw new TypeError("Import map: the top level must be an object");
  const { imports = {}, scopes = {} } = parsed;
  if (!isObject(scopes)) throw new TypeError('Import map: "scopes" must be an object');
  const map: ImportMap = { imports: specifierMap(imports, base, "imports"), scopes: new Map() };
  for (const [prefix, entries] of Object.entries(scopes)) {
    const inner = specifierMap(entries, base, `scopes/${prefix}`);
    if (URL.canParse(prefix, base)) map.scopes.set(new URL(prefix, base).href, inner);
  }
  return map;
}

function addMissing(to: SpecifierMap, from: SpecifierMap) {
  for (const [key, address] of from) if (!to.has(key)) to.set(key, address);
}
/** Adds a later map of the same document: what is there already stays as it is. */
export function mergeImportMap(map: ImportMap, later: ImportMap) {
  addMissing(map.imports, later.imports);
  for (const [prefix, entries] of later.scopes) {
    const own = map.scopes.get(prefix);
    if (own) addMissing(own, entries);
    else map.scopes.set(prefix, new Map(entries));
  }
}

// The longest key comes first, so that "a/b/" wins over "a/".
function mostSpecificFirst<Value>(map: Map<string, Value>): [string, Value][] {
  return [...map].sort(([a], [b]) => (a < b ? 1 : -1));
}

function match(specifier: string, asUrl: URL | null, map: SpecifierMap): string | null {
  for (const [key, address] of mostSpecificFirst(map)) {
    const whole = key === specifier;
    const prefix =
      key.endsWith("/") && specifier.startsWith(key) && (!asUrl || SPECIAL.has(asUrl.protocol));
    if (!whole && !prefix) continue;
    if (address === null) throw new TypeError(`The import map blocks the specifier "${specifier}"`);
    if (whole) return address;
    const rest = specifier.slice(key.length);
    const url = URL.canParse(rest, address) ? new URL(rest, address).href : null;
    if (!url?.startsWith(address))
      throw new TypeError(`"${specifier}" leaves the address of "${key}"`);
    return url;
  }
  return null;
}

/** The address that `specifier` stands for in the script at `base`. */
export function resolveImport(map: ImportMap, specifier: string, base: string): string {
  const asUrl = urlLikeSpecifier(specifier, base);
  const normalized = asUrl?.href ?? specifier;
  for (const [prefix, entries] of mostSpecificFirst(map.scopes)) {
    if (prefix !== base && !(prefix.endsWith("/") && base.startsWith(prefix))) continue;
    const found = match(normalized, asUrl, entries);
    if (found) return found;
  }
  const found = match(normalized, asUrl, map.imports) ?? asUrl?.href;
  if (!found) throw new TypeError(`The bare specifier "${specifier}" is in no import map`);
  return found;
}
