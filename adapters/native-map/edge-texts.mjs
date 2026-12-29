// Identity and source order belong to the host. Rust resolves the edge,
// target, relation, priority and signs of the resulting constraint.
import { place } from "./observations.mts";
const resolve = (op, input) => place({ gtk: "edges" }, { op, ...input });
const nameOf = ({ path }) => path.split(".").at(-1);
function objects(read) {
  const found = new Map();
  for (const { path, on, value } of read) found.set(on, { ...found.get(on), [nameOf({ path })]: value?.value ?? value });
  return found;
}

export const edgeRules = {
  constraints({ read }) {
    const targets = new Map();
    for (const fields of objects(read).values()) {
      if (!targets.has(fields.target)) targets.set(fields.target, []);
      targets.get(fields.target).push(fields);
    }
    return { gives: [...targets].map(([target, fields]) => {
      const { parent, model } = resolve("constraints", { target, fields });
      return { ...read[0], on: parent ? undefined : target, model };
    }) };
  },

  guides({ read }) {
    return { gives: [...objects(read)].map(([on, fields]) => ({ ...read[0], on, model: resolve("guides", { fields }) })) };
  },

  anchors({ read, near, take }) {
    const whole = read.findLast((fact) => nameOf(fact) === "anchors")?.value ?? {};
    const own = Object.fromEntries(read.filter((fact) => nameOf(fact) !== "anchors").map((fact) => [nameOf(fact), fact.value?.value ?? fact.value]));
    const neighbors = Object.fromEntries(["leftMargin", "rightMargin", "topMargin", "bottomMargin", "margins"].map((key) => [key, near(`anchors.${key}`)]));
    const owners = read.flatMap(({ owner }) => owner === undefined ? [] : [owner]);
    const plan = resolve("anchors", { owners, fields: { ...whole, ...own }, near: neighbors });
    for (const name of plan.take) take(name);
    return { gives: [{ ...read[0], model: plan.model }] };
  },
};
