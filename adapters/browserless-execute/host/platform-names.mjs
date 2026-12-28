// The names an application sees on the interfaces and functions of the platform.
import { languageGlobals } from './realms.mjs';
import { window } from './sandbox.mjs';

// Web IDL names an operation after its identifier (§3.7.7). The functions behind attributes
// keep their names: there are thousands, and no application looks at them.
function nameFunction(value, name) {
  if (value.name !== name) Object.defineProperty(value, 'name', { value: name, configurable: true });
}
function nameOperations(holder) {
  for (const key of Object.getOwnPropertyNames(holder)) {
    if (key === 'constructor') continue;
    const { value } = Object.getOwnPropertyDescriptor(holder, key);
    if (typeof value === 'function') nameFunction(value, key);
  }
}

// An interface an application meets only through its objects.
export function nameInterface(constructor, name) {
  Object.defineProperty(constructor, 'name', { value: name, configurable: true });
}

// The bundler renames some classes of the DOM engine, such as `Event2`, and the interfaces and
// functions this runtime adds have names of its own. An application sees both, for example in `constructor.name`.
export function installPlatformNames(target = window) {
  for (const key of Object.getOwnPropertyNames(target)) {
    // The language names its own functions: `String.prototype.trimLeft` is called `trimStart`.
    if (key.startsWith('_') || languageGlobals.has(key)) continue;
    const { value } = Object.getOwnPropertyDescriptor(target, key);
    if (typeof value === 'function') {
      // A second global for one interface, such as `webkitURL`, does not rename it.
      if (target[value.name] !== value) nameFunction(value, key);
      nameOperations(value);
      if (value.prototype) nameOperations(value.prototype);
    } else if (value !== null && typeof value === 'object' && value !== target) {
      nameOperations(value);
    }
  }
  if (target.document) nameOperations(target.document);
}
