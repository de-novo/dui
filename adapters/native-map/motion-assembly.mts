// Rust resolves the scene and resource plans. Keep live callbacks, node identities,
// source handles and JavaScript primitive conversions at the Node boundary.
import { gap, isRecord, motion, prepare } from "./motion-table.mts";
type Data = Record<string, any>;
type Handler = (fact: Data, options?: Data) => Data[];
type Callbacks = Record<string, Handler>;

function style({
  attribute,
  popup,
  popupAnimationStyle,
  isDropDown,
  aboveAnchor,
  windowAnimationStyle,
  styles,
  resources,
}: Data): Data {
  return {
    attribute,
    popup,
    popupAnimationStyle,
    isDropDown,
    aboveAnchor,
    windowAnimationStyle,
    styles,
    resources,
  };
}

export function navigationMotion(fact: Data, { effect, animate }: Callbacks) {
  const { screen, window, screenCornerRadius } = fact;
  const plan = motion(
    { assemble: "navigation" },
    { ...style(fact), screen, window, screenCornerRadius },
  );
  if (!plan) return [];
  const { trigger } = plan;
  if (plan.animations)
    return plan.animations
      .flatMap((step: Data) => animate({ ...fact, motion: "animate", ...step }))
      .map((animation: Data) => ({ ...animation, trigger }));
  const movements = effect({
    ...fact,
    motion: "effect",
    ...plan.effect,
    trigger,
    size: isRecord(fact.size) ? fact.size : undefined,
  });
  if (plan.error) gap(plan.error);
  return plan.around ? [...movements, { trigger, ...plan.around }] : movements;
}

export function backdropMotion(fact: Data) {
  const { windows, optionsColor, colorBackground, translucent, wallpaper } = fact;
  return motion(
    { assemble: "backdrop" },
    {
      ...style(fact),
      windows: windows?.map(style),
      optionsColor,
      colorBackground,
      translucent,
      wallpaper,
    },
  );
}

export function windowMoveMotion(
  { platform, from, windowNoMoveAnimation, theme, pinned, before, after }: Data,
  { effect }: Callbacks,
) {
  const moved = motion(
    { assemble: "move" },
    { windowNoMoveAnimation, theme, pinned, before, after },
  );
  return moved ? effect({ platform, from, ...moved }) : [];
}

function viewFacts({
  box,
  id,
  itemId,
  transitionGroup,
  transitionName,
  outline,
  background,
  visible,
  shared,
  children,
  alpha,
  classes,
  class: type,
  differs,
  phase,
  path,
}: Data): Data {
  return {
    box,
    id,
    itemId,
    transitionGroup,
    transitionName,
    outline,
    background: !!background,
    visible,
    shared: !!shared,
    children: children?.map(viewFacts),
    alpha,
    classes,
    class: type,
    differs,
    phase,
    path,
  };
}

function observations(fact: Data) {
  const {
    attribute,
    theme,
    items,
    transitions,
    window,
    root,
    direction,
    density,
    refreshRate,
    views,
    part,
    node,
    waitsMs,
    matched,
    view,
    differs,
  } = fact;
  return {
    attribute,
    theme,
    items,
    transitions,
    window,
    root,
    direction,
    density,
    refreshRate,
    views: views?.map(viewFacts),
    part,
    node,
    waitsMs: waitsMs == null ? undefined : Number.isFinite(waitsMs) ? waitsMs : true,
    matched: matched == null ? undefined : true,
    view: view && viewFacts(view),
    differs,
    ...("epicenter" in fact ? { epicenter: fact.epicenter ?? null } : {}),
  };
}

export const transitionLength = (fact: Data) =>
  Number(motion({ assemble: "length" }, observations(fact)));

function play(fact: Data, { animate, shared }: Callbacks, plan: Data[]) {
  const { platform, from } = fact;
  return plan.flatMap(({ phase, wait, shared: given, ...step }) => {
    if (given)
      return shared({
        platform,
        from,
        motion: "shared",
        type: "move",
        arguments: given,
        matched: fact.matched,
      });
    const trigger = { kind: "presence", phase };
    if (step.tracks) return [{ trigger, ...step }];
    if (wait) step.spec.arguments.startOffset += fact.waitsMs;
    return animate({ platform, from, motion: "animate", ...step }).map((animation: Data) => ({
      ...animation,
      trigger,
      timing: { ...animation.timing, fill: "both" },
    }));
  });
}

export function windowTransitionMotion(fact: Data, callbacks: Callbacks) {
  return play(fact, callbacks, motion({ assemble: "window" }, observations(fact)));
}

export function popupTransitionMotion(fact: Data, callbacks: Callbacks) {
  const { popupStyle, size, elevation } = fact;
  return play(
    fact,
    callbacks,
    motion({ assemble: "popup" }, { ...observations(fact), popupStyle, size, elevation }),
  );
}

export function sceneMotion(fact: Data, callbacks: Callbacks) {
  const { first, manager, managers, fromScene, toScene, before, after, gone } = fact;
  return play(
    fact,
    callbacks,
    motion(
      { assemble: "scene" },
      {
        ...observations(fact),
        first,
        manager,
        managers,
        fromScene,
        toScene,
        before: before?.map(viewFacts),
        after: after?.map(viewFacts),
        gone,
      },
    ),
  );
}

