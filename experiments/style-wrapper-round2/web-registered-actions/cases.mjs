// Synthetic models. The reader and drawer do not import this file.

function text(id, value) {
  return { kind: "text", id: id + ":text", parts: [{ kind: "literal", value }] };
}

function element(id, tag, props, children, location) {
  return {
    kind: "element",
    id,
    tag,
    props,
    children,
    location: location || { file: "src/sample.tsx", line: 1, column: 1 },
  };
}

function component(id, root) {
  return {
    id,
    name: "Sample",
    location: { file: "src/sample.tsx", line: 1, column: 1 },
    root,
  };
}

export function identicalCaptions() {
  const caption = "Lane";
  const root = element("sample@0", "nav", {}, [
    element("sample@0.0", "a", { href: { kind: "literal", value: "/north" } }, [text("sample@0.0", caption)]),
    element("sample@0.1", "a", { href: { kind: "literal", value: "/south" } }, [text("sample@0.1", caption)]),
  ]);
  return {
    caption,
    model: { components: [component("src/sample.tsx#Lane", root)], screens: [{ component: "src/sample.tsx#Lane" }] },
    componentId: "src/sample.tsx#Lane",
  };
}

export function sharedButtons() {
  function button(componentId, nodeId) {
    return component(componentId, element(componentId + "@0", "section", {}, [
      element(nodeId, "button", { disabled: { kind: "literal", value: true } }, [text(nodeId, "Lane")]),
    ]));
  }
  const first = "src/sample.tsx#First";
  const second = "src/sample.tsx#Second";
  return {
    model: { components: [button(first, "shared@0"), button(second, "shared@0")] },
    first,
    second,
    nodeId: "shared@0",
  };
}

export function missingHref() {
  const root = element("sample@0", "nav", {}, [
    element("sample@0.0", "a", {}, [text("sample@0.0", "Lane")]),
  ]);
  return {
    route: "/elsewhere",
    model: {
      components: [component("src/sample.tsx#Missing", root)],
      edges: [{ id: "edge", from: "sample@0.0", kind: "link", to: { kind: "route", route: "/elsewhere" } }],
    },
    componentId: "src/sample.tsx#Missing",
  };
}

export function conflictingDestination() {
  const root = element("sample@0", "nav", {}, [
    element("sample@0.0", "a", { href: { kind: "literal", value: "/north" } }, [text("sample@0.0", "Lane")]),
  ]);
  return {
    model: {
      components: [component("src/sample.tsx#Conflict", root)],
      edges: [{ id: "edge", from: "sample@0.0", kind: "link", to: { kind: "route", route: "/south" } }],
    },
    componentId: "src/sample.tsx#Conflict",
  };
}

export function externalDestination() {
  const root = element("sample@0", "nav", {}, [
    element("sample@0.0", "a", { href: { kind: "literal", value: "https://example.com/away" } }, [text("sample@0.0", "Lane")]),
  ]);
  return {
    model: { components: [component("src/sample.tsx#External", root)] },
    componentId: "src/sample.tsx#External",
  };
}
