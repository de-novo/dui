// Keep prepared values and callbacks in the original host object graph.
import { checkedProject } from "./rust.mts";
import { prepareValue, returned, ungrouped } from "./observations.mts";
const ports = {
  prepareValue,
  returned,
  ungrouped,
  number: Number,
  say: (speaker: { say(key: string): unknown }, key: string) => speaker.say(key),
  push: (target: unknown[], items: unknown[]) => target.push(...items),
  pop: (target: unknown[]) => target.pop(),
  concat: (before: unknown[], after: unknown[]) => [...before, ...after],
  header: ({ content: _content, ...header }: { content?: unknown }) => header,
};
function action(name: string) {
  return (found: object, value: unknown, context?: object) =>
    checkedProject("widget_content", name, found, value, context, ports);
}
export const preparedActions = {
  pieces: action("pieces"),
  runs: action("runs"),
  output: action("output"),
  steps: action("steps"),
  place: action("place"),
  formatRows: action("formatRows"),
  formatFacts: action("formatFacts"),
  formatWord: action("formatWord"),
  evenTicks: action("evenTicks"),
  stepTicks: action("stepTicks"),
};
