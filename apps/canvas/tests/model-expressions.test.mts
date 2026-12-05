import assert from "node:assert/strict";
import { test } from "node:test";
import {
  resolveModelExpression,
  unresolvedSpreadFields,
  type Expr,
} from "../src/features/model/modelDocument.ts";

const rowsSlot = "src/App.tsx#Rows.rows";
const idSlot = "src/App.tsx#Row.id";
const lookup: Expr = {
  kind: "index",
  object: { kind: "slot", slot: rowsSlot },
  key: { kind: "slot", slot: idSlot },
};
const rows = {
  one: { name: "First benchmark issue" },
  two: { name: "Second benchmark issue" },
};

test("keyed lookup resolves the exact nonempty id and a swapped id", () => {
  for (const [id, name] of [
    ["one", "First benchmark issue"],
    ["two", "Second benchmark issue"],
  ] as const) {
    const resolved = resolveModelExpression(lookup, {
      slots: { [rowsSlot]: rows, [idSlot]: id },
    });
    assert.equal(resolved.known, true);
    assert.equal((resolved.value as { name: string }).name, name);
  }
});

test("a removed key stays unresolved instead of falling back to another entry", () => {
  const resolved = resolveModelExpression(lookup, {
    slots: { [rowsSlot]: rows, [idSlot]: "removed" },
  });
  assert.equal(resolved.known, false);
  assert.equal(resolved.value, undefined);
});

test("numeric keys use object key semantics and missing numeric keys stay unresolved", () => {
  const byNumber = { 1: "one" };
  const numericLookup: Expr = {
    kind: "index",
    object: { kind: "slot", slot: rowsSlot },
    key: { kind: "literal", value: 1 },
  };
  assert.equal(
    resolveModelExpression(numericLookup, { slots: { [rowsSlot]: byNumber } }).value,
    "one",
  );
  const missingNumericLookup: Expr = {
    kind: "index",
    object: { kind: "slot", slot: rowsSlot },
    key: { kind: "literal", value: 2 },
  };
  assert.equal(
    resolveModelExpression(missingNumericLookup, { slots: { [rowsSlot]: byNumber } }).known,
    false,
  );
});

test("modeled table rows expose neutral cell and header templates", () => {
  const tableSlot = "src/App.tsx#App.table";
  const template = {
    kind: "renderFunction",
    id: "template",
    children: [{ kind: "text", id: "template.0", parts: [{ kind: "literal", value: "User" }] }],
  };
  const table = {
    $duiTable: 1,
    data: [{ id: "a", name: "Ada" }],
    columns: [
      { id: "name", accessorKey: "name", header: "User", cellNode: template, headerNode: template },
    ],
    state: {},
  };
  for (const [path, expected] of [
    [["rowModel", "rows", "0", "visibleCells", "0", "cellNode", "kind"], "renderFunction"],
    [["headerGroups", "0", "headers", "0", "headerNode", "kind"], "renderFunction"],
  ] as const) {
    const resolved = resolveModelExpression(
      { kind: "slot", slot: tableSlot, path: [...path] },
      { slots: { [tableSlot]: table } },
    );
    assert.equal(resolved.known, true);
    assert.equal(resolved.value, expected);
  }
});

test("conditional inputs resolve only the selected arm", () => {
  const expr: Expr = {
    kind: "conditional",
    condition: { kind: "slot", slot: "pending" },
    consequent: { kind: "opaque", text: "undefined" },
    alternate: { kind: "slot", slot: "result", path: ["rows"] },
  };
  assert.deepEqual(
    resolveModelExpression(expr, { slots: { pending: false, result: { rows: ["one"] } } }),
    { known: true, value: ["one"] },
  );
  assert.equal(resolveModelExpression(expr, { slots: { pending: true } }).known, false);
  assert.equal(resolveModelExpression(expr).known, false);
  assert.deepEqual(resolveModelExpression({ kind: "undefined" }), {
    known: true,
    value: undefined,
  });
  assert.equal(resolveModelExpression({ kind: "opaque", text: "undefined" }).known, false);
});

