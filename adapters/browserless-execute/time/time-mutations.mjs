// Elements that a virtual callback changed or inserted, so their values are time-dependent.
import { nodeTypeOf } from '../host/node-type.mts';
import { window } from '../host/sandbox.mjs';
import { noteStyleInputChange } from './clock.mjs';
import { runningTimeDependentCallback, runningTimerCallback } from './virtual-tasks.mjs';

// Time-dependent DOM state: elements that a callback pending at settle (see
// SETTLE_QUIET_MS) mutates or inserts (with the inserted subtrees) are recorded, so their values
// are reported as time-dependent instead of as a fact about the screen. Every timer or
// animation-frame mutation is also recorded: when the document never goes quiet, the executor
// cannot prove that such a value is independent of the drain bound.
export const timeMutatedElements = new WeakSet();
export const timeInsertedNodes = new WeakSet();
export const timerMutatedElements = new WeakSet();
export const timerInsertedNodes = new WeakSet();
function attributeMutationRecord(record, mutated, inserted) {
  if (record.type === 'childList') {
    for (const added of record.addedNodes) {
      if (nodeTypeOf(added) === 1) inserted.add(added);
      else if (added.parentElement) mutated.add(added.parentElement);
    }
    for (const removed of record.removedNodes) {
      if (nodeTypeOf(removed) !== 1 && nodeTypeOf(record.target) === 1) mutated.add(record.target);
    }
  } else if (record.type === 'characterData') {
    if (record.target.parentElement) mutated.add(record.target.parentElement);
  } else if (nodeTypeOf(record.target) === 1) {
    mutated.add(record.target);
  }
}
export function attributeTimeMutations(records) {
  if (records.length) noteStyleInputChange();
  if (runningTimerCallback === null) return;
  for (const record of records) {
    attributeMutationRecord(record, timerMutatedElements, timerInsertedNodes);
    if (runningTimeDependentCallback) attributeMutationRecord(record, timeMutatedElements, timeInsertedNodes);
  }
}
// Observed only while a timer callback and its microtask run, so boot work pays nothing.
export let timeObserver;
export function installTimeObserver() {
  timeObserver = new window.MutationObserver(attributeTimeMutations);
}

export const timeObserverOptions = { childList: true, subtree: true, attributes: true, characterData: true };
