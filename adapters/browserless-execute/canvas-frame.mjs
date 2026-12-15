// One bounded display list per HTML surface. Never retain objects supplied by the app.
const paths = new Map(Object.entries({
  beginPath: 0, closePath: 0, moveTo: 2, lineTo: 2, rect: 4, arc: 5, arcTo: 5,
  ellipse: 7, bezierCurveTo: 6, quadraticCurveTo: 4,
}));
const transforms = new Set(['scale', 'rotate', 'translate', 'transform', 'setTransform', 'resetTransform']);
const queries = new Set(['measureText', 'getLineDash', 'getTransform', 'getContextAttributes', 'isContextLost']);
const number = x => Number.isFinite(x) && Math.abs(x) <= 65536;
const pathLists = new WeakMap();
const identity = [1, 0, 0, 1, 0, 0];

export class CanvasFrame {
  constructor(defaults) {
    this.defaults = defaults;
    this.commands = [];
    this.clips = [];
    this.clipped = false;
    this.painted = false;
    this.path = false;
    this.lostPath = false;
    this.characters = 0;
  }

  reject(reason) {
    this.failure ??= reason;
    this.commands.length = 0;
  }

  append(command) {
    if (this.commands.length >= 4096 || this.characters > 65536) return this.reject('budget');
    this.commands.push(command);
  }

  set(name, value) {
    if (this.failure) return;
    if (name === 'matrix' || name === 'lineDash') {
      if (value.length > 32 || !value.every(number)) return this.reject('transform-or-dash');
      return this.append([name === 'matrix' ? 'setTransform' : 'setLineDash', ...value]);
    }
    if (typeof value === 'string') {
      if (value.length > 256 || /url\s*\(|var\s*\(|currentcolor|[\\;{}]/i.test(value)) return this.reject('style');
      this.characters += value.length;
    } else if (!number(value) && typeof value !== 'boolean') return this.reject('non-scalar-style');
    if (name === 'globalCompositeOperation' && value !== 'source-over' ||
        name === 'filter' && value !== 'none' || name === 'shadowBlur' && value !== 0 ||
        name === 'shadowOffsetX' && value !== 0 || name === 'shadowOffsetY' && value !== 0) {
      return this.reject('unsupported-style');
    }
    this.append(['set', name, value]);
  }

  // A clear erases pixels but does not reset state or the current path.
  restart({ stack, state }) {
    this.commands.length = 0;
    this.characters = 0;
    this.painted = false;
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

  call(internal, op, args) {
    if (this.failure || queries.has(op)) return;
    const { state, canvas } = internal ?? {};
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
      if (args.length === 1 && pathLists.has(args[0])) {
        const path = pathLists.get(args[0]);
        if (!path || path.failure || path.commands.length + this.commands.length + 2 > 4096) return this.reject('external-path');
        this.append(['path2D']);
        for (const segment of path.commands) this.append(segment);
        this.append([op + 'Path']);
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
    if (!this.painted || this.clips.length) return { frameUnavailable: 'incomplete' };
    if (width < 1 || height < 1 || width > 4096 || height > 4096 ||
        width * height > 4194304) return { frameUnavailable: 'dimensions' };
    const frame = { version: 1, width, height, commands: this.commands.slice() };
    if (Buffer.byteLength(JSON.stringify(frame)) > 131072) return { frameUnavailable: 'budget' };
    return { status: 'recorded', frame };
  }
}

// Install once, only on the opted-in HTML context. Normalize transforms and dashes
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
