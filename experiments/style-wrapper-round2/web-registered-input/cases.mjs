// Synthetic models for value, type, and scoped-lookup checks.
// These strings are fixture data. The drawer does not import this file.

function input(id, props, location) {
  return {
    kind: "element",
    id,
    tag: "input",
    props,
    location: location || { file: "src/sample.tsx", line: 1, column: 1 },
  };
}

function wrap(componentId, node) {
  return {
    components: [{
      id: componentId,
      name: "Sample",
      root: {
        kind: "element",
        id: componentId + "@0",
        tag: "section",
        location: { file: "src/sample.tsx", line: 1, column: 1 },
        children: [node],
      },
    }],
  };
}

export function extraModels(base) {
  const twin = structuredClone(base);
  twin.components = [...twin.components, {
    id: "src/other.tsx#Twin",
    name: "Twin",
    location: { file: "src/other.tsx", line: 1, column: 1 },
    root: {
      kind: "element",
      id: "src/other.tsx#Twin@0",
      tag: "section",
      location: { file: "src/other.tsx", line: 1, column: 1 },
      children: [input("src/other.tsx#Twin@0.0", {
        defaultValue: { kind: "literal", value: "Other" },
      }, { file: "src/other.tsx", line: 2, column: 1 })],
    },
  }];
  return {
    twin,
    emptyDefault: wrap("src/sample.tsx#Empty", input("src/sample.tsx#Empty@0.0", {
      defaultValue: { kind: "literal", value: "" },
    })),
    absentValue: wrap("src/sample.tsx#Absent", input("src/sample.tsx#Absent@0.0", {
      type: { kind: "literal", value: "text" },
    })),
    runtimeValue: wrap("src/sample.tsx#Runtime", input("src/sample.tsx#Runtime@0.0", {
      type: { kind: "literal", value: "text" },
      value: { kind: "slot", slot: "name" },
      defaultValue: { kind: "literal", value: "Kept" },
    })),
    controlledEmpty: wrap("src/sample.tsx#Controlled", input("src/sample.tsx#Controlled@0.0", {
      value: { kind: "literal", value: "" },
      defaultValue: { kind: "literal", value: "Kept" },
    })),
    checkbox: wrap("src/sample.tsx#Check", input("src/sample.tsx#Check@0.0", {
      type: { kind: "literal", value: "checkbox" },
      defaultValue: { kind: "literal", value: "no" },
    })),
    password: wrap("src/sample.tsx#Secret", input("src/sample.tsx#Secret@0.0", {
      type: { kind: "literal", value: "password" },
      value: { kind: "literal", value: "secret" },
    })),
    email: wrap("src/sample.tsx#Mail", input("src/sample.tsx#Mail@0.0", {
      type: { kind: "literal", value: "email" },
    })),
    runtimeType: wrap("src/sample.tsx#Type", input("src/sample.tsx#Type@0.0", {
      type: { kind: "slot", slot: "kind" },
      defaultValue: { kind: "literal", value: "Kept" },
    })),
    explicitText: wrap("src/sample.tsx#Text", input("src/sample.tsx#Text@0.0", {
      type: { kind: "literal", value: "text" },
      placeholder: { kind: "literal", value: "" },
      disabled: { kind: "literal", value: false },
      value: { kind: "literal", value: "Ok" },
    })),
    badDisabled: wrap("src/sample.tsx#Bad", input("src/sample.tsx#Bad@0.0", {
      type: { kind: "literal", value: "text" },
      disabled: { kind: "literal", value: "yes" },
      onChange: { kind: "literal", value: "doNotRun" },
    })),
  };
}
