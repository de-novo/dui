// Derives the dui 0.4 render-cell list from the merged v1 schema and the executable
// property acceptance table in dui-core. The parser intentionally fails when either
// source changes shape: a hand-maintained copy would silently drift.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export interface PropertyAcceptance {
  property: string;
  acceptsLength: boolean;
  acceptsNumber: boolean;
  acceptsColor: boolean;
  acceptsTracks: boolean;
  acceptsTransforms: boolean;
  freeText: boolean;
  keywords: string[];
}

export interface CellDerivation {
  properties: PropertyAcceptance[];
  cells: string[];
}

interface SchemaShape {
  $defs: {
    styleProperty: { enum: string[] };
    length: { properties: { unit: { enum: string[] } } };
    elementRole: { enum: string[] };
    motionTrigger: { oneOf: unknown[] };
    motionEasing: { oneOf: unknown[] };
  };
}

const scalarTypescriptName = (rustName: string): string =>
  rustName.charAt(0).toLowerCase() + rustName.slice(1);

const stripComments = (source: string): string =>
  source.replace(/\/\/[^\n]*/g, "").replace(/\/\*[\s\S]*?\*\//g, "");

const matchingDelimiter = (source: string, openIndex: number): number => {
  const opening = source[openIndex];
  const closing = opening === "{" ? "}" : opening === "(" ? ")" : "]";
  let depth = 0;
  let inString = false;
  let escaped = false;
  for (let index = openIndex; index < source.length; index += 1) {
    const char = source[index];
    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (char === "\\") {
        escaped = true;
      } else if (char === '"') {
        inString = false;
      }
      continue;
    }
    if (char === '"') {
      inString = true;
    } else if (char === opening) {
      depth += 1;
    } else if (char === closing) {
      depth -= 1;
      if (depth === 0) {
        return index;
      }
    }
  }
  throw new Error(`unclosed ${opening} at byte ${openIndex}`);
};

const splitMatchArms = (body: string): string[] => {
  const arms: string[] = [];
  let current = "";
  let depth = 0;
  let inString = false;
  let escaped = false;
  let sawArrow = false;
  for (let index = 0; index < body.length; index += 1) {
    const char = body[index];
    if (inString) {
      current += char;
      if (escaped) {
        escaped = false;
      } else if (char === "\\") {
        escaped = true;
      } else if (char === '"') {
        inString = false;
      }
      continue;
    }
    if (char === '"') {
      inString = true;
      current += char;
      continue;
    }
    if (char === "(" || char === "[" || char === "{") {
      depth += 1;
      current += char;
      continue;
    }
    if (char === ")" || char === "]" || char === "}") {
      depth -= 1;
      current += char;
      if (char === "}" && depth === 0 && sawArrow) {
        let lookahead = index + 1;
        while (/\s/.test(body[lookahead] ?? "")) {
          lookahead += 1;
        }
        if (body.startsWith("P::", lookahead) || body.startsWith("_", lookahead)) {
          arms.push(current);
          current = "";
          sawArrow = false;
          index = lookahead - 1;
        }
      }
      continue;
    }
    if (char === "=" && body[index + 1] === ">" && depth === 0) {
      sawArrow = true;
      current += "=>";
      index += 1;
      continue;
    }
    if (char === "," && depth === 0 && sawArrow) {
      arms.push(current);
      current = "";
      sawArrow = false;
      continue;
    }
    current += char;
  }
  if (current.trim().length > 0) {
    arms.push(current);
  }
  return arms;
};

const stringLiterals = (source: string): string[] => {
  const values: string[] = [];
  for (const match of source.matchAll(/"([^"\\]*)"/g)) {
    values.push(match[1]);
  }
  return values;
};

