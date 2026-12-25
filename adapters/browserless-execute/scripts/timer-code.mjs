// Timers that an application gives text instead of a function (HTML §8.7). The text runs as a
// classic script of the window, in its global scope.
import path from 'node:path';
import vm from 'node:vm';
import { htmlPath } from '../host/options.mjs';
import { context, window } from '../host/sandbox.mjs';
import { loadDynamicHtmlModule } from './module-graph.mjs';

const filename = path.resolve(htmlPath);

/** Makes the handlers of text for the timers of one window. */
export function timerCode(target) {
  // The same text is the same handler: a timer that sets itself again is a loop.
  const handlers = new Map();
  const options = { filename };
  // Modules belong to the document. In a frame an import has no loader, and fails.
  if (target === window) options.importModuleDynamically = (specifier, _, attributes) =>
    loadDynamicHtmlModule(specifier, filename, attributes);
  return (source) => {
    const text = `${source}`;
    if (!handlers.has(text)) {
      handlers.set(text, () => { vm.runInContext(text, target === window ? context : target._globalObject, options); });
    }
    return handlers.get(text);
  };
}
