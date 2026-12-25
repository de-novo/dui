/** What a page stored, by the name that a state uses for the store. */
export type StoredEntries = Record<
  "storage" | "sessionStorage" | "cookies",
  Record<string, string>
>;
export declare function storedEntries(): StoredEntries;
