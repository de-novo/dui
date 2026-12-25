// What the headers that a page sets say about the answer to its request.

/** The CORS-safelisted request headers but `Range` (Fetch §2.2.2): they ask for no other bytes of a file. */
const FILE_KEEPS: ReadonlySet<string> = new Set([
  "accept",
  "accept-language",
  "content-language",
  "content-type",
]);

/** Whether a file that a server hands out is the same with and without this header. */
export function keepsFile(name: string): boolean {
  return FILE_KEEPS.has(name.toLowerCase());
}
