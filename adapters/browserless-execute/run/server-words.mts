// What the server said to the page, and what went wrong in the page: an update client shows the one
// or the other to the developer. A text that quotes neither is not known to be such a message.
// The messages stay strings of this realm. One of them at a time is compared in Rust.
import { errors, loggedErrors } from "../host/error-handles.mts";
import { page, putUnits, rules } from "../worker-rules.mts";

const said: string[] = [];

/** Called with each text that the server sends over a connection. */
export function noteServerWords(data: unknown) {
  if (typeof data !== "string") return;
  said.push(data.slice(0, page.length));
  if (said.length > page.messages) said.shift();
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

/** Whether one of the `shown` texts is part of what was said. */
export function quotesServer(shown: string[]): boolean {
  rules.dui_words_begin();
  let known = false;
  for (const text of shown) {
    putUnits(text);
    if (rules.dui_words_shown()) known = true;
  }
  if (!known) return false;
  const quoted = (text: string) => {
    putUnits(text);
    return !!rules.dui_words_quoted();
  };
  // As the page is told of an exception, which holds the message alone as well.
  const failed = ({ name, message }: (typeof errors)[number]) =>
    quoted(`Uncaught ${name ? `${name}: ` : ""}${message}`);
  return (
    said.some((message) => textsOf(message).some(quoted)) ||
    errors.some(failed) ||
    loggedErrors.some(failed)
  );
}
