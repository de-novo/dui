// Which values of an answer the address of a picture was made from.

export const NO_FILE = "no file in the served build answers this path";
export const MADE_UP = "the address comes from a mocked answer, so no file is expected for it";

function parsed(body: unknown): unknown {
  if (typeof body !== "string") return body;
  try {
    return JSON.parse(body);
  } catch {
    return body;
  }
}

function collectValues(value: unknown, into: Set<string>): void {
  if (typeof value === "string" || typeof value === "number") {
    if (value !== "") into.add(String(value));
  } else if (typeof value === "object" && value !== null) {
    for (const inner of Object.values(value)) collectValues(inner, into);
  }
}

function decoded(address: string): string {
  try {
    return decodeURIComponent(address);
  } catch {
    return address;
  }
}

function standsIn(address: string, value: string): boolean {
  const continues = (character: string | undefined) =>
    character !== undefined && /[\p{L}\p{N}]/u.test(character);
  for (let at = address.indexOf(value); at >= 0; at = address.indexOf(value, at + 1)) {
    const end = at + value.length;
    const startsInWord = continues(address[at - 1]) && continues(address[at]);
    const endsInWord = continues(address[end - 1]) && continues(address[end]);
    if (!startsInWord && !endsInWord) return true;
  }
  return false;
}

/** Whether `value` stands in the address as a part of its own, and not inside a longer word. */
export function namesValue(address: string, value: string): boolean {
  return standsIn(address, value) || standsIn(decoded(address), value);
}

/** The texts and numbers inside the bodies of answers. */
export function answerValues(bodies: unknown[]): Set<string> {
  const values = new Set<string>();
  for (const body of bodies) collectValues(parsed(body), values);
  return values;
}
