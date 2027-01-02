// Events that the worker itself fires, and the report of an exception.
import { inspect } from "node:util";
import type { Document } from "../objects.mts";
import { current } from "./current.mts";
import type { Interface } from "./interfaces.mts";

const WINDOW = 0;
/** Fires an event that the page can trust. False if the page cancelled it. */
export function fireAnEvent(
  name: string,
  target: { handle: number; page?: Document },
  { name: kind }: { name: string } = { name: "Event" },
  fields: Record<string, unknown> = {},
): boolean {
  const page = target.page ?? current();
  const event = page.member(kind, "", 0xffffffff, name, fields);
  return page.call("dispatch", [target.handle, page.handle(event)!]) as boolean;
}
export default { fireAnEvent };

type Report = (error: Error & { type: string }) => void;
let unhandled: Report = () => {};
/** Who hears of an exception that the page did not deal with. */
export function hearUnhandled(report: Report) {
  unhandled = report;
}

const property = (value: any, key: string) => {
  try {
    return value?.[key];
  } catch {
    // The page can define it.
  }
};
let reporting = false;
/** Reports an exception (HTML standard, "report an exception"). */
export function reportException(window: object, error: unknown) {
  const message = property(error, "message");
  const text = typeof message === "string" ? message : `uncaught exception: ${inspect(error)}`;
  let isDealtWith = false;
  // An exception of an `error` listener goes to the console only.
  if (!reporting) {
    reporting = true;
    try {
      const fields = { cancelable: true, message: text, error };
      const ErrorEvent: Pick<Interface, "name"> = { name: "ErrorEvent" };
      isDealtWith = !fireAnEvent(
        "error",
        { handle: current().handle(window) ?? WINDOW },
        ErrorEvent,
        fields,
      );
    } finally {
      reporting = false;
    }
  }
  if (isDealtWith) return;
  const words = property(error, "name") ? `[${property(error, "name")}: ${text}]` : inspect(error);
  const report = new Error(`Uncaught ${words}`, { cause: error });
  unhandled(Object.assign(report, { type: "unhandled-exception" }));
}
