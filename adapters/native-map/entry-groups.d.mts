// Content rules and constructor arguments arrive as untyped records. Entries
// that cannot be expanded are retained verbatim for the caller to diagnose.
export type Groups = Record<string, string | string[]>;
export function ungrouped(entries: unknown, groups?: Groups): unknown[];
