// Errors of the executed application, as evidence.
import { types } from 'node:util';
import { applicationStack } from '../application-stack.mjs';
import { routeWorkerRejection, workerRejectionHandled } from '../dedicated/rejections.mts';
import { moduleLoadErrors } from './artifacts.mjs';
import { isDealtWith, observeExceptions, tellException, tellRejection } from './error-events.mts';
import { window } from './sandbox.mjs';

export const errors = [];
// What the application threw and nobody handled. A browser keeps the page it has drawn.
export const uncaughtErrors = [];
// The same, where the runtime itself or a script that cannot be loaded is the cause: the page is
// then not what a browser shows.
export const runtimeFaults = [];
// What the page handed to `reportError()` itself. It dealt with these and went on, so they end nothing:
// https://html.spec.whatwg.org/multipage/webappapis.html#dom-reporterror
export const reportedErrors = [];
// The error objects that the page gave to `console.error()`, and those whose event it cancelled. It
// caught these, as a part that draws something else instead of what failed does.
export const loggedErrors = [];
// A page can log in a loop; the first ones say what is wrong.
const LOGGED_ERRORS_KEPT = 50;
export let moduleError = null;
export function setModuleError(error) {
  moduleError = error;
}

export function serializeError(error, extra = {}) {
  // Only the loader can bind this evidence. Application errors and rethrows
  // can supply arbitrary messages, stacks and properties.
  const missing = moduleLoadErrors.get(error);
  if (missing) {
    return { ...extra, phase: 'module-load', missingModule: missing.role, name: 'Error', message: missing.message };
  }
  const isObject = error !== null && typeof error === 'object';
  const name = isObject && typeof error.name === 'string' && error.name ? error.name : undefined;
  const message = isObject && typeof error.message === 'string' ? error.message : String(error);
  const stack = isObject && typeof error.stack === 'string' && error.stack ? applicationStack(error.stack) : undefined;
  return {
    ...extra,
    ...(isObject && moduleLoadErrors.has(error) ? { phase: 'module-load' } : {}),
    ...(name ? { name } : {}),
    message,
    ...(stack ? { stack } : {}),
  };
}
const isKnown = new WeakSet();
/** Lists an error that the page caught, once. */
function noteCaught(error, record) {
  if (loggedErrors.length >= LOGGED_ERRORS_KEPT) return;
  if (types.isNativeError(error)) {
    if (isKnown.has(error)) return;
    isKnown.add(error);
  }
  loggedErrors.push(record);
}
/** Tells the page of what its script threw in `view` and lists it, with what `extra` says of it. */
export function recordThrown(error, extra, view = window) {
  const record = serializeError(error, extra);
  if (tellException(error, view)) noteCaught(error, record);
  else errors.push(record);
  return record;
}
// A stack keeps the frames of the application only. A promise can be rejected by the platform, with
// none of them, as `fetch` does.
function isRuntimeFault({ phase, stack, type }) {
  if (phase === 'module-load') return true;
  return type !== 'unhandledRejection' && stack !== undefined && !/\n {4}at /.test(stack);
}
function noteUncaught(record) {
  errors.push(record);
  uncaughtErrors.push(record);
}
// The owner can receive error metadata. Only bounded text from that
// report belongs here, and the worker's exception stays in its realm.
const WORKER_ERROR_CHARS = 4096;
let workerErrorsKept = 0;
function workerText(value) {
  return typeof value === 'string' ? value.slice(0, WORKER_ERROR_CHARS).toWellFormed() : '';
}
function recordWorkerFailure(type, message, src) {
  if (workerErrorsKept >= LOGGED_ERRORS_KEPT) return;
  workerErrorsKept++;
  noteUncaught({ type, message: workerText(message), src: workerText(src) });
}
export function recordWorkerError(message, src) {
  recordWorkerFailure('worker-error', message, src);
}
function recordWorkerRejection(message, src) {
  recordWorkerFailure('worker-unhandled-rejection', message, src);
}
/** Lists an error that the page is not told of. */
export function recordUncaughtError(type, error) {
  const record = serializeError(error, { type });
  noteUncaught(record);
  if (isRuntimeFault(record)) runtimeFaults.push(record);
}
export function installHostErrorHandlers() {
  process.on('uncaughtException', (error) => {
    const type = 'uncaughtException';
    const record = serializeError(error, { type });
    if (!isRuntimeFault(record) && tellException(error)) noteCaught(error, record);
    else recordUncaughtError(type, error);
  });
  process.on('unhandledRejection', (reason, promise) => {
    if (routeWorkerRejection(promise, reason, recordWorkerRejection)) return;
    const type = 'unhandledRejection';
    const record = serializeError(reason, { type });
    // Without a script that cannot be loaded the page is not what a browser shows.
    if (tellRejection(promise, reason) && !isRuntimeFault(record)) noteCaught(reason, record);
    else recordUncaughtError(type, reason);
  });
  process.on('rejectionHandled', workerRejectionHandled);
}

function observeReportedErrors() {
  window.reportError = new Proxy(window.reportError, {
    apply(report, self, args) {
      let answer;
      const isCaught = isDealtWith(args[0], () => {
        answer = Reflect.apply(report, self, args);
      });
      const record = serializeError(args[0], { type: 'reported-error' });
      if (isCaught) noteCaught(args[0], record);
      else errors.push(record);
      reportedErrors.push(record);
      return answer;
    },
  });
}

function observeLoggedErrors() {
  const { console } = window;
  console.error = new Proxy(console.error, {
    apply(log, self, args) {
      for (const given of args) {
        if (types.isNativeError(given)) noteCaught(given, serializeError(given, { type: 'logged-error' }));
      }
      return Reflect.apply(log, self, args);
    },
  });
}

export function installWindowErrorHandlers() {
  observeReportedErrors();
  observeLoggedErrors();
  observeExceptions((error) => {
    const record = serializeError(error, { type: 'error' });
    noteCaught(error, record);
    return () => {
      const place = loggedErrors.indexOf(record);
      if (place >= 0) loggedErrors.splice(place, 1);
      recordUncaughtError('error', error);
    };
  });
}
