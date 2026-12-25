// Errors of the executed application, as evidence.
import { types } from 'node:util';
import { applicationStack } from '../application-stack.mjs';
import { moduleLoadErrors } from './artifacts.mjs';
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
// The error objects that the page gave to `console.error()`. It caught these, as a part that draws
// something else instead of what failed does, and tells the developer.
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
export function recordUncaughtError(type, error) {
  const serialized = serializeError(error, { type });
  errors.push(serialized);
  uncaughtErrors.push(serialized);
  if (serialized.phase === 'module-load' || !isOfApplication(type, serialized)) runtimeFaults.push(serialized);
}
// A stack keeps the frames of the application only. A promise can be rejected by the platform, with
// none of them, as `fetch` does.
function isOfApplication(type, { stack }) {
  return stack === undefined || /unhandled/i.test(type) || /\n {4}at /.test(stack);
}
export function installHostErrorHandlers() {
  process.on('uncaughtException', (error) => {
    recordUncaughtError('uncaughtException', error);
  });
  process.on('unhandledRejection', (reason) => {
    recordUncaughtError('unhandledRejection', reason);
  });
}

let reportedNow = null;
function observeReportedErrors() {
  window.reportError = new Proxy(window.reportError, {
    apply(report, self, args) {
      const outer = reportedNow;
      reportedNow = { error: args[0] };
      try {
        return Reflect.apply(report, self, args);
      } finally {
        reportedNow = outer;
      }
    },
  });
}

function observeLoggedErrors() {
  const seen = new WeakSet();
  const { console } = window;
  console.error = new Proxy(console.error, {
    apply(log, self, args) {
      for (const given of args) {
        if (!types.isNativeError(given) || seen.has(given)) continue;
        if (loggedErrors.length >= LOGGED_ERRORS_KEPT) break;
        seen.add(given);
        loggedErrors.push(serializeError(given, { type: 'logged-error' }));
      }
      return Reflect.apply(log, self, args);
    },
  });
}

export function installWindowErrorHandlers() {
  observeReportedErrors();
  observeLoggedErrors();
  window.addEventListener('error', (event) => {
    event.preventDefault();
    const error = event.error ?? event.message;
    if (reportedNow && Object.is(event.error, reportedNow.error)) {
      const reported = serializeError(error, { type: 'reported-error' });
      errors.push(reported);
      reportedErrors.push(reported);
      return;
    }
    recordUncaughtError('error', error);
  });
  window.addEventListener('unhandledrejection', (event) => {
    event.preventDefault();
    recordUncaughtError('unhandledrejection', event.reason);
  });
}
