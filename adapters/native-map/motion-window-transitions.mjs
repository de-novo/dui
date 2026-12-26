// Android transition assembly (source model §9). Rust schedules the entire
// scene. Associate the resulting operations with the original source handles.
import { motion } from "./motion-table.mjs";

function viewFacts({ box, id, itemId, transitionGroup, transitionName, outline, background, visible, shared, children, alpha, classes, class: type, differs, phase, path }) {
  return { box, id, itemId, transitionGroup, transitionName, outline, background: !!background, visible, shared: !!shared,
    children: children?.map(viewFacts), alpha, classes, class: type, differs, phase, path };
}

function observations(fact) {
  const { attribute, theme, items, transitions, window, root, direction, density, refreshRate, views, part, node, waitsMs, matched, view, differs } = fact;
  return { attribute, theme, items, transitions, window, root, direction, density, refreshRate, views: views?.map(viewFacts), part, node,
    waitsMs: waitsMs == null ? undefined : true, matched: matched == null ? undefined : true, view: view && viewFacts(view), differs,
    ...("epicenter" in fact ? { epicenter: fact.epicenter ?? null } : {}) };
}

export const transitionLength = (fact) => Number(motion({ assemble: "length" }, observations(fact)));

function play(fact, { animate, shared }, plan) {
  const { platform, from } = fact;
  return plan.flatMap(({ phase, wait, shared: given, ...step }) => {
    if (given) return shared({ platform, from, motion: "shared", type: "move", arguments: given, matched: fact.matched });
    const trigger = { kind: "presence", phase };
    if (step.tracks) return [{ trigger, ...step }];
    if (wait) step.spec.arguments.startOffset += fact.waitsMs;
    return animate({ platform, from, motion: "animate", ...step }).map((animation) => ({
      ...animation, trigger, timing: { ...animation.timing, fill: "both" },
    }));
  });
}

export function windowTransitionMotion(fact, callbacks) {
  const assemble = String(fact.attribute).includes("SharedElement") ? "shared" : "window";
  return play(fact, callbacks, motion({ assemble }, observations(fact)));
}

export function popupTransitionMotion(fact, callbacks) {
  const { popupStyle, size, elevation } = fact;
  return play(fact, callbacks, motion({ assemble: "popup" }, { ...observations(fact), popupStyle, size, elevation }));
}

export function sceneMotion(fact, callbacks) {
  const { first, manager, managers, fromScene, toScene, before, after, gone } = fact;
  return play(fact, callbacks, motion({ assemble: "scene" }, {
    ...observations(fact), first, manager, managers, fromScene, toScene, before: before?.map(viewFacts), after: after?.map(viewFacts), gone,
  }));
}
