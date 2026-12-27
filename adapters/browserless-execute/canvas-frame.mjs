// One bounded display list per surface. Never retain objects supplied by the app.
import { isIgnored, isNumber, operations, pathLists } from './canvas/frame-operations.mjs';

const paintStyles = new Map(Object.entries({
  fill: 'fillStyle', fillRect: 'fillStyle', fillText: 'fillStyle',
  stroke: 'strokeStyle', strokeRect: 'strokeStyle', strokeText: 'strokeStyle',
}));

export class CanvasFrame {
  constructor(defaults, gradients, sourceFrame) {
    this.gradients = gradients;
    this.sourceFrame = sourceFrame;
    this.defaults = defaults;
    this.commands = [];
    this.clips = [];
    this.clipped = false;
    this.path = false;
    this.lostPath = false;
    this.clearCommands();
  }

  clearCommands() {
    this.commands.length = 0;
    this.painted = false;
    this.characters = 0;
    this.version = 1;
    this.sourceCount = 0;
    this.sourcePixels = 0;
    this.sourceCommands = 0;
  }

  reject(reason) {
    this.failure ??= reason;
    this.commands.length = 0;
  }

  append(command) {
    if (this.failure) return;
    if (this.commands.length + this.sourceCommands >= 4096 || this.characters > 65536) {
      return this.reject('budget');
    }
    this.commands.push(command);
  }

  set(name, value) {
    if (this.failure) return;
    if (this.gradients?.has(value)) return;
    if (name === 'matrix' || name === 'lineDash') {
      if (value.length > 32 || !value.every(isNumber)) return this.reject('transform-or-dash');
      return this.append([name === 'matrix' ? 'setTransform' : 'setLineDash', ...value]);
    }
    if (typeof value === 'string') {
      if (value.length > 256 || /url\s*\(|var\s*\(|currentcolor|[\\;{}]/i.test(value)) return this.reject('style');
      this.characters += value.length;
    } else if (!isNumber(value) && typeof value !== 'boolean') return this.reject('non-scalar-style');
    // Composite operations and shadows are recorded; the conversion names what the model
    // cannot express. A filter reads the page's resources, so it stays rejected.
    if (name === 'filter' && value !== 'none') return this.reject('unsupported-style');
    this.append(['set', name, value]);
  }

  // A clear erases pixels but does not reset state or the current path.
  restart({ stack, state }) {
    this.clearCommands();
    this.lostPath = this.path;
    let previous = this.defaults;
    for (const layer of [...stack, state]) {
      for (const key of Object.keys(this.defaults)) {
        const value = layer[key];
        if (value !== previous[key] && !(Array.isArray(value) &&
            value.length === previous[key].length && value.every((v, i) => v === previous[key][i]))) {
          this.set(key, value);
        }
      }
      if (layer !== state) this.append(['save']);
      previous = layer;
    }
  }

  // A gradient is mutable even after assignment or save(). Freeze its stops
  // immediately before each paint, under the transform used for that paint.
  paintStyle(state, key) {
    const gradient = this.gradients.get(state[key]);
    if (!gradient) return;
    const { kind, coordinates, stops } = gradient;
    if (!coordinates.every(isNumber) || stops.length > 32) return this.reject('gradient');
    const colors = [];
    for (const { offset, color } of stops) {
      if (color.length > 256 || /url\s*\(|var\s*\(|currentcolor|[\\;{}]/i.test(color)) return this.reject('gradient');
      this.characters += color.length;
      colors.push([offset, color]);
    }
    this.version = 2;
    this.append(['gradient', key, kind, coordinates, colors]);
  }

  copyImage([image, ...args]) {
    if (![2, 4, 8].includes(args.length) || !args.every(isNumber) || this.sourceCount >= 8) {
      return this.reject('image');
    }
    const frame = this.sourceFrame(image, this);
    if (!frame) return this.reject('image-source');
    this.sourcePixels += frame.width * frame.height;
    if (this.sourcePixels > 4194304) return this.reject('image-budget');
    this.sourceCount++;
    this.sourceCommands += frame.commands.length;
    this.version = 2;
    this.append(['drawImage', frame, ...args]);
    this.painted = true;
  }

  /** Records one method call, after the context has processed it. */
  call(internal, op, args) {
    if (this.failure || isIgnored(op, args)) return;
    const record = operations.get(op);
    if (!record) return this.reject('unsupported-operation');
    const state = internal?.state;
    if (paintStyles.has(op)) {
      this.paintStyle(state, paintStyles.get(op));
      if (this.failure) return;
    }
    const command = record(this, { op, args, internal, state });
    if (command) this.append(command);
  }

  evidence(width, height) {
    if (this.failure) return { frameUnavailable: this.failure };
    if (this.painted && this.clips.length) return { frameUnavailable: 'incomplete' };
    if (!Number.isInteger(width) || !Number.isInteger(height) || width < 1 || height < 1 || width > 4096 || height > 4096 ||
        width * height > 4194304) return { frameUnavailable: 'dimensions' };
    const frame = { version: this.version, width, height, commands: this.commands.slice() };
    if (Buffer.byteLength(JSON.stringify(frame)) > 131072) return { frameUnavailable: 'budget' };
    return { status: 'recorded', frame };
  }
}

// Install once, only on the opted-in contexts. Normalize transforms and dashes
// after the ordinary context has processed their arguments (including iterators).
export function observeCanvasCalls(proto, internals) {
  for (const [name, desc] of Object.entries(Object.getOwnPropertyDescriptors(proto))) {
    if (name === 'constructor' || name === 'reset') continue;
    const method = desc.value;
    const setter = desc.set;
    if (method) {
      desc.value = function (...args) {
        const result = method.apply(this, args);
        const internal = internals.get(this);
        internal.frame?.call(internal, name, args);
        return result;
      };
    } else if (setter) {
      desc.set = function (value) {
        const internal = internals.get(this);
        const previous = internal.state[name];
        setter.call(this, value);
        if (previous !== internal.state[name]) internal.frame?.set(name, internal.state[name]);
      };
    } else continue;
    Object.defineProperty(proto, name, desc);
  }
}

// An explicit path is independent of the context's current path. Never invoke
// app methods or accept SVG strings, inherited paths or arbitrary path objects.
export function observePaths(Base) {
  class Path2D extends Base {
    constructor(...args) {
      super();
      pathLists.set(this, args.length ? null : new CanvasFrame({}));
    }
  }
  for (const name of Object.getOwnPropertyNames(Base.prototype)) {
    if (name === 'constructor') continue;
    Object.defineProperty(Path2D.prototype, name, {
      configurable: true, writable: true,
      value(...args) { pathLists.get(this)?.call(null, name, args); },
    });
  }
  return Path2D;
}