const parseAcceptanceTable = (validateSource: string): Map<string, PropertyAcceptance> => {
  const source = stripComments(validateSource);
  const functionStart = source.indexOf("fn accepts(property: StyleProperty");
  assert.notEqual(functionStart, -1, "validate.rs no longer contains fn accepts");
  const functionEnd = source.indexOf("fn is_relative_path", functionStart);
  assert.notEqual(functionEnd, -1, "validate.rs accepts section end not found");
  const accepts = source.slice(functionStart, functionEnd);

  const sizeMatch = accepts.match(/const SIZE: &\[&str\] = &\[([\s\S]*?)\];/);
  assert.ok(sizeMatch, "SIZE keyword table not found");
  const sizeKeywords = stringLiterals(sizeMatch[1]);
  assert.deepEqual(sizeKeywords, ["auto", "fill", "fit"], "unexpected SIZE table");

  const tableStart = accepts.indexOf("= match property {");
  assert.notEqual(tableStart, -1, "scalar property match table not found");
  const openBrace = accepts.indexOf("{", tableStart);
  const closeBrace = matchingDelimiter(accepts, openBrace);
  const body = accepts.slice(openBrace + 1, closeBrace);
  const arms = splitMatchArms(body);
  assert.ok(arms.length >= 25, `too few scalar match arms: ${arms.length}`);

  const table = new Map<string, PropertyAcceptance>();
  for (const arm of arms) {
    const arrow = arm.indexOf("=>");
    assert.notEqual(arrow, -1, `match arm without =>: ${arm.slice(0, 120)}`);
    const pattern = arm.slice(0, arrow);
    let expression = arm
      .slice(arrow + 2)
      .trim()
      .replace(/,$/, "")
      .trim();
    if (expression.startsWith("{") && expression.endsWith("}")) {
      expression = expression.slice(1, -1).trim();
    }
    if (expression.includes("unreachable!")) {
      continue;
    }
    const properties = [...pattern.matchAll(/P::([A-Z][A-Za-z0-9]*)/g)].map((match) =>
      scalarTypescriptName(match[1]),
    );
    assert.ok(properties.length > 0, `match arm without properties: ${pattern}`);
    const head = expression.match(
      /^\(\s*(true|false)\s*,\s*(true|false)\s*,\s*(true|false)\s*,\s*(None|Some)/,
    );
    assert.ok(head, `property tuple did not parse for ${properties.join("|")}: ${expression}`);
    const acceptsLength = head[1] === "true";
    const acceptsNumber = head[2] === "true";
    const acceptsColor = head[3] === "true";
    const freeText = head[4] === "None";
    let keywords: string[] = [];
    if (!freeText) {
      if (/Some\s*\(\s*SIZE\s*\)/.test(expression)) {
        keywords = [...sizeKeywords];
      } else {
        keywords = stringLiterals(expression);
      }
    }
    for (const property of properties) {
      assert.equal(
        table.has(property),
        false,
        `duplicate property in scalar acceptance table: ${property}`,
      );
      table.set(property, {
        property,
        acceptsLength,
        acceptsNumber,
        acceptsColor,
        acceptsTracks: false,
        acceptsTransforms: false,
        freeText,
        keywords,
      });
    }
  }

  const tracksBlockStart = accepts.indexOf("P::GridTemplateColumns | P::GridTemplateRows");
  assert.notEqual(tracksBlockStart, -1, "grid template early return not found");
  const tracksBlock = accepts.slice(tracksBlockStart, tracksBlockStart + 600);
  assert.ok(
    tracksBlock.includes("StyleValue::Tracks"),
    "grid template early return no longer accepts tracks",
  );
  for (const property of ["gridTemplateColumns", "gridTemplateRows"]) {
    table.set(property, {
      property,
      acceptsLength: false,
      acceptsNumber: false,
      acceptsColor: false,
      acceptsTracks: true,
      acceptsTransforms: false,
      freeText: false,
      keywords: [],
    });
  }

  const transformBlockStart = accepts.indexOf("P::Transform =>");
  assert.notEqual(transformBlockStart, -1, "transform early return not found");
  const transformBlock = accepts.slice(transformBlockStart, transformBlockStart + 500);
  assert.ok(
    transformBlock.includes("StyleValue::Transforms"),
    "transform early return no longer accepts transforms",
  );
  table.set("transform", {
    property: "transform",
    acceptsLength: false,
    acceptsNumber: false,
    acceptsColor: false,
    acceptsTracks: false,
    acceptsTransforms: true,
    freeText: false,
    keywords: [],
  });

  const startBlockStart = accepts.indexOf("P::GridColumnStart | P::GridRowStart");
  const spanBlockStart = accepts.indexOf("P::GridColumnSpan | P::GridRowSpan");
  assert.notEqual(startBlockStart, -1, "grid start early return not found");
  assert.notEqual(spanBlockStart, -1, "grid span early return not found");
  const startBlock = accepts.slice(startBlockStart, spanBlockStart);
  assert.ok(startBlock.includes("StyleValue::Number"), "grid start no longer accepts number");
  assert.ok(startBlock.includes('value == "auto"'), "grid start no longer accepts auto");
  for (const property of ["gridColumnStart", "gridRowStart"]) {
    table.set(property, {
      property,
      acceptsLength: false,
      acceptsNumber: true,
      acceptsColor: false,
      acceptsTracks: false,
      acceptsTransforms: false,
      freeText: false,
      keywords: ["auto"],
    });
  }

  const spanBlockEnd = accepts.indexOf("_ => {}", spanBlockStart);
  assert.notEqual(spanBlockEnd, -1, "grid span block end not found");
  const spanBlock = accepts.slice(spanBlockStart, spanBlockEnd);
  assert.ok(spanBlock.includes("StyleValue::Number"), "grid span no longer accepts number");
  assert.equal(
    spanBlock.includes('value == "auto"'),
    false,
    "grid span must not gain auto without an explicit cell-list decision",
  );
  for (const property of ["gridColumnSpan", "gridRowSpan"]) {
    table.set(property, {
      property,
      acceptsLength: false,
      acceptsNumber: true,
      acceptsColor: false,
      acceptsTracks: false,
      acceptsTransforms: false,
      freeText: false,
      keywords: [],
    });
  }

  assert.ok(
    accepts.includes('value == "inherit"'),
    "universal inherit keyword rule not found in validate.rs",
  );
  assert.ok(
    accepts.includes("StyleValue::Unresolved { .. } => true"),
    "universal unresolved rule not found in validate.rs",
  );
  return table;
};

const objectKindConstants = (oneOf: unknown[]): string[] => {
  const values: string[] = [];
  for (const branch of oneOf) {
    assert.equal(typeof branch, "object");
    assert.ok(branch !== null);
    const properties = (branch as { properties?: { kind?: { const?: string } } }).properties;
    assert.ok(properties?.kind?.const, `motion kind constant missing in ${JSON.stringify(branch)}`);
    values.push(properties.kind.const);
  }
  return values;
};

export const deriveCells = (schemaJson: string, validateSource: string): CellDerivation => {
  const schema = JSON.parse(schemaJson) as SchemaShape;
  const propertiesInSchema = schema.$defs.styleProperty.enum;
  assert.equal(propertiesInSchema.length, 95, "schema no longer has exactly 95 style properties");
  assert.equal(
    new Set(propertiesInSchema).size,
    propertiesInSchema.length,
    "duplicate property enum",
  );

  const acceptance = parseAcceptanceTable(validateSource);
  const properties = propertiesInSchema.map((property) => {
    const found = acceptance.get(property);
    assert.ok(found, `validate.rs acceptance table does not cover ${property}`);
    return found;
  });
  for (const property of acceptance.keys()) {
    assert.ok(
      propertiesInSchema.includes(property),
      `validate.rs acceptance table has property missing from schema: ${property}`,
    );
  }

  const units = schema.$defs.length.properties.unit.enum;
  assert.equal(units.length, 17, "schema no longer has exactly 17 length units");
  assert.ok(units.includes("sp"), "schema length units do not include sp");

  const cells: string[] = [];
  const push = (cell: string): void => {
    assert.equal(cells.includes(cell), false, `duplicate derived cell ${cell}`);
    cells.push(cell);
  };

  for (const property of properties) {
    const prefix = `style.${property.property}`;
    for (const keyword of property.keywords) {
      push(`${prefix}=${keyword}`);
    }
    if (property.acceptsLength) {
      for (const unit of units) {
        push(`${prefix}=length:${unit}`);
      }
      push(`${prefix}=clamp`);
    }
    if (property.acceptsNumber) {
      push(`${prefix}=number`);
    }
    if (property.acceptsColor) {
      push(`${prefix}=color`);
    }
    if (property.acceptsTracks) {
      push(`${prefix}=tracks`);
      for (const trackKind of ["length", "fr", "auto", "min-content", "max-content", "minmax"]) {
        push(`${prefix}=tracks:${trackKind}`);
      }
    }
    if (property.acceptsTransforms) {
      push(`${prefix}=transforms`);
      for (const operation of ["translate", "scale", "rotate"]) {
        push(`${prefix}=transforms:${operation}`);
      }
    }
    if (property.freeText) {
      push(`${prefix}=text`);
    }
    push(`${prefix}=inherit`);
    push(`${prefix}=token`);
    push(`${prefix}=unresolved`);
  }

  for (const condition of ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"]) {
    push(`when.${condition}`);
  }
  push("node.layer");
  for (const role of schema.$defs.elementRole.enum) {
    push(`role.${role}`);
  }
  for (const trigger of objectKindConstants(schema.$defs.motionTrigger.oneOf)) {
    push(`motion.trigger.${trigger}`);
  }
  for (const easing of objectKindConstants(schema.$defs.motionEasing.oneOf)) {
    push(`motion.easing.${easing}`);
  }

  return { properties, cells };
};

export const deriveCellsFromRepo = (
  root = resolve(import.meta.dirname, "../../.."),
): CellDerivation =>
  deriveCells(
    readFileSync(join(root, "schemas/source-model.v1.schema.json"), "utf8"),
    readFileSync(join(root, "crates/dui-core/src/source_model/validate.rs"), "utf8"),
  );
