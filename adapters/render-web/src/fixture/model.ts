// The model of a scene, as the extractor would write it.
import type { Json } from "../cells.js";
import { annotateSceneListMarkers } from "./list-markers.js";
import type { SceneNode } from "./values.js";

export const LOCATION: Json = {
  file: "src/Fixture.tsx",
  line: 1,
  column: 1,
  start: 0,
  end: 1,
};

function styleSource(text: string): Json {
  return { syntax: "inline", text, location: LOCATION };
}

function literalExpr(value: unknown): Json {
  return { kind: "literal", value };
}

export function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function modelNode(node: SceneNode): Json {
  const children: Json[] = [];
  if (node.text !== undefined) {
    children.push({
      kind: "text",
      id: `${node.id}/text`,
      parts: [literalExpr(node.text)],
      location: LOCATION,
    });
  }
  for (const child of node.children ?? []) children.push(modelNode(child));
  const props: Record<string, Json> = {};
  for (const [name, value] of Object.entries(node.props ?? {})) props[name] = literalExpr(value);
  const out: Json = {
    kind: "element",
    id: node.id,
    tag: node.tag ?? "div",
    location: LOCATION,
  };
  if (node.role) out.role = node.role;
  if (node.symbol) out.symbol = node.symbol;
  if (Object.keys(props).length) out.props = props;
  if (node.drawing) out.drawing = node.drawing;
  if (node.style?.length) {
    out.style = node.style.map((entry) => ({
      property: entry.property,
      value: entry.value,
      ...(entry.when ? { when: entry.when } : {}),
      from: {
        ...styleSource(entry.source ?? `${entry.property}: fixture`),
        ...(entry.userAgent ? { syntax: "userAgent" } : {}),
      },
    }));
  }
  if (children.length) out.children = children;
  if (node.generatedBoxes)
    out.generatedBoxes = Object.fromEntries(
      Object.entries(node.generatedBoxes).map(([side, box]) => [side, modelNode(box)]),
    );
  return out;
}

function tokenDefinitions(tokens: Json[]): Json[] {
  return tokens.map((token) => ({
    id: token.id,
    name: token.name,
    group: token.group ?? "other",
    value: token.value,
    syntax: "theme",
    location: LOCATION,
  }));
}

export function baseModel(root: SceneNode, tokens: Json[] = []): Json {
  const model: Json = {
    schemaVersion: 1,
    extractor: { name: "dui-render-web-fixture", version: "0.2.0" },
    files: [
      {
        path: "src/Fixture.tsx",
        language: "typescript",
        sha256: "0000000000000000000000000000000000000000000000000000000000000000",
      },
    ],
    components: [
      {
        id: "src/Fixture.tsx#Fixture",
        name: "Fixture",
        location: LOCATION,
        root: modelNode(root),
      },
    ],
  };
  if (tokens.length) model.tokens = tokenDefinitions(tokens);
  if (root.fonts?.length)
    model.documentStyle = {
      fontFaces: root.fonts.map((font) => ({
        id: `face-${font.family}`,
        family: font.family,
        screenEvidence: { status: "applies", media: "" },
        sources: [
          {
            kind: "asset",
            path: font.path,
            asset: `asset-${font.sha256}.ttf`,
            sha256: font.sha256,
            bytes: font.bytes,
            format: "truetype",
          },
        ],
        origin: "syntax",
        location: LOCATION,
      })),
    };
  annotateSceneListMarkers(model, root, new Map(tokens.map((token) => [token.id, token] as const)));
  return model;
}

export function resolveSceneValue(
  value: Json,
  property: string,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
): Json | undefined {
  if (value.kind === "unresolved") return undefined;
  if (value.kind === "token") return value.resolved ?? tokens.get(value.token)?.value;
  if (value.kind === "keyword" && value.value === "inherit") {
    const inherited = parentValues[property];
    // A script level written as a step would step again on this element.
    return property === "mathDepth" && inherited?.kind === "keyword" ? value : inherited;
  }
  return value;
}
