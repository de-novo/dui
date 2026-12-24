// The keyframes and timing of `Element.animate()` as data (Web Animations 1 §5.3 and §6.5).
// The effect runs in dui's own sampler, not here: the values go through the cascade as the
// blocks of a `@keyframes` rule, which has the same place in it.

const FIELDS = ['offset', 'easing', 'composite'];
const COMPOSITES = ['auto', 'replace', 'add', 'accumulate'];
/** Two keyframes at one offset are a jump. A style sheet would merge them. */
const JUMP = 1e-9;

const asList = (value) => (Array.isArray(value) ? value : [value]);
const isIterable = (value) => typeof value[Symbol.iterator] === 'function';

/** The CSS property of a member of a keyframe object (§6.5.1). */
function cssProperty(name) {
  if (name.startsWith('--')) return name;
  if (name === 'cssFloat') return 'float';
  if (name === 'cssOffset') return 'offset';
  // Names with a hyphen are not IDL attributes, so they say nothing.
  return name.includes('-') ? undefined : name.replace(/[A-Z]/g, (letter) => '-' + letter.toLowerCase());
}

const valuesOf = (object) =>
  Object.keys(object).filter((name) => !FIELDS.includes(name)).flatMap((name) => {
    const property = cssProperty(name);
    return property === undefined ? [] : [[property, object[name]]];
  });

/** §5.3.4: the first and last keyframe stand at the ends, the others at equal distances. */
function computeOffsets(frames) {
  if (!frames.length) return frames;
  const offsets = frames.map(({ offset }) => offset);
  offsets[offsets.length - 1] ??= 1;
  if (offsets.length > 1) offsets[0] ??= 0;
  let last = 0;
  offsets.forEach((offset, index) => {
    if (offset === undefined) return;
    for (let gap = last + 1; gap < index; gap++) offsets[gap] = offsets[last] + ((offset - offsets[last]) * (gap - last)) / (index - last);
    last = index;
  });
  return frames.map((frame, index) => ({ ...frame, offset: offsets[index] }));
}

function listedFrames(list) {
  return [...list].map((entry) => {
    const { offset, easing, composite } = entry ?? {};
    return { offset: offset ?? undefined, easing, composite, values: valuesOf(entry ?? {}) };
  });
}

/** One list of values for each property. */
function indexedFrames(object) {
  const merged = new Map();
  for (const [property, list] of valuesOf(object)) {
    for (const { offset, value } of computeOffsets(asList(list).map((value) => ({ value })))) {
      if (!merged.has(offset)) merged.set(offset, { offset, values: [] });
      merged.get(offset).values.push([property, value]);
    }
  }
  const frames = [...merged.values()].sort((a, b) => a.offset - b.offset);
  const given = object.offset == null ? [] : asList(object.offset);
  const repeated = (list, index) => (list.length ? list[index % list.length] : undefined);
  const [easings, composites] = [object.easing, object.composite].map((value) => (value == null ? [] : asList(value)));
  return frames.map((frame, index) => ({
    ...frame,
    offset: index < given.length ? given[index] ?? undefined : frame.offset,
    easing: repeated(easings, index),
    composite: repeated(composites, index),
  }));
}

function checked(frames, fail) {
  let last = 0;
  for (const frame of frames) {
    if (frame.offset !== undefined) {
      frame.offset = Number(frame.offset);
      if (!(frame.offset >= last && frame.offset <= 1)) fail('Keyframe offsets must ascend from 0 to 1');
      last = frame.offset;
    }
    if (frame.composite !== undefined && !COMPOSITES.includes(frame.composite)) fail('Invalid composite operation');
  }
  return frames;
}

/** The keyframes an application gives to `animate()`, each with its offset. `fail` throws
 * the `TypeError` of the page. */
export function keyframesOf(input, fail) {
  if (input == null) return [];
  if (typeof input !== 'object') fail('Keyframes must be an object');
  const frames = isIterable(input) ? listedFrames(input) : indexedFrames(input);
  return computeOffsets(checked(frames, fail));
}

// A value that would end its declaration is not a value of any property.
const isValue = (text) => !/[{}]/.test(text) && (!text.includes(';') || /url\(|["']/.test(text));

/** The frames as a `@keyframes` rule with the name `name`. */
export function keyframesRule(name, frames) {
  const offsets = frames.map(({ offset }) => offset);
  // Of equal offsets, those before the end move towards the start of the jump.
  for (let index = offsets.length - 2; index >= 0; index--) if (offsets[index] >= offsets[index + 1]) offsets[index] = Math.max(0, offsets[index + 1] - JUMP);
  const blocks = frames.map(({ easing = 'linear', composite, values }, index) => {
    const declarations = values.map(([property, value]) => [property, String(value).trim()]).filter(([, text]) => text && isValue(text));
    declarations.push(['animation-timing-function', String(easing)]);
    if (composite && composite !== 'auto') declarations.push(['animation-composition', composite]);
    const percent = Number((offsets[index] * 100).toFixed(9));
    return `${percent}%{${declarations.map(([property, text]) => `${property}:${text}`).join(';')}}`;
  });
  return `@keyframes ${name}{${blocks.join('')}}`;
}

const DIRECTIONS = ['normal', 'reverse', 'alternate', 'alternate-reverse'];

/** The timing of an effect with the names of the model's `timing`, all but the curve, which
 * stays CSS text. */
export function timingOf(options, fail) {
  const { delay = 0, endDelay = 0, duration = 'auto', iterations = 1, iterationStart = 0, direction = 'normal', fill = 'auto', easing = 'linear', composite = 'replace' } = options;
  if (!DIRECTIONS.includes(direction)) fail('Invalid playback direction');
  if (!COMPOSITES.includes(composite) || composite === 'auto') fail('Invalid composite operation');
  return {
    easing: String(easing),
    composition: composite,
    timing: {
      delayMs: Number(delay),
      endDelayMs: Number(endDelay),
      durationMs: duration === 'auto' ? 0 : Number(duration),
      iterations: Number(iterations) === Infinity ? 'infinite' : Number(iterations),
      iterationStart: Number(iterationStart),
      direction: direction.replace(/-(\w)/g, (_, letter) => letter.toUpperCase()),
      fill: fill === 'auto' ? 'none' : fill,
    },
  };
}
