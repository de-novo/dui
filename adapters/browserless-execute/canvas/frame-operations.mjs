// What a CanvasFrame records for each method of the context. A function returns the command to
// append, or nothing when the call draws nothing, was recorded another way or was rejected.
import { rules, putNumbers, putText } from '../worker-rules.mts';

const transforms = ['scale', 'rotate', 'translate', 'transform', 'setTransform', 'resetTransform'];
export { isIgnored } from '../worker-rules.mts';
const identity = [1, 0, 0, 1, 0, 0];

/** The frame of each explicit path; null for a path made from arguments, which is not recorded. */
export const pathLists = new WeakMap();

export const isNumber = x => typeof x === 'number' && !!rules.dui_canvas_number(x);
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
  let numeric = 0;
  const values = args.slice(0, 7).map((value, i) => {
    if (typeof value !== 'number') return NaN;
    numeric |= 1 << i;
    return value;
  });
  putNumbers(values);
  const last = args.at(-1);
  const result = rules.dui_canvas_path(putText(op), args.length, numeric, last === undefined, typeof last === 'boolean');
  if (result === 0) return;
  if (result === 1) {
    // Keep the observable ToPrimitive calls of the radius comparisons, even
    // for a rejected path. No application object enters worker memory.
    if (op === 'arc' || op === 'ellipse') {
      if (!(args[2] < 0) && op === 'ellipse') void (args[3] < 0);
    } else if (op === 'arcTo') void (args[4] < 0);
    return frame.reject('path');
  }
  if (result === 4) args.pop();
  if (result === 2) frame.path = frame.lostPath = false;
  else frame.path = true;
  return [op, ...args];
}

function explicitPath(frame, op, path, rule) {
  if (!rules.dui_canvas_external(!!path && !path.failure, path?.commands.length ?? 0, frame.commands.length)) {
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
  putNumbers(args.slice(0, 4).map(coordinate));
  if (!rules.dui_canvas_rectangle(args.length)) return frame.reject('rectangle');
  if (op !== 'clearRect') frame.painted = true;
  else if (erasesSurface(frame, args, internal)) return frame.restart(internal);
  return [op, ...args];
}

const coordinate = value => typeof value === 'number' ? value : NaN;

function text(frame, { op, args }) {

  if (typeof args[0] === 'number' && isNumber(args[0])) args[0] = String(args[0]);
  putNumbers(args.slice(1, 4).map(coordinate));
  if (typeof args[0] !== 'string' || !rules.dui_canvas_text(args[0].length, args.length, args[3] === undefined)) {
    return frame.reject('text');
  }
  if (args.length === 4 && args[3] === undefined) args.pop();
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
  ...each(['beginPath', 'closePath', 'moveTo', 'lineTo', 'rect', 'arc', 'arcTo', 'ellipse', 'bezierCurveTo', 'quadraticCurveTo'], pathSegment),
  ...each(['clip', 'stroke', 'fill'], currentOrExplicitPath),
  ...each(['clearRect', 'fillRect', 'strokeRect'], rectangle),
  ...each(['fillText', 'strokeText'], text),
]);
