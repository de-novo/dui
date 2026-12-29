import assert from "node:assert/strict";
import test from "node:test";
import { sharedItems } from "./content-items.mts";
import { preparedActions } from "./prepared-widgets.mjs";

const { formatFacts, formatRows, formatWord } = preparedActions;

const empty = () => ({ slots: {}, numbers: {}, style: [] });
const font = (weight, more = {}) => ({ size: { value: 17, unit: "dp" }, weight: { value: weight }, ...more });
const node = (type, values) => ({ type, arguments: values });
const facts = (values) => {
  const found = empty();
  return formatFacts(found, node("Descriptor", values)) === false ? undefined : { numbers: found.numbers, style: found.style };
};
const text = (runs) => node("Foundation.NSAttributedString", { string: "Ada Lovelace", runs });

test("a part of a text turns on the format of that part", () => {
  const runs = [{ range: [0, 3], attributes: { font: font("bold", { italic: { value: true } }) } }, { range: [3, 9], attributes: { font: font("regular"), underlineStyle: 1 } }];
  assert.deepEqual(facts({ string: text(runs), range: [0, 3] }).numbers, { bold: 1, italic: 1 });
  assert.deepEqual(facts({ string: text(runs), range: [4, 2] }).numbers, { underline: 1 });
  assert.equal(facts({ string: text(runs) }), undefined);
});

test("a format that the pictures do not show stays open", () => {
  assert.equal(facts({ textAlignments: ["left", "right"] }), undefined);
  assert.equal(facts({ textAlignments: ["natural"] }), undefined);
  assert.equal(facts({ textLists: ["other"] }), undefined);
  assert.equal(facts({ highlights: ["mint"] }), undefined);
  assert.equal(facts({ fonts: [font("bold"), font("regular")] }), undefined);
  assert.equal(facts({ attributes: { kern: 2 } }), undefined);
  assert.deepEqual(facts({ textAlignments: [], underlinePresent: false }), { numbers: {}, style: [] });
});

test("the styles of the application stand where their component is, one of them chosen", () => {
  const component = (componentKey) => node("Component", { componentKey });
  const groups = [node("Group", { components: [component(".formattingStyles")] }), node("Group", { components: [component(".highlight")] })];
  const formattingStyles = ["title", "body"].map((styleKey) => node("Style", { styleKey }));
  const found = empty();
  const given = { formattingDescriptor: node("Descriptor", { formattingStyleKey: "body" }) };
  formatRows(found, node("Configuration", { groups, formattingStyles }), { rule: { formatRows: "formattingDescriptor" }, given });
  const [styles, others] = found.slots.content.map((row) => row.arguments.components);
  assert.deepEqual(styles.map((style) => style.arguments.isSelected), [false, true]);
  assert.deepEqual(others, [component(".highlight")]);
});

test("a style is written in the size and the weight of its font only", () => {
  const word = (attributes) => {
    const found = empty();
    return formatWord(found, attributes) === false ? undefined : found.numbers;
  };
  assert.deepEqual(word({ font: font("semibold") }), { "font-size": 17, "font-weight": 600 });
  assert.equal(word({ font: font("semibold"), foregroundColor: "#ff0000" }), undefined);
  assert.equal(word({}), undefined);
});

test("the sheet that shares names one text or the host of one page", () => {
  const shared = (items) => {
    const found = empty();
    return sharedItems(found, items, { rule: { sharedItems: "label" } }) === false ? undefined : [found.variant, found.slots.label];
  };
  const page = node("Foundation.URL", { string: "https://example.org/a" });
  assert.deepEqual(shared(["Hello"]), [undefined, ["Hello"]]);
  assert.deepEqual(shared([page]), ["link", ["example.org"]]);
  assert.equal(shared(["Hello", page]), undefined);
  assert.equal(shared([node("Foundation.URL", { string: "notes.txt" })]), undefined);
});