test("pagination and a single cell lookup materialize only the requested row", () => {
  let reads = 0;
  const data = Array.from({ length: 500 }, (_, index) => ({
    get name() {
      reads++;
      return String(index);
    },
  }));
  const table = {
    $duiTable: 1,
    data,
    columns: [{ id: "name", accessorKey: "name" }],
    state: { pagination: { pageIndex: 2, pageSize: 10 } },
  };
  const read = (...path: string[]) =>
    resolveModelExpression({ kind: "slot", slot: "table", path }, { slots: { table } });
  assert.equal(read("pageCount").value, 50);
  assert.equal(read("rowModel", "rows", "length").value, 10);
  assert.equal(reads, 0);
  assert.equal(
    read("rowModel", "rows", "3", "visibleCells", "0", "row", "values", "name").value,
    "23",
  );
  assert.equal(reads, 1);
  assert.equal(read("rowModel", "rows", "10").known, false);
});

test("record projections preserve order, lexical bindings, and independently known keys", () => {
  const project: Expr = {
    kind: "project",
    parameter: "column",
    source: { kind: "slot", slot: "columns" },
    body: {
      kind: "array",
      items: [
        { kind: "binding", name: "column", path: ["key"] },
        {
          kind: "object",
          properties: {
            title: { kind: "binding", name: "column", path: ["title"] },
            computed: { kind: "opaque", text: "getBadge()" },
          },
        },
      ],
    },
  };
  const columns = [
    { key: "b", title: "Second" },
    { key: "a", title: "First" },
  ];
  const byKey: Expr = { kind: "entries", source: project };
  const title = (key: string, field: string): Expr => ({
    kind: "index",
    object: { kind: "index", object: byKey, key: { kind: "literal", value: key } },
    key: { kind: "literal", value: field },
  });
  assert.equal(resolveModelExpression(title("a", "title"), { slots: { columns } }).value, "First");
  assert.equal(resolveModelExpression(title("a", "computed"), { slots: { columns } }).known, false);
  assert.equal(
    resolveModelExpression(title("missing", "title"), { slots: { columns } }).known,
    false,
  );
  assert.equal(resolveModelExpression(project, { slots: { columns: null } }).known, false);
  const nested = { ...project, body: { ...project, body: project } } satisfies Expr;
  assert.equal(
    resolveModelExpression(nested, { slots: { columns: Array(80).fill(columns[0]) } }).known,
    false,
  );
});

test("modeled width queries use the logical width and the initial font for rem", () => {
  const expr: Expr = { kind: "viewportMatches", minWidth: { value: 53, unit: "rem" } };
  assert.equal(resolveModelExpression(expr).known, false);
  for (const [width, match] of [
    [390, false],
    [847, false],
    [848, true],
    [1440, true],
  ] as const) {
    assert.deepEqual(resolveModelExpression(expr, { viewport: { width, initialFontSize: 16 } }), {
      known: true,
      value: match,
    });
  }
});

test("conditional object spreads keep agreed keys and leave absent keys unresolved", () => {
  const compact: Expr = { kind: "slot", slot: "compact" };
  const literal = (value: string): Expr => ({ kind: "literal", value });
  const spread: Expr = {
    kind: "conditional",
    condition: compact,
    consequent: {
      kind: "object",
      properties: { label: literal("Same"), tone: literal("quiet") },
    },
    alternate: {
      kind: "object",
      properties: { label: literal("Same"), tone: literal("loud") },
    },
  };
  const unresolved = unresolvedSpreadFields(spread, (expr) => resolveModelExpression(expr));
  assert.equal(unresolved?.label.known, true);
  assert.equal(unresolved?.label.value, "Same");
  assert.equal(unresolved?.tone.known, false);
  const absent: Expr = {
    kind: "conditional",
    condition: compact,
    consequent: { kind: "object", properties: { tone: literal("quiet") } },
    alternate: { kind: "object", properties: {} },
  };
  const oneSided = unresolvedSpreadFields(absent, (expr) => resolveModelExpression(expr));
  assert.equal(oneSided?.tone.known, false);
  assert.equal(Object.hasOwn(oneSided ?? {}, "label"), false);
  const selected = unresolvedSpreadFields(absent, (expr) =>
    resolveModelExpression(expr, { slots: { compact: false } }),
  );
  assert.deepEqual(selected, {});
  const unknownArm: Expr = {
    kind: "conditional",
    condition: compact,
    consequent: { kind: "object", properties: { tone: literal("quiet") } },
    alternate: { kind: "slot", slot: "extra" },
  };
  assert.equal(
    unresolvedSpreadFields(unknownArm, (expr) => resolveModelExpression(expr)),
    null,
  );
});