export function colorOf(value: unknown) {
  if (Array.isArray(value) && value.length === 4) return value;
  return (
    prepare("color", typeof value === "string" ? value : null) ??
    gap("The color of the animator is not known", value)
  );
}

// JSON would collapse an infinite clock or a NaN endpoint to null.
const observed = (v: unknown) =>
  typeof v === "number" && !Number.isFinite(v) ? { nonFinite: String(v) } : v;
function resource({ type, arguments: given = {}, children }: Data): Data {
  const fields = Object.entries(given).map(([k, v]) => [k, observed(v)]);
  return { type, arguments: Object.fromEntries(fields), children: children?.map(resource) };
}

function base(values: Data = {}) {
  const keys = ["rotation", "scaleX", "scaleY", "translateX", "translateY"];
  return Object.fromEntries(
    keys.filter((key) => values[key] != null).map((key) => [key, Number(values[key])]),
  );
}

export function vectorMotion(fact: Data, options: Data, animate: Handler) {
  if (!Array.isArray(fact.targets) || !isRecord(fact.nodes)) gap("vectorNodes");
  const { platform, from, resources } = fact;
  const targets: Data[] = fact.targets.map(({ name, animation }: Data) => ({
    name,
    animation: resource(animation),
  }));
  const nodes = Object.fromEntries(
    targets
      .filter(({ name }) => Object.hasOwn(fact.nodes, name) && fact.nodes[name])
      .map(({ name }) => {
        const { type, values } = fact.nodes[name];
        return [name, { type, values }];
      }),
  );
  const plan = motion({ assemble: "vector" }, { platform, targets, nodes, resources });
  const ids = new Map();
  const converted = (plan as Data[]).map(({ target, key, color, call }) => {
    const node = fact.nodes[targets[target].name];
    if (!ids.has(node.id)) ids.set(node.id, ids.size);
    const times = call.spec.arguments;
    for (const k of ["duration", "repeatCount", "startOffset"])
      if (times[k]?.nonFinite) times[k] = Number(times[k].nonFinite);
    for (const k of ["from", "to"])
      if (call.values[k]?.nonFinite) call.values[k] = Number(call.values[k].nonFinite);
    const [animation] = animate({ platform, from, motion: "animate", ...call }, options);
    return { node, key, color, animation };
  });
  const items = converted.map(({ node, key, color, animation: { timing, tracks } }) => ({
    node: ids.get(node.id),
    key,
    color,
    timing,
    ...(tracks[0]?.part ? { track: tracks[0], base: base(node.values) } : {}),
  }));
  const order = motion({ assemble: "parts" }, { items, reverse: !!fact.reversed });
  return order.map(({ index, delayMs, direction, tracks, interpolation }: Data) => {
    const { node, animation } = converted[index];
    const placed: Data = {
      ...animation,
      node: node.id,
      ...(fact.trigger ? { trigger: fact.trigger } : {}),
    };
    if (tracks) placed.tracks = tracks;
    if (interpolation)
      placed.tracks = placed.tracks.map((track: Data) => ({ ...track, interpolation }));
    if (fact.reversed) placed.timing = { ...animation.timing, delayMs, direction };
    return placed;
  });
}

export function chosen(transitions: Data[], fromId: unknown, toId: unknown) {
  const keys = transitions.map(({ fromId, toId, reversible }) => ({
    fromId: String(fromId),
    toId: String(toId),
    reversible,
  }));
  const hit = motion(
    { assemble: "choose" },
    { transitions: keys, fromId: String(fromId), toId: String(toId) },
  );
  return hit ? { transition: transitions[hit.index], reversed: hit.reversed } : undefined;
}

export function selectorMotion(fact: Data, options: Data, animate: Handler) {
  if (!Array.isArray(fact.transitions)) gap("The transitions of the selector are not known");
  if (fact.fromId === undefined || fact.toId === undefined)
    gap("The items that the state of the view goes between are a fact of the change");
  const found = chosen(fact.transitions, fact.fromId, fact.toId);
  if (!found) return [];
  const { drawable } = found.transition;
  if (!isRecord(drawable) || drawable.motion !== "animatedVector")
    gap("The drawable of the transition is not an animated vector", drawable?.type);
  const runs = vectorMotion(
    {
      ...drawable,
      platform: fact.platform,
      from: fact.from,
      trigger: fact.trigger,
      reversed: found.reversed,
    },
    options,
    animate,
  );
  const { shown } = fact;
  const plan = motion(
    { assemble: "swap" },
    {
      times: runs.map(({ timing }: Data) => timing),
      shown: !!(shown?.from && shown?.to && shown?.transition),
    },
  );
  return [
    ...plan.map(({ key, ...animation }: Data) => ({
      node: shown[key],
      ...(fact.trigger ? { trigger: fact.trigger } : {}),
      ...animation,
    })),
    ...runs,
  ];
}
