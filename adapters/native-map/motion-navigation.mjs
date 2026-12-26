// Android resource plans. Only callbacks attach the source, animate a
// property or convert a view animation with the original layout context.
import { gap, isRecord, motion } from "./motion-table.mjs";

function style({ attribute, popup, popupAnimationStyle, isDropDown, aboveAnchor, windowAnimationStyle, styles, resources }) {
  return { attribute, popup, popupAnimationStyle, isDropDown, aboveAnchor, windowAnimationStyle, styles, resources };
}

export function navigationMotion(fact, { effect, animate }) {
  const { screen, window, screenCornerRadius } = fact;
  const plan = motion({ assemble: "navigation" }, { ...style(fact), screen, window, screenCornerRadius });
  if (!plan) return [];
  const trigger = { kind: "presence", phase: plan.phase };
  if (plan.animations) return plan.animations.flatMap((step) => animate({ ...fact, motion: "animate", ...step })).map((animation) => ({ ...animation, trigger }));
  const movements = effect({ ...fact, motion: "effect", ...plan.effect, trigger, size: isRecord(fact.size) ? fact.size : undefined });
  if (plan.error) gap(plan.error);
  return plan.around.tracks.length ? [...movements, { trigger, ...plan.around }] : movements;
}

export function backdropMotion(fact) {
  const { windows, optionsColor, colorBackground, translucent, wallpaper } = fact;
  return motion({ assemble: "backdrop" }, { ...style(fact), windows: windows?.map(style), optionsColor, colorBackground, translucent, wallpaper });
}

export function windowMoveMotion({ platform, from, windowNoMoveAnimation, theme, pinned, before, after }, { effect }) {
  const moved = motion({ assemble: "move" }, { windowNoMoveAnimation, theme, pinned, before, after });
  return moved ? effect({ platform, from, motion: "effect", type: "translate", arguments: moved, unit: "dp", trigger: { kind: "change" } }) : [];
}
