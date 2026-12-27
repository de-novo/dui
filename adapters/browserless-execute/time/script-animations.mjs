// Script animations on the virtual clock, recorded as data for the sampler.
import Element from 'jsdom/lib/generated/idl/Element.js';
import { keyframesOf, keyframesRule, timingOf } from '../script-effects.mjs';
import { nameInterface } from '../host/platform-names.mjs';
import { window } from '../host/sandbox.mjs';
import { capturingReadTime } from '../layout/reads.mjs';
import { opacityTrack } from './opacity.mts';
import { virtualNow } from './clock.mjs';
import { TIME_STATE_HORIZON_MS } from './time-states.mjs';
import { cancelVirtualTask, enqueueVirtualTask } from './virtual-tasks.mjs';

// Drive script effects on the existing virtual clock.
// Keyframes never write inline styles. The missing interpolation can affect
// application reads, so even completed effects mark this execution unverified.
const activeEffects = new Map();
const opacityTracks = new WeakMap();

// Keep the computed declaration live without changing the authored style or
// feeding a sampled value back into the model's independent animation track.
function animatedOpacity(node) {
  if (!activeEffects.size || activeEffects.size > maxScriptAnimations) return undefined;
  let sample;
  for (const [animation, target] of activeEffects) {
    if (target !== node) continue;
    const track = opacityTracks.get(animation);
    if (!track || sample !== undefined) return undefined;
    sample = track(animation.currentTime);
  }
  if (sample === undefined || !node.isConnected || node.getRootNode() !== node.ownerDocument ||
      node.style?.getPropertyPriority('opacity') || node.style?.getPropertyPriority('all')) return undefined;
  // Computed style omits cascade priority. Do not cover an author !important
  // declaration or guess at rules we cannot inspect.
  let remaining = 512;
  for (const sheet of node.ownerDocument.styleSheets) {
    if (--remaining < 0) return undefined;
    try {
      for (const rule of sheet.cssRules) {
        if (--remaining < 0 || rule.cssRules || rule.styleSheet || rule.style?.getPropertyPriority('opacity') ||
            rule.style?.getPropertyPriority('all')) return undefined;
      }
    } catch { return undefined; }
  }
  return sample;
}

