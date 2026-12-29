/** Opaque lookup result owned by the live geometry accessor. */
declare const lookup: unique symbol;
interface Lookup {
  readonly [lookup]: never;
  readonly key: string;
  readonly box?: unknown;
  readonly disconnected?: boolean;
  readonly probe?: boolean;
}
export function rectangleLookup(element: Element, api: "getBoundingClientRect"): Lookup;
export function measuredRectFrom(
  element: Element,
  api: "getBoundingClientRect",
  found: Lookup,
): DOMRect;
