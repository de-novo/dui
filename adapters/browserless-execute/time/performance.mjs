// The performance timeline on the virtual clock.
import { state } from '../host/artifacts.mjs';
import { baseUrl, fixedNow } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import { virtualNow } from './clock.mjs';

// Animation libraries rightly use `performance.now()` as their clock. Expose
// the same virtual clock that schedules their frames; otherwise a fast
// deterministic execution samples wall-clock-dependent transition intermediates.
// Also implement the standard Performance Timeline / Navigation Timing / User
// Timing methods that jsdom omits so browser code querying navigation entries
// or recording marks works deterministically.
const deterministicPerformance = Object.create(window.performance ?? null);
function performanceEntryToJSON() {
  const out = {};
  for (const [key, value] of Object.entries(this)) {
    if (typeof value !== 'function') out[key] = value;
  }
  return out;
}
const navigationEntry = {
  name: window.location?.href ?? baseUrl,
  entryType: 'navigation',
  startTime: 0,
  duration: 0,
  initiatorType: 'navigation',
  nextHopProtocol: '',
  workerStart: 0,
  redirectStart: 0,
  redirectEnd: 0,
  fetchStart: 0,
  domainLookupStart: 0,
  domainLookupEnd: 0,
  connectStart: 0,
  secureConnectionStart: 0,
  connectEnd: 0,
  requestStart: 0,
  responseStart: 0,
  responseEnd: 0,
  transferSize: 0,
  encodedBodySize: 0,
  decodedBodySize: 0,
  unloadEventStart: 0,
  unloadEventEnd: 0,
  domInteractive: 0,
  domContentLoadedEventStart: 0,
  domContentLoadedEventEnd: 0,
  domComplete: 0,
  loadEventStart: 0,
  loadEventEnd: 0,
  type: 'navigate',
  redirectCount: 0,
  toJSON: performanceEntryToJSON,
};
const performanceEntries = [navigationEntry];
function resolvePerformanceMarkTime(markOrTime, fallback) {
  if (typeof markOrTime === 'number' && Number.isFinite(markOrTime)) return markOrTime;
  if (typeof markOrTime === 'string') {
    for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
      const entry = performanceEntries[index];
      if (entry.entryType === 'mark' && entry.name === markOrTime) return entry.startTime;
    }
    if (Object.prototype.hasOwnProperty.call(navigationEntry, markOrTime) && typeof navigationEntry[markOrTime] === 'number') {
      return navigationEntry[markOrTime];
    }
  }
  return fallback;
}
function installPerformanceClock() {
  Object.defineProperty(deterministicPerformance, 'now', { value: () => virtualNow, configurable: true });
  if (window.performance?.timeOrigin !== undefined) {
    Object.defineProperty(deterministicPerformance, 'timeOrigin', { value: state.virtualClock === true ? fixedNow : window.performance.timeOrigin, configurable: true });
  }
}
function installPerformanceEntries() {
  Object.defineProperty(deterministicPerformance, 'getEntries', {
    configurable: true,
    value: () => [...performanceEntries],
  });
  Object.defineProperty(deterministicPerformance, 'getEntriesByType', {
    configurable: true,
    value: (type) => performanceEntries.filter((entry) => entry.entryType === String(type)),
  });
  Object.defineProperty(deterministicPerformance, 'getEntriesByName', {
    configurable: true,
    value: (name, type) => performanceEntries.filter(
      (entry) => entry.name === String(name) && (type === undefined || entry.entryType === String(type)),
    ),
  });
}
function installUserTiming() {
  Object.defineProperty(deterministicPerformance, 'mark', {
    configurable: true,
    value: (name, options = {}) => {
      const startTime = typeof options?.startTime === 'number' && Number.isFinite(options.startTime)
        ? options.startTime
        : virtualNow;
      const entry = {
        name: String(name),
        entryType: 'mark',
        startTime,
        duration: 0,
        detail: options?.detail ?? null,
        toJSON: performanceEntryToJSON,
      };
      performanceEntries.push(entry);
      return entry;
    },
  });
  Object.defineProperty(deterministicPerformance, 'measure', {
    configurable: true,
    value: (name, startOrOptions, endMark) => {
      let startTime = 0;
      let endTime = virtualNow;
      let detail = null;
      if (startOrOptions && typeof startOrOptions === 'object') {
        detail = startOrOptions.detail ?? null;
        const hasStart = startOrOptions.start !== undefined;
        const hasEnd = startOrOptions.end !== undefined;
        const hasDuration = typeof startOrOptions.duration === 'number' && Number.isFinite(startOrOptions.duration);
        if (hasStart) startTime = resolvePerformanceMarkTime(startOrOptions.start, 0);
        if (hasEnd) endTime = resolvePerformanceMarkTime(startOrOptions.end, virtualNow);
        if (hasDuration && hasStart && !hasEnd) endTime = startTime + startOrOptions.duration;
        else if (hasDuration && hasEnd && !hasStart) startTime = endTime - startOrOptions.duration;
      } else {
        if (startOrOptions !== undefined) startTime = resolvePerformanceMarkTime(startOrOptions, 0);
        if (endMark !== undefined) endTime = resolvePerformanceMarkTime(endMark, virtualNow);
      }
      const entry = {
        name: String(name),
        entryType: 'measure',
        startTime,
        duration: endTime - startTime,
        detail,
        toJSON: performanceEntryToJSON,
      };
      performanceEntries.push(entry);
      return entry;
    },
  });
}
function installPerformanceClearing() {
  Object.defineProperty(deterministicPerformance, 'clearMarks', {
    configurable: true,
    value: (name) => {
      for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
        const entry = performanceEntries[index];
        if (entry.entryType === 'mark' && (name === undefined || entry.name === String(name))) {
          performanceEntries.splice(index, 1);
        }
      }
    },
  });
  Object.defineProperty(deterministicPerformance, 'clearMeasures', {
    configurable: true,
    value: (name) => {
      for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
        const entry = performanceEntries[index];
        if (entry.entryType === 'measure' && (name === undefined || entry.name === String(name))) {
          performanceEntries.splice(index, 1);
        }
      }
    },
  });
  Object.defineProperty(deterministicPerformance, 'clearResourceTimings', {
    configurable: true,
    value: () => {
      for (let index = performanceEntries.length - 1; index >= 0; index -= 1) {
        if (performanceEntries[index].entryType === 'resource') performanceEntries.splice(index, 1);
      }
    },
  });
  Object.defineProperty(deterministicPerformance, 'setResourceTimingBufferSize', {
    configurable: true,
    value: () => {},
  });
}
export function installPerformance() {
  installPerformanceClock();
  installPerformanceEntries();
  installUserTiming();
  installPerformanceClearing();
  define('performance', deterministicPerformance);
}
