// One bounded display list per surface. Never retain objects supplied by the app.
const paths = new Map(Object.entries({
  beginPath: 0, closePath: 0, moveTo: 2, lineTo: 2, rect: 4, arc: 5, arcTo: 5,
  ellipse: 7, bezierCurveTo: 6, quadraticCurveTo: 4,
}));
const transforms = new Set(['scale', 'rotate', 'translate', 'transform', 'setTransform', 'resetTransform']);
const nonPainting = new Set(['measureText', 'getLineDash', 'getTransform', 'getContextAttributes', 'isContextLost',
  'createLinearGradient', 'createRadialGradient', 'createConicGradient', 'createPattern', 'createImageData',
  'getImageData', 'isPointInPath', 'isPointInStroke', 'scrollPathIntoView']);
const number = x => Number.isFinite(x) && Math.abs(x) <= 65536;
const pathLists = new WeakMap();
const identity = [1, 0, 0, 1, 0, 0];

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
      if (value.length > 32 || !value.every(number)) return this.reject('transform-or-dash');
      return this.append([name === 'matrix' ? 'setTransform' : 'setLineDash', ...value]);
    }
    if (typeof value === 'string') {
      if (value.length > 256 || /url\s*\(|var\s*\(|currentcolor|[\\;{}]/i.test(value)) return this.reject('style');
      this.characters += value.length;
    } else if (!number(value) && typeof value !== 'boolean') return this.reject('non-scalar-style');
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
    if (!coordinates.every(number) || stops.length > 32) return this.reject('gradient');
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
    if (![2, 4, 8].includes(args.length) || !args.every(number) || this.sourceCount >= 8) {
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

  call(internal, op, args) {
    if (this.failure || nonPainting.has(op)) return;
    const { state, canvas } = internal ?? {};
    if (op === 'drawImage') return this.copyImage(args);
    if (op === 'putImageData') return this.reject('pixel-dependency');
    if (op === 'fill' || op === 'fillRect' || op === 'fillText') this.paintStyle(state, 'fillStyle');
    if (op === 'stroke' || op === 'strokeRect' || op === 'strokeText') this.paintStyle(state, 'strokeStyle');
    if (this.failure) return;
    if (transforms.has(op)) return this.set('matrix', state.matrix);
    if (op === 'setLineDash') return this.set('lineDash', state.lineDash);
    // Both operations ignore extra arguments. Do not retain them (they can
    // contain app objects, callbacks or cyclic data).
    if (op === 'save' || op === 'restore') args = [];
    if (op === 'save') {
      if (this.clips.length >= 64) return this.reject('stack');
      this.clips.push(this.clipped);
    } else if (op === 'restore') {
      if (!this.clips.length) return;
      this.clipped = this.clips.pop();
    } else if (paths.has(op)) {
      const n = paths.get(op);
      const optional = op === 'arc' || op === 'ellipse';
      if (optional && args.length === n + 1 && args[n] === undefined) args.pop();
      if (n && args.length >= n && args.slice(0, n).every(x => typeof x === 'number') &&
          args.slice(0, n).some(x => !Number.isFinite(x))) return;
      if (args.length !== n && !(optional && args.length === n + 1 && typeof args[n] === 'boolean') ||
          !args.slice(0, n).every(number) || (optional && args[2] < 0) ||
          (op === 'ellipse' && args[3] < 0) || (op === 'arcTo' && args[4] < 0)) return this.reject('path');
      if (op === 'beginPath') this.path = this.lostPath = false;
      else this.path = true;
    } else if (op === 'clip' || op === 'stroke' || op === 'fill') {
      const rule = args.length === 2 && op !== 'stroke' &&
        (args[1] === 'evenodd' || args[1] === 'nonzero') ? [args[1]] : null;
      if ((args.length === 1 || rule) && pathLists.has(args[0])) {
        const path = pathLists.get(args[0]);
        if (!path || path.failure || path.commands.length + this.commands.length + 2 > 4096) return this.reject('external-path');
        this.append(['path2D']);
        for (const segment of path.commands) this.append(segment);
        this.append([op + 'Path', ...(rule ?? [])]);
        if (op === 'clip') this.clipped = true;
        else this.painted ||= path.path;
        return;
      }
      if (this.lostPath || args.length && !(op !== 'stroke' && args.length === 1 &&
          (args[0] === 'evenodd' || args[0] === 'nonzero'))) return this.reject('path-dependency');
      if (op === 'clip') this.clipped = true;
      else this.painted ||= this.path;
    } else if (op === 'clearRect' || op === 'fillRect' || op === 'strokeRect') {
      if (args.length !== 4 || !args.every(number)) return this.reject('rectangle');
      if (op === 'clearRect' && !this.clipped && args[0] === 0 && args[1] === 0 &&
          args[2] === canvas.width && args[3] === canvas.height &&
          identity.every((v, i) => state.matrix[i] === v)) return this.restart(internal);
      if (op !== 'clearRect') this.painted = true;
    } else if (op === 'fillText' || op === 'strokeText') {
      if (args.length === 4 && args[3] === undefined) args.pop();
      if (typeof args[0] === 'number' && number(args[0])) args[0] = String(args[0]);
      if (typeof args[0] !== 'string' || args[0].length > 1024 || args.length < 3 ||
          args.length > 4 || !args.slice(1).every(number)) return this.reject('text');
      this.characters += args[0].length;
      this.painted = true;
    } else return this.reject('unsupported-operation');
    this.append([op, ...args]);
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
