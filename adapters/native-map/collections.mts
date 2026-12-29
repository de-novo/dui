// Node compares shared anchors while it serializes a layout, and owns the
// exceptions and iterators of the caller. Rust places the views.
import { call, checkedProject, project } from "./rust.mts";
import { Missing } from "./missing-fact.mts";

type Fields = Record<string, any>;
// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(this: Fields, key: string, value: unknown) {
  return key === "itemAnchor" && this.containerAnchor === value ? undefined : value;
}
const ports = {
  call,
  project,
  anchored: (request: object) => call(request, anchor),
  missing: (message: string) => new Missing(message),
  typeError: (message: string) => new TypeError(message),
  items: (selectedCells: Iterable<unknown>) => [...selectedCells],
  two: ([first, second]: Iterable<unknown>) => [first, second],
};
const live = (name: string, ...args: unknown[]) =>
  checkedProject("live_actions", `collections.${name}`, args, undefined, undefined, ports);
const action = (name: string) => (found: object, value: unknown, context?: object) =>
  live(name, found, value, context);
export const framesOf = (layout: Fields, counts: unknown, view: Fields, scale?: number) =>
  live("frames", layout, counts, view, scale);
export const collectionActions = {
  ownSize: action("ownSize"),
  laidOut: action("laidOut"),
  laidIn: action("laidIn"),
};
export const grid = action("grid");
