// Pictures that follow a level from nothing to full, which an endless progress bar runs through
// again and again: turned, or cut so that only a part of them shows (source model §9).
import { rotateTracks } from "./motion-transitions.mjs";
import { argumentsOf, gap, isNode, numberOf, own, ruleOf } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

const percent = (share) => ({ value: share * 100, unit: "percent" });

/** The share of the hidden part that lies at the left or the top, by the words of a gravity.
 * Without a word for the direction the picture keeps to the middle. */
function hiddenBefore(rule, gravity, orientation, rtl) {
  const sides = own(rule.sides, orientation) ?? gap("How the picture follows its level is not known", orientation);
  const word = String(gravity).split("|").find((name) => own(sides, name) !== undefined);
  const share = own(sides, word) ?? 0.5;
  return rtl && (word === "start" || word === "end") ? 1 - share : share;
}

function cutTracks(rule, values, rtl) {
  const orientation = values.clipOrientation;
  const before = hiddenBefore(rule, values.gravity, orientation, rtl);
  const at = (level) => {
    const [first, last] = [before, 1 - before].map((share) => percent(share * (1 - level)));
    const none = percent(0);
    const inset = orientation === "vertical" ? { top: first, right: none, bottom: last, left: none } : { top: none, right: last, bottom: none, left: first };
    return { offset: level, value: { kind: "clipShape", clips: [{ shape: { inset } }] } };
  };
  return [{ property: "clipShape", keyframes: [at(0), at(1)] }];
}

function turnTracks(platform, values, origin) {
  const [from, to, x, y] = ["fromDegrees", "toDegrees", "pivotX", "pivotY"].map((name) => numberOf(platform, values[name], name));
  return rotateTracks(platform, [{ offset: 0, value: from }, { offset: 1, value: to }], [x, y], origin);
}

/** The endless animation of the node that draws `picture`, a drawable that follows its level. */
export function levelMotion(platform, rule, given, { picture, filled, origin, rtl }) {
  const values = argumentsOf(rule, given);
  if (!isNode(picture)) gap("The picture that shows the progress is not known");
  const follows = ruleOf(platform, "levels", picture.type) ?? gap("How the picture follows its level is not known", picture.type);
  const drawn = argumentsOf(follows, picture.arguments);
  const repeatMode = own(rule.repeats, String(values[rule.behavior])) ?? gap("A motion value is not known", rule.behavior);
  const { timing } = timingOf(platform, filled(rule.level, { ...values, repeatMode }));
  return { timing, tracks: follows.sides ? cutTracks(follows, drawn, rtl) : turnTracks(platform, drawn, origin) };
}
