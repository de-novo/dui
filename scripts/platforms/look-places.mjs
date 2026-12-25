// What a look can show of a control: `slot icon`, `number value`, `state checked`,
// `variant outlined`, `size small`. A fact of a control without a place in its look reaches
// the model but changes no picture, so it is not converted.

const STATES_OF_REPEATS = { first: [], last: [], odd: [], current: ["number index"], filled: ["number value"] };
// Outside a repetition the control itself is one of several, and its numbers say which one.
const OWN_PLACE = ["number index", "number count"];
// Conditions that compare a repetition with a number of the control.
const COMPARED = ["below", "at", "current", "before", "after"];

// Conditions that ask the item of a repetition, or the one after it.
const OF_ITEMS = ["item", "next"];

// `focused or slot:text`: one of several conditions is enough.
const ofCondition = (condition, repeated = true) => condition.split(" or ").flatMap((one) => ofOne(one, repeated));

function ofOne(condition, repeated) {
  const [field, names] = condition.replace(/^!/, "").split(/:(.*)/);
  // What the repeated item says, which is no fact of the control around it (`placesOfItems`).
  if (OF_ITEMS.includes(field)) return [];
  if (names === undefined && !repeated && (field === "first" || field === "last")) return OWN_PLACE;
  if (names === undefined) return STATES_OF_REPEATS[field] ?? [`state ${field}`];
  if (COMPARED.includes(field)) return [`number ${names}`];
  if (field === "has") return names.split("|").map((name) => `number ${name}`);
  if (field === "more") return [`slot ${names.split("=")[0]}`];
  if (field === "is") return [`number ${names.split("=")[0]}`];
  if (field === "odd") return [`slot ${names}`];
  if (field === "above") return ["number value", ...(Number.isNaN(Number(names)) ? [`number ${names}`] : [])];
  if (field === "less") return names.split("=").map((name) => `number ${name}`);
  if (field === "reaches") return numberPlaces(names.split("=")[0]);
  if (field === "column") return [`number ${names.split("/")[0]}`];
  return names.split("|").flatMap((name) => placeOf(field, name));
}

// `slot:each:mark-after` asks for one of the slots `mark-after-1`, `mark-after-2` and so on;
// inside a repetition over them the one of its own is called `each`.
function placeOf(field, name) {
  if (field !== "slot") return [`${field} ${name}`];
  if (name.startsWith("each:")) return [`slot ${name.slice(5)}-1`];
  return name === "each" ? [] : [`slot ${name}`];
}

// The numbers of the control that a computed number of a look comes from.
const NUMBERS = { rest: ["value"], span: ["start"], secondaryShare: ["secondary"], whole: ["value"], each: [], hue: [], saturation: [], brightness: [], level: ["value"], units: ["minimum", "maximum"] };
// `interval/divisions` divides one number by another, so both of them decide it.
const numberPlaces = (name) => name.split("/").flatMap((one) => NUMBERS[one] ?? [one]).map((one) => `number ${one}`);
// A number of the control inside a length, wherever a style, an arc or a use has one.
function* numbersIn(value) {
  if (!value || typeof value !== "object") return;
  if (typeof value.times === "string" && !value.times.startsWith("item:")) yield* numberPlaces(value.times);
  for (const inner of Object.values(value)) yield* numbersIn(inner);
}

// `each:mark-after` repeats over the numbers `mark-after-1`, `mark-after-2` and so on, each with
// a slot of its name.
function repeatPlaces(repeat) {
  const [kind, name] = repeat.split(":");
  if (kind === "each") return [`number ${name}-1`, `slot ${name}-1`];
  return kind === "slot" ? [`slot ${name}`] : numberPlaces(repeat);
}

function* ofPart(part, outer = false) {
  const repeated = outer || part.repeat !== undefined;
  for (const condition of [...(part.only ?? []), ...(part.when ?? []).flatMap((when) => when.if)]) yield* ofCondition(condition, repeated);
  if (part.slot) yield* placeOf("slot", part.slot);
  if (typeof part.repeat === "string") yield* repeatPlaces(part.repeat);
  for (const slot of Object.values(part.use?.slots ?? {})) yield `slot ${slot}`;
  for (const state of part.use?.inherit ?? []) yield `state ${state}`;
  for (const number of part.use?.shared ?? []) yield `number ${number}`;
  yield* numbersIn([part.style, part.arc, part.morph, part.use?.numbers, (part.when ?? []).map((when) => when.style)]);
  for (const inner of part.parts ?? []) yield* ofPart(inner, repeated);
}

// What a control hands to the controls inside it, which draw it (crates/dui-core controls/hands.rs).
function handedPlace(name) {
  const [field, value] = name.split(" if ")[0].split(":");
  if (field === "first" || field === "last") return [];
  if (field === "number") return [`number ${value}`];
  return field === "size" || field === "variant" ? [] : [`state ${field}`];
}

/** Every fact the description of one control in a look table gives a place. */
export function placesOf(control) {
  const places = new Set(ofPart(control.root));
  for (const name of control.plain ?? []) places.add(`variant ${name}`).add(`size ${name}`);
  for (const place of (control.hands ?? []).flatMap(handedPlace)) places.add(place);
  // A range decides where its value lies.
  if (places.has("number value")) places.add("number minimum").add("number maximum");
  for (const { if: conditions = [] } of control.open ?? []) conditions.flatMap((one) => ofCondition(one)).forEach((place) => places.add(place));
  return places;
}

function* conditionsIn(part) {
  yield* [...(part.only ?? []), ...(part.when ?? []).flatMap((when) => when.if)].flatMap((condition) => condition.split(" or "));
  for (const inner of part.parts ?? []) yield* conditionsIn(inner);
}

/** The facts of its items that a control draws around them, such as the line under a row. */
export function placesOfItems(control) {
  const asked = [...conditionsIn(control.root)].map((one) => one.replace(/^!/, "").split(/:(.*)/)).filter(([field]) => OF_ITEMS.includes(field));
  return new Set(asked.flatMap(([, condition]) => ofOne(condition, true)));
}
