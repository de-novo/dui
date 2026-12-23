// What a look can show of a control: `slot icon`, `number value`, `state checked`,
// `variant outlined`, `size small`. A fact of a control without a place in its look reaches
// the model but changes no picture, so it is not converted.

const STATES_OF_REPEATS = { first: [], last: [], odd: [], current: ["number index"], filled: ["number value"] };
// Outside a repetition the control itself is one of several, and its numbers say which one.
const OWN_PLACE = ["number index", "number count"];
// Conditions that compare a repetition with a number of the control.
const COMPARED = ["below", "at", "current", "before", "after"];

function ofCondition(condition, repeated = true) {
  const [field, names] = condition.replace(/^!/, "").split(/:(.*)/);
  if (names === undefined && !repeated && (field === "first" || field === "last")) return OWN_PLACE;
  if (names === undefined) return STATES_OF_REPEATS[field] ?? [`state ${field}`];
  if (COMPARED.includes(field)) return [`number ${names}`];
  if (field === "has") return [`number ${names}`];
  if (field === "more") return [`slot ${names.split("=")[0]}`];
  if (field === "is") return [`number ${names.split("=")[0]}`];
  if (field === "odd") return [`slot ${names}`];
  if (field === "above") return ["number value", ...(Number.isNaN(Number(names)) ? [`number ${names}`] : [])];
  if (field === "less") return names.split("=").map((name) => `number ${name}`);
  if (field === "reaches") return numberPlaces(names.split("=")[0]);
  if (field === "column") return [`number ${names.split("/")[0]}`];
  return names.split("|").map((name) => `${field} ${name}`);
}

// The numbers of the control that a computed number of a look comes from.
const NUMBERS = { rest: ["value"], span: ["start"], secondaryShare: ["secondary"], level: ["value"], units: ["minimum", "maximum"] };
const numberPlaces = (name) => (NUMBERS[name] ?? [name]).map((one) => `number ${one}`);
// A number of the control inside a length, wherever a style, an arc or a use has one.
function* numbersIn(value) {
  if (!value || typeof value !== "object") return;
  if (typeof value.times === "string") yield* numberPlaces(value.times);
  for (const inner of Object.values(value)) yield* numbersIn(inner);
}

function* ofPart(part, outer = false) {
  const repeated = outer || part.repeat !== undefined;
  for (const condition of [...(part.only ?? []), ...(part.when ?? []).flatMap((when) => when.if)]) yield* ofCondition(condition, repeated);
  if (part.slot) yield `slot ${part.slot}`;
  if (typeof part.repeat === "string") yield* part.repeat.startsWith("slot:") ? [`slot ${part.repeat.slice(5)}`] : numberPlaces(part.repeat);
  for (const slot of Object.values(part.use?.slots ?? {})) yield `slot ${slot}`;
  for (const state of part.use?.inherit ?? []) yield `state ${state}`;
  for (const number of part.use?.shared ?? []) yield `number ${number}`;
  yield* numbersIn([part.style, part.arc, part.morph, part.use?.numbers, (part.when ?? []).map((when) => when.style)]);
  for (const inner of part.parts ?? []) yield* ofPart(inner, repeated);
}

/** Every fact the description of one control in a look table gives a place. */
export function placesOf(control) {
  const places = new Set(ofPart(control.root));
  for (const name of control.plain ?? []) places.add(`variant ${name}`).add(`size ${name}`);
  // A range decides where its value lies.
  if (places.has("number value")) places.add("number minimum").add("number maximum");
  for (const { if: conditions = [] } of control.open ?? []) conditions.flatMap((one) => ofCondition(one)).forEach((place) => places.add(place));
  return places;
}
