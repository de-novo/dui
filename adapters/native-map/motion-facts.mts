// Bindings of the motion converter, which is crates/dui-native-map/src/motion. A motion fact
// and its kinds are described in motion/native/mod.rs.
import { call, checkedProject } from "./rust.mts";
import { inputWrites } from "./style-facts.mts";

type Data = Record<string, any>;

/** What the documentation or the model does not decide. The converter reports it as the
 * reason why a motion input stays unresolved. */
export class MotionGap extends Error {}

function answered({ gap, value }: Data) {
  if (gap !== undefined) throw new MotionGap(gap);
  return value;
}
const part = (name: string, ...given: unknown[]) =>
  answered(checkedProject("motion_part", null, name, ...given));

export function motion(action: string | Data, value?: unknown) {
  const { Ok: found, Err: gap } = call({ motion: action, value });
  return answered({ value: found, gap });
}
export const motionTable = (platform: string) => motion("table", { platform });
export const ruleOf = (platform: string, group: string, name: string) =>
  motion("rule", { platform, group, name }) ?? undefined;
export const complexOf = (value: unknown, scale = 1) =>
  motion({ prepare: "complex" }, { value, scale });
export const approximated = (value: unknown, near: number) =>
  motion("approximate", { value, near });

export const curveOf = (platform: string, value: unknown) => part("curveOf", platform, value);
export const timingOf = (platform: string, spec: unknown) => part("timingOf", platform, spec);
export const scrolled = (fact: Data) => part("scrolled", fact);
export const scrollToMotion = (fact: Data, timing?: unknown) =>
  part("scrollToMotion", fact, timing);
export const bodyPlaces = (fact: Data, steps: number) => part("bodyPlaces", fact, steps);
export const transitionLength = (fact: Data) => part("transitionLength", fact);
export const colorOf = (value: unknown) => part("colorOf", value);
export const chosen = (transitions: Data[], fromId: unknown, toId: unknown) =>
  part("chosen", transitions, fromId, toId);

/** The animations of one element and the nodes that the platform adds for them:
 * `{ animations, parts, unresolved }`. `options.convert` converts the style facts of one element,
 * `target` is its node, `direction` its writing direction, `transformOrigin` its own origin as
 * shares of its size, and `ownTransform` says that its style has a transform. */
export const nativeMotion = (facts: Data[], options: Data) =>
  checkedProject("native_motion", null, facts, options, inputWrites);
