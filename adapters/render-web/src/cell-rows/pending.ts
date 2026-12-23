// Properties whose cell tables are still to be written. Each has a CSS counterpart, so it
// does not belong in `without-proof.ts`; until its table exists its cells report
// `not-implemented` and get no fixture. A property leaves this list when its table lands.

const PENDING: { group: string; properties: string[] }[] = [];

const pending = new Set(PENDING.flatMap((entry) => entry.properties));

/** Whether a property's table is still to be written. */
export function isPendingRow(property: string): boolean {
  return pending.has(property);
}
