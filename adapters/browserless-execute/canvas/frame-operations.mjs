// What a CanvasFrame records for each method of the context. A function returns the command to
// append, or nothing when the call draws nothing, was recorded another way or was rejected.
const pathArgumentCounts = {
  beginPath: 0, closePath: 0, moveTo: 2, lineTo: 2, rect: 4, arc: 5, arcTo: 5,
  ellipse: 7, bezierCurveTo: 6, quadraticCurveTo: 4,
};
const transforms = ['scale', 'rotate', 'translate', 'transform', 'setTransform', 'resetTransform'];
const nonPainting = new Set(['measureText', 'getLineDash', 'getTransform', 'getContextAttributes', 'isContextLost',
  'createLinearGradient', 'createRadialGradient', 'createConicGradient', 'createPattern', 'createImageData',
  'getImageData', 'isPointInPath', 'isPointInStroke', 'scrollPathIntoView']);
const identity = [1, 0, 0, 1, 0, 0];

/** The frame of each explicit path; null for a path made from arguments, which is not recorded. */
export const pathLists = new WeakMap();

export const isNumber = x => Number.isFinite(x) && Math.abs(x) <= 65536;
// CanvasRect and CanvasText return before painting for non-finite coordinates.
// Check before snapshotting a gradient. Never coerce an application object here.
export function isIgnored(op, args) {
  if (nonPainting.has(op)) return true;
  const text = op === 'fillText' || op === 'strokeText';
  if (text) {
    if (args.length !== 3 && args.length !== 4) return false;
    if (typeof args[0] !== 'string' && typeof args[0] !== 'number') return false;
  } else if (args.length !== 4 || (op !== 'clearRect' && op !== 'fillRect' && op !== 'strokeRect')) {
    return false;
  }
  let nonFinite = false;
  for (let i = text ? 1 : 0; i < args.length; ++i) {
    if (text && i === 3 && args[i] === undefined) continue;
    if (typeof args[i] !== 'number') return false;
    if (!Number.isFinite(args[i])) nonFinite = true;
  }
  return nonFinite;
}
const isFillRule = x => x === 'evenodd' || x === 'nonzero';

// Neither operation takes arguments. Do not retain any (they can contain app
// objects, callbacks or cyclic data).
function save(frame, { op }) {
  if (frame.clips.length >= 64) return frame.reject('stack');
  frame.clips.push(frame.clipped);
  return [op];
}

function restore(frame, { op }) {
  if (!frame.clips.length) return;
  frame.clipped = frame.clips.pop();
  return [op];
}

function pathSegment(frame, { op, args }) {
  const count = pathArgumentCounts[op];
  // `counterclockwise` can follow the numbers.
  const hasFlag = op === 'arc' || op === 'ellipse';
  if (hasFlag && args.length === count + 1 && args[count] === undefined) args.pop();
  const numbers = args.slice(0, count);
  // The context ignores a call with a value that is not finite.
  if (count && args.length >= count && numbers.every(x => typeof x === 'number') &&
      numbers.some(x => !Number.isFinite(x))) return;
  const complete = args.length === count ||
    hasFlag && args.length === count + 1 && typeof args[count] === 'boolean';
  const negativeRadius = hasFlag && args[2] < 0 || op === 'ellipse' && args[3] < 0 || op === 'arcTo' && args[4] < 0;
  if (!complete || !numbers.every(isNumber) || negativeRadius) return frame.reject('path');
  if (op === 'beginPath') frame.path = frame.lostPath = false;
  else frame.path = true;
  return [op, ...args];
}

function explicitPath(frame, op, path, rule) {
  if (!path || path.failure || path.commands.length + frame.commands.length + 2 > 4096) {
    return frame.reject('external-path');
  }
  frame.append(['path2D']);
  for (const segment of path.commands) frame.append(segment);
  if (op === 'clip') frame.clipped = true;
  else frame.painted ||= path.path;
  return [op + 'Path', ...rule];
}

function currentOrExplicitPath(frame, { op, args }) {
  const rule = args.length === 2 && op !== 'stroke' && isFillRule(args[1]) ? [args[1]] : [];
  if ((args.length === 1 || rule.length) && pathLists.has(args[0])) {
    return explicitPath(frame, op, pathLists.get(args[0]), rule);
  }
  const onlyRule = op !== 'stroke' && args.length === 1 && isFillRule(args[0]);
  if (frame.lostPath || args.length && !onlyRule) return frame.reject('path-dependency');
  if (op === 'clip') frame.clipped = true;
  else frame.painted ||= frame.path;
  return [op, ...args];
}

function erasesSurface(frame, args, { state, canvas }) {
  return !frame.clipped && args[0] === 0 && args[1] === 0 && args[2] === canvas.width && args[3] === canvas.height &&
    identity.every((v, i) => state.matrix[i] === v);
}

function rectangle(frame, { op, args, internal }) {
  if (args.length !== 4 || !args.every(isNumber)) return frame.reject('rectangle');
  if (op !== 'clearRect') frame.painted = true;
  else if (erasesSurface(frame, args, internal)) return frame.restart(internal);
  return [op, ...args];
}

function text(frame, { op, args }) {
  if (args.length === 4 && args[3] === undefined) args.pop();
  if (typeof args[0] === 'number' && isNumber(args[0])) args[0] = String(args[0]);
  if (typeof args[0] !== 'string' || args[0].length > 1024 || args.length < 3 ||
      args.length > 4 || !args.slice(1).every(isNumber)) return frame.reject('text');
  frame.characters += args[0].length;
  frame.painted = true;
  return [op, ...args];
}

const each = (names, record) => names.map(name => [name, record]);
export const operations = new Map([
  ['drawImage', (frame, { args }) => frame.copyImage(args)],
  ['putImageData', frame => frame.reject('pixel-dependency')],
  ...each(transforms, (frame, { state }) => frame.set('matrix', state.matrix)),
  ['setLineDash', (frame, { state }) => frame.set('lineDash', state.lineDash)],
  ['save', save],
  ['restore', restore],
  ...each(Object.keys(pathArgumentCounts), pathSegment),
  ...each(['clip', 'stroke', 'fill'], currentOrExplicitPath),
  ...each(['clearRect', 'fillRect', 'strokeRect'], rectangle),
  ...each(['fillText', 'strokeText'], text),
]);
