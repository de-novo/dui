// Exception objects, promise identity and cancellation belong to the live
// realm. Rust selects the evidence lists and filters the worker stack.
import { types } from "node:util";
import { applicationStack, errorEvents as event, putUnits, rules } from "../worker-rules.mts";
import { moduleLoadErrors } from "./artifacts.mjs";
import { withImportEvidence } from "../scripts/served-imports.mts";
import {
  exceptionDetails,
  isDealtWith,
  observeExceptions,
  tellException,
  tellRejection,
} from "./error-events.mts";
import { endRun } from "./memory.mts";
import { window } from "./sandbox.mjs";

type Extra = { type?: string; src?: string; attribute?: string };
export type ErrorEvidence = Extra & {
  name?: string;
  message: string;
  phase?: string;
  missingModule?: string;
  stack?: string;
};

export const errors: ErrorEvidence[] = [];
export const uncaughtErrors: ErrorEvidence[] = [];
export const runtimeFaults: ErrorEvidence[] = [];
export const reportedErrors: ErrorEvidence[] = [];
export const loggedErrors: ErrorEvidence[] = [];
export let moduleError: ErrorEvidence | null = null;
export function setModuleError(error: ErrorEvidence) {
  moduleError = error;
}

export function serializeError(error: unknown, extra: Extra = {}): ErrorEvidence {
  // Only the loader holds the key. A property on a thrown object cannot
  // establish that a script was missing.
  const object = error !== null && typeof error === "object" ? error : null;
  const missing = object && moduleLoadErrors.get(object);
  if (missing) {
    return {
      ...extra,
      phase: "module-load",
      missingModule: missing.role,
      name: "Error",
      message: missing.message,
    };
  }
  const { name, message, stack: trace } = exceptionDetails(error);
  const stack = trace && applicationStack(trace);
  const row = {
    ...extra,
    ...(object && moduleLoadErrors.has(object) ? { phase: "module-load" } : {}),
    ...(name ? { name } : {}),
    message,
    ...(stack ? { stack } : {}),
  };
  return object ? withImportEvidence(object, row) : row;
}

const known = new WeakSet<object>();
function record(
  kind: number,
  error: unknown,
  row: ErrorEvidence,
  cancelled = false,
  fault = false,
) {
  const native = types.isNativeError(error) ? error : null;
  const lists = rules.dui_error_lists(
    kind,
    cancelled,
    fault,
    !!native && known.has(native),
    loggedErrors.length,
  );
  if (lists & event.ERROR_RAISED_LIST) errors.push(row);
  if (lists & event.ERROR_UNCAUGHT_LIST) uncaughtErrors.push(row);
  if (lists & event.ERROR_REPORTED_LIST) reportedErrors.push(row);
  if (lists & event.ERROR_FAULT_LIST) runtimeFaults.push(row);
  if (lists & event.ERROR_LOGGED_LIST) {
    if (native) known.add(native);
    loggedErrors.push(row);
  }
}

function runtimeFault(row: ErrorEvidence) {
  if (row.stack !== undefined) putUnits(row.stack);
  return (
    rules.dui_error_fault(
      row.phase === "module-load",
      row.type === "unhandledRejection",
      row.stack !== undefined,
    ) !== 0
  );
}

export function recordThrown(error: unknown, extra: Extra, view: object = window) {
  const row = serializeError(error, extra);
  record(event.ERROR_THROWN, error, row, tellException(error, view));
  return row;
}

export function noteUncaught(row: ErrorEvidence) {
  record(event.ERROR_DEDICATED, undefined, row);
}

export function recordUncaughtError(type: string, error: unknown) {
  const row = serializeError(error, { type });
  record(event.ERROR_UNCAUGHT, error, row, false, runtimeFault(row));
}

// A trap of our own module. An error of the page's `WebAssembly` is one of its realm, not of this one.
function endAfterTrap(error: unknown) {
  if (error instanceof WebAssembly.RuntimeError)
    endRun("host-code-failed", { name: "HostCodeFailed", message: `a trap: ${error.message}` });
}

export function installHostErrorHandlers(
  routeWorkerRejection: (promise: Promise<unknown>, reason: unknown) => boolean,
  workerRejectionHandled: (promise: Promise<unknown>) => void,
) {
  process.on("uncaughtException", (error) => {
    endAfterTrap(error);
    const type = "uncaughtException";
    const row = serializeError(error, { type });
    if (!runtimeFault(row) && tellException(error)) record(event.ERROR_CAUGHT, error, row);
    else recordUncaughtError(type, error);
  });
  process.on("unhandledRejection", (reason, promise) => {
    if (routeWorkerRejection(promise, reason)) return;
    endAfterTrap(reason);
    const type = "unhandledRejection";
    const row = serializeError(reason, { type });
    if (tellRejection(promise, reason) && !runtimeFault(row))
      record(event.ERROR_CAUGHT, reason, row);
    else recordUncaughtError(type, reason);
  });
  process.on("rejectionHandled", workerRejectionHandled);
}

export function installWindowErrorHandlers() {
  window.reportError = new Proxy(window.reportError, {
    apply(report, self, args) {
      let answer;
      const cancelled = isDealtWith(args[0], () => {
        answer = Reflect.apply(report, self, args);
      });
      const row = serializeError(args[0], { type: "reported-error" });
      record(event.ERROR_REPORTED, args[0], row, cancelled);
      return answer;
    },
  });
  const { console } = window;
  console.error = new Proxy(console.error, {
    apply(log, self, args) {
      for (const value of args) {
        if (types.isNativeError(value)) {
          record(event.ERROR_CAUGHT, value, serializeError(value, { type: "logged-error" }));
        }
      }
      return Reflect.apply(log, self, args);
    },
  });
  observeExceptions((error) => {
    const row = serializeError(error, { type: "error" });
    record(event.ERROR_CAUGHT, error, row);
    return () => {
      const index = loggedErrors.indexOf(row);
      if (index >= 0) loggedErrors.splice(index, 1);
      recordUncaughtError("error", error);
    };
  });
}
