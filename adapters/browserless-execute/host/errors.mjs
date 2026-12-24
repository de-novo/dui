// Errors of the executed application, as evidence.
import { applicationStack } from '../application-stack.mjs';
import { moduleLoadErrors } from './artifacts.mjs';
import { window } from './sandbox.mjs';

export const errors = [];
export const uncaughtErrors = [];
// What the page handed to `reportError()` itself. It dealt with these and went on, so they end nothing:
// https://html.spec.whatwg.org/multipage/webappapis.html#dom-reporterror
export const reportedErrors = [];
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

export function installWindowErrorHandlers() {
  observeReportedErrors();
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
