// Widgets that build a control into themselves, such as a list row with a switch at its end:
// `composes` of rules/input/content.v1.json. The arguments of that control move onto it.
import { composedRule } from "./content-rules.mjs";

const pick = (given, wanted) => Object.fromEntries(Object.entries(given).filter(([name]) => wanted(name)));

// The side of the row that the application asks for, else the one that the class prefers.
const isTurned = ({ side }, given) => side !== undefined && String(given[side.argument]).split(".").at(-1) === side.turns;

/** The arguments of a widget with the control it builds in the place of `into`. `takes` move
 * to that control, `shares` stay on the widget as well, and with `keeps` everything else moves.
 * `with` is what the widget itself says to that control, and `declares` the size it gives it.
 * The content of `beside` goes to the other side. `facts` are the style facts of that control. */
export function composedArguments({ platform, type, arguments: given = {} }, facts = []) {
  const rule = composedRule(platform, type);
  if (!rule) return given;
  const { part, with: usual, declares, takes = [], shares = [], keeps, side, beside } = rule;
  const moves = (name) => (keeps ? !keeps.includes(name) : takes.includes(name));
  const places = isTurned(rule, given) ? [...rule.into].reverse() : rule.into;
  const own = pick(given, (name) => !moves(name) && name !== side?.argument && name !== beside);
  const moved = pick(given, (name) => moves(name) || shares.includes(name));
  const other = given[beside] === undefined ? {} : { [places[1]]: given[beside] };
  return { ...own, ...other, [places[0]]: { type: part, arguments: { ...usual, ...moved }, ...(declares && { declares }), ...(facts.length && { facts }) } };
}