function installComputedOpacity(target) {
  const read = target.getComputedStyle;
  const get = target.CSSStyleDeclaration.prototype.getPropertyValue;
  target.getComputedStyle = function getComputedStyle(node, pseudo = undefined) {
    const style = read.call(this, node, pseudo);
    if (pseudo || !node?.ownerDocument) return style;
    Object.defineProperties(style, {
      opacity: {
        configurable: true,
        get() { return animatedOpacity(node) ?? get.call(this, 'opacity'); },
        set(value) { this.setProperty('opacity', value); },
      },
      getPropertyValue: {
        configurable: true, writable: true,
        value(name) {
          if (this === style && typeof name === 'string' && name.toLowerCase() === 'opacity') {
            return animatedOpacity(node) ?? get.call(this, name);
          }
          return get.call(this, name);
        },
      },
    });
    return style;
  };
}
export let scriptAnimationCount = 0;
const effectTask = 'script-animation';
const effectToken = Symbol();
// Every effect that was not cancelled, as data for the sampler, with its target.
const recordedEffects = new Map();
export const scriptEffects = () => [...recordedEffects.values()].map(({ effect }) => effect);
// The effects of one element, for the tree that names their target.
export function scriptEffectNames(node) {
  if (!recordedEffects.size || capturingReadTime) return undefined;
  const own = [...recordedEffects.values()].filter(({ target }) => target === node);
  return own.length ? own.map(({ effect }) => effect.name) : undefined;
}
// How many animations a page may start until it is at rest. One that starts them without end stops here.
const maxScriptAnimations = 512;
let startedBefore = 0;
/** A page that stays open starts its animations again with every update that it applies. */
export function allowAnimationsAgain() {
  startedBefore = scriptAnimationCount;
}
class ScriptAnimation extends window.EventTarget {
  #task;
  #state = 'running';
  #completion;
  #start = virtualNow;
  #end;
  #retain;
  constructor(token, target, duration, id, retain, effect) {
    super();
    if (token !== effectToken) throw new window.TypeError('Illegal constructor');
    this.id = id;
    this.onfinish = null;
    this.oncancel = null;
    this.#end = duration;
    this.#retain = retain;
    activeEffects.set(this, target);
    // An effect without keyframes runs, but changes nothing.
    // The report names the elements of the document, not those of a frame.
    if (effect.rule && target.ownerDocument === window.document) recordedEffects.set(this, { target, effect: { ...effect, startMs: virtualNow } });
    // An endless effect never finishes, so nothing waits for it.
    if (Number.isFinite(duration)) this.#task = enqueueVirtualTask(() => this.#complete(false), { delay: duration, kind: effectTask });
  }
  get playState() { return this.#state; }
  get playbackRate() { return 1; }
  get currentTime() {
    if (this.#state === 'idle') return null;
    return this.#state === 'finished' ? this.#end : virtualNow - this.#start;
  }
  get finished() {
    if (!this.#completion) {
      this.#completion = window.Promise.withResolvers();
      if (this.#state === 'finished') this.#completion.resolve(this);
    }
    return this.#completion.promise;
  }
  #complete(cancelled) {
    if (this.#task !== undefined) cancelVirtualTask(this.#task, [effectTask]);
    if (cancelled) recordedEffects.delete(this);
    if (cancelled || !this.#retain) activeEffects.delete(this);
    this.#state = cancelled ? 'idle' : 'finished';
    if (cancelled) {
      this.#completion?.reject(new window.DOMException('Animation cancelled', 'AbortError'));
      this.#completion = undefined;
    } else {
      this.#completion?.resolve(this);
    }
    const type = cancelled ? 'cancel' : 'finish';
    enqueueVirtualTask(() => {
      const event = new window.Event(type);
      this.dispatchEvent(event);
      if (typeof this['on' + type] === 'function') this['on' + type](event);
    }, { kind: effectTask });
  }
  finish() {
    if (this.#end === Infinity) throw new window.DOMException('An endless effect has no end', 'InvalidStateError');
    if (this.#state === 'finished') return;
    // The time jumps to the end, so from now on the effect is that of an earlier start.
    const recorded = recordedEffects.get(this);
    // An earlier time snapshot may still hold the original effect.
    if (recorded) recorded.effect = { ...recorded.effect, startMs: virtualNow - this.#end };
    this.#complete(false);
  }
  cancel() {
    if (this.#state !== 'idle') this.#complete(true);
  }
}
/** Gives the elements of one window `animate` and `getAnimations`. */
export function installScriptAnimations(target = window) {
  nameInterface(ScriptAnimation, 'Animation');
  installComputedOpacity(target);
  Object.defineProperty(target.Element.prototype, 'animate', {
    configurable: true, writable: true,
    value: function animate(keyframes, options = {}) {
      if (!Element.is(this)) throw new window.TypeError('Illegal invocation');
      const timing = typeof options === 'number' ? { duration: options } : options ?? {};
      const duration = timing.duration === 'auto' ? 0 : Number(timing.duration ?? 0);
      const iterations = Number(timing.iterations ?? 1);
      const end = Math.max(0, Number(timing.delay ?? 0) + duration * iterations + Number(timing.endDelay ?? 0));
      if (!Number.isFinite(duration) || duration < 0 || Number.isNaN(iterations) || iterations < 0) {
        throw new window.TypeError('Invalid animation duration or iteration count');
      }
      const fill = timing.fill ?? 'auto';
      if ((end !== Infinity && !(end <= TIME_STATE_HORIZON_MS)) ||
          !['none', 'auto', 'forwards', 'backwards', 'both'].includes(fill) || timing.timeline !== undefined ||
          timing.pseudoElement != null || scriptAnimationCount - startedBefore >= maxScriptAnimations) {
        throw new window.DOMException('Unsupported script animation timing or budget', 'NotSupportedError');
      }
      const fail = (message) => { throw new window.TypeError(message); };
      const name = `dui-script-${scriptAnimationCount}`;
      const frames = keyframesOf(keyframes, fail);
      const effect = { name, ...timingOf(timing, fail), rule: frames.length ? keyframesRule(name, frames) : undefined };
      scriptAnimationCount++;
      const animation = new ScriptAnimation(effectToken, this, end, String(timing.id ?? ''), fill === 'both' || fill === 'forwards', effect);
      const track = opacityTrack(frames, effect);
      if (track) opacityTracks.set(animation, track);
      return animation;
    },
  });
  for (const prototype of [target.Element.prototype, target.Document.prototype]) {
    Object.defineProperty(prototype, 'getAnimations', {
      configurable: true, writable: true,
      value: function getAnimations(options) {
        const result = [];
        for (const [animation, target] of activeEffects) {
          if (target === this || ((this.nodeType === 9 || options?.subtree) && this.contains(target))) {
            result.push(animation);
          }
        }
        return result;
      },
    });
  }
}
