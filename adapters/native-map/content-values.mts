// Rust determines what to write, including writes before failure, and applies
// it to the caller's collections. Node keeps the speaker and the live Set.
import { transfer } from "./inputs.mts";
import { catalog } from "./content.mts";
import { ungrouped } from "./observations.mts";
import { checkedProject } from "./rust.mts";

type Speaker = {
  say(key: unknown): unknown;
  complete(view: object, words: unknown): unknown;
};
const ports = {
  transfer,
  catalog,
  typeError: (message: string) => new TypeError(message),
  ungrouped,
  say: (speaker: Speaker, key: unknown) => speaker.say(key),
  complete: (speaker: Speaker, view: object, words: unknown) => speaker.complete(view, words),
  add: (set: Set<unknown>, key: unknown) => set.add(key),
};
export const contentValue = (action: string) => (found: object, value: unknown, context: object) =>
  checkedProject(
    "live_actions",
    "values",
    [action, found, value, context],
    undefined,
    undefined,
    ports,
  );