test("optional keyed reads short-circuit known null and preserve unknown receivers", () => {
  const expr: Expr = { ...lookup, kind: "optionalIndex" };
  const knownNull = resolveModelExpression(expr, { slots: { [rowsSlot]: null } });
  assert.equal(knownNull.known, true);
  assert.equal(knownNull.value, undefined);
  assert.equal(resolveModelExpression(expr, { slots: {} }).known, false);
  assert.equal(resolveModelExpression(lookup, { slots: { [rowsSlot]: null } }).known, false);
});

const stateSlot = "src/Gate.tsx#Gate.state";
const membership: Expr = {
  kind: "binary",
  operator: "&&",
  left: {
    kind: "binary",
    operator: "!==",
    left: { kind: "slot", slot: stateSlot, path: ["fault"] },
    right: { kind: "literal", value: null },
  },
  right: {
    kind: "binary",
    operator: "&&",
    left: {
      kind: "binary",
      operator: "in",
      left: { kind: "literal", value: "code" },
      right: { kind: "slot", slot: stateSlot, path: ["fault"] },
    },
    right: {
      kind: "binary",
      operator: "===",
      left: { kind: "slot", slot: stateSlot, path: ["fault", "code"] },
      right: { kind: "literal", value: "SKIP" },
    },
  },
};

test("in stays unresolved for null and resolves only a known object", () => {
  const probe: Expr = {
    kind: "binary",
    operator: "in",
    left: { kind: "literal", value: "code" },
    right: { kind: "slot", slot: stateSlot, path: ["fault"] },
  };
  const absent = resolveModelExpression(probe, {
    slots: { [stateSlot]: { fault: null, detail: null } },
  });
  assert.equal(absent.known, false);
  assert.equal(absent.value, undefined);
  const present = resolveModelExpression(probe, {
    slots: { [stateSlot]: { fault: { code: "SKIP" }, detail: null } },
  });
  assert.deepEqual(present, { known: true, value: true });
  const partial = resolveModelExpression(probe, {
    slots: { [stateSlot]: { fault: { other: true }, detail: null } },
  });
  assert.equal(partial.known, false);
  assert.equal(partial.value, undefined);
  const inherited: Expr = {
    kind: "binary",
    operator: "in",
    left: { kind: "literal", value: "toString" },
    right: { kind: "slot", slot: stateSlot, path: ["fault"] },
  };
  const inheritedOnPartial = resolveModelExpression(inherited, {
    slots: { [stateSlot]: { fault: {} } },
  });
  assert.equal(inheritedOnPartial.known, false);
  assert.equal(inheritedOnPartial.value, undefined);
  const closedAbsent: Expr = {
    kind: "binary",
    operator: "in",
    left: { kind: "literal", value: "missing" },
    right: { kind: "object", properties: { other: { kind: "literal", value: true } } },
  };
  assert.deepEqual(resolveModelExpression(closedAbsent), { known: true, value: false });
  const closedInherited: Expr = {
    kind: "binary",
    operator: "in",
    left: { kind: "literal", value: "toString" },
    right: { kind: "object", properties: {} },
  };
  assert.deepEqual(resolveModelExpression(closedInherited), { known: true, value: false });
  const nullRecord: Expr = {
    kind: "binary",
    operator: "in",
    left: { kind: "literal", value: "code" },
    right: { kind: "literal", value: null },
  };
  assert.equal(resolveModelExpression(nullRecord).known, false);
});

test("a closed null record short-circuits membership and an override selects another arm", () => {
  const initial = resolveModelExpression(membership, {
    slots: { [stateSlot]: { fault: null, detail: null } },
  });
  assert.deepEqual(initial, { known: true, value: false });
  const selected = resolveModelExpression(membership, {
    slots: { [stateSlot]: { fault: { code: "SKIP" }, detail: null } },
  });
  assert.deepEqual(selected, { known: true, value: true });
  const other = resolveModelExpression(membership, {
    slots: { [stateSlot]: { fault: { code: "OTHER" }, detail: { stack: "x" } } },
  });
  assert.deepEqual(other, { known: true, value: false });
  const detail: Expr = { kind: "slot", slot: stateSlot, path: ["detail"] };
  assert.deepEqual(
    resolveModelExpression(detail, {
      slots: { [stateSlot]: { fault: null, detail: null } },
    }),
    { known: true, value: null },
  );
  assert.equal(
    resolveModelExpression(detail, {
      slots: { [stateSlot]: { fault: { code: "OTHER" }, detail: { stack: "x" } } },
    }).known,
    true,
  );
});
