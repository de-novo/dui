// The host supplies ECMAScript JSON errors, property order and WHATWG URLs.
// Only primitive UTF-16 observations cross into this document's Wasm instance.
import { putUnits, readUnits, rules } from "../worker-rules.mts";

function urlLikeSpecifier(specifier: string, base: string): URL | null {
  putUnits(specifier);
  const relativeTo = rules.dui_import_relative() ? base : undefined;
  return URL.canParse(specifier, relativeTo) ? new URL(specifier, relativeTo) : null;
}

function object(value: unknown, name: string): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new TypeError(`Import map: ${name} must be an object`);
  return value as Record<string, unknown>;
}

function entries(values: Record<string, unknown>, base: string) {
  for (const [raw, address] of Object.entries(values)) {
    const href = typeof address === "string" ? urlLikeSpecifier(address, base)?.href : undefined;
    const key = urlLikeSpecifier(raw, base)?.href ?? raw;
    putUnits(raw + key + (href ?? ""));
    rules.dui_import_entry(raw.length, key.length);
  }
}

export function takeMapText(text: string, base: string) {
  const { imports = {}, scopes = {} } = object(JSON.parse(text), "the top level");
  const groups = object(scopes, '"scopes"');
  rules.dui_import_begin();
  entries(object(imports, '"imports"'), base);
  for (const [prefix, value] of Object.entries(groups)) {
    const inner = object(value, `"scopes/${prefix}"`);
    if (!URL.canParse(prefix, base)) continue;
    putUnits(new URL(prefix, base).href);
    rules.dui_import_scope();
    entries(inner, base);
  }
  rules.dui_import_commit();
}

export const hasImportMap = () => !!rules.dui_import_present();

export function moduleAddress(specifier: string, base: string): string {
  const url = urlLikeSpecifier(specifier, base);
  const name = url?.href ?? specifier;
  const protocol = url?.protocol ?? "";
  putUnits(base + specifier + protocol + name);
  const length = rules.dui_import_resolve(base.length, specifier.length, protocol.length);
  if (length === -2) throw new TypeError(`The bare specifier "${specifier}" is in no import map`);
  if (length === -1) throw new TypeError(`The import map blocks the specifier "${name}"`);
  const address = readUnits(rules.dui_import_address(), rules.dui_import_length());
  if (!length) return address;
  const rest = name.slice(length);
  const href = URL.canParse(rest, address) ? new URL(rest, address).href : "";
  putUnits(href);
  if (!rules.dui_import_finish())
    throw new TypeError(`"${name}" leaves the address of "${name.slice(0, length)}"`);
  return href;
}
