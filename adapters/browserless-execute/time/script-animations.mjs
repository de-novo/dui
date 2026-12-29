// Script animations on the virtual clock, recorded as data for the sampler.
import { isDocument } from '../host/node-type.mts';
import Element from 'jsdom/lib/generated/idl/Element.js';
import { keyframesOf, keyframesRule, timingOf } from '../script-effects.mjs';
import { nameInterface } from '../host/platform-names.mjs';
import { window } from '../host/sandbox.mjs';
import { capturingReadTime } from '../layout/past-reads.mts';
import { installComputedOpacity, recordOpacity } from './opacity.mts';
import { virtualNow } from './instant-host.mts';
import { TIME_STATE_HORIZON_MS } from './time-states.mts';
import { cancelVirtualTask, enqueueVirtualTask } from './timer-arguments.mts';

// Drive script effects on the existing virtual clock.
// Keyframes never write inline styles. The missing interpolation can affect
// application reads, so even completed effects mark this execution unverified.
const activeEffects = new Map();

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
  #start = virtualNow();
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
    if (effect.rule && target.ownerDocument === window.document) recordedEffects.set(this, { target, effect: { ...effect, startMs: virtualNow() } });
    // An endless effect never finishes, so nothing waits for it.
    if (Number.isFinite(duration)) this.#task = enqueueVirtualTask(() => this.#complete(false), { delay: duration, kind: effectTask });
  }
  get playState() { return this.#state; }
  get playbackRate() { return 1; }
  get currentTime() {
    if (this.#state === 'idle') return null;
    return this.#state === 'finished' ? this.#end : virtualNow() - this.#start;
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
    if (recorded) recorded.effect = { ...recorded.effect, startMs: virtualNow() - this.#end };
    this.#complete(false);
  }
  cancel() {
    if (this.#state !== 'idle') this.#complete(true);
  }
}
/** Gives the elements of one window `animate` and `getAnimations`. */
export function installScriptAnimations(target = window) {
  nameInterface(ScriptAnimation, 'Animation');
  installComputedOpacity(target, activeEffects, maxScriptAnimations);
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
      recordOpacity(animation, frames, effect);
      return animation;
    },
  });
  for (const prototype of [target.Element.prototype, target.Document.prototype]) {
    Object.defineProperty(prototype, 'getAnimations', {
      configurable: true, writable: true,
      value: function getAnimations(options) {
        const result = [];
        for (const [animation, target] of activeEffects) {
          if (target === this || ((isDocument(this) || options?.subtree) && this.contains(target))) {
            result.push(animation);
          }
        }
        return result;
      },
    });
  }
}
