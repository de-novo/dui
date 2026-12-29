// What the server said to the page, and what went wrong in the page: an update client shows the one
// or the other to the developer. A text that quotes neither is not known to be such a message.
import { errors, loggedErrors } from "../host/error-handles.mts";

const MESSAGES_KEPT = 20;
const LENGTH_KEPT = 200_000;
/** A shorter text is found in nearly every message. */
const LEAST_QUOTE = 8;
const said: string[] = [];

/** Called with each text that the server sends over a connection. */
export function noteServerWords(data: unknown) {
  if (typeof data !== "string") return;
  said.push(data.slice(0, LENGTH_KEPT));
  if (said.length > MESSAGES_KEPT) said.shift();
}

function* texts(value: unknown): Generator<string> {
  if (typeof value === "string") yield value;
  else if (value && typeof value === "object")
    for (const part of Object.values(value)) yield* texts(part);
}

function textsOf(message: string): string[] {
  try {
    return [...texts(JSON.parse(message))];
  } catch {
    return [message];
  }
}

// Servers colour their messages for a terminal, and a page breaks lines elsewhere.
const COLOURS = new RegExp(`${String.fromCharCode(27)}\\[[\\d;]*m`, "g");
const plain = (text: string) => text.replace(COLOURS, "").replace(/\s+/g, " ").trim();

/** Whether one of the `shown` texts is part of what was said. */
export function quotesServer(shown: string[]): boolean {
  const pieces = shown.map(plain).filter((text) => text.length >= LEAST_QUOTE);
  if (!pieces.length) return false;
  // As the page is told of an exception, which holds the message alone as well.
  const failed = [...errors, ...loggedErrors].map(
    ({ name, message }) => `Uncaught ${name ? `${name}: ` : ""}${message}`,
  );
  const known = [...said.flatMap(textsOf), ...failed].map(plain);
  return known.some((text) => pieces.some((piece) => text.includes(piece)));
}
