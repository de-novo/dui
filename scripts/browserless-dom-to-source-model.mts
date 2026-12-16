#!/usr/bin/env node
// Convert a serialized settled DOM into a concrete synthetic source model for the
// browserless execution spike. The input model contributes schema metadata and the
// shared built-CSS cascade; the selected component contributes only its id/name.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

type Json = Record<string, any>;

function option(name: string): string | undefined {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : undefined;
}

function camelCase(name: string): string {
  return name.replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase());
}

function literal(value: unknown): Json {
  return { kind: "literal", value };
}

function inlineStyleObject(style: string): Json | undefined {
  const properties: Record<string, Json> = {};
  for (const part of style.split(";")) {
    const separator = part.indexOf(":");
    if (separator < 0) continue;
    const key = camelCase(part.slice(0, separator).trim());
    const value = part.slice(separator + 1).trim();
    if (!key || !value || key.startsWith("--")) continue;
    properties[key] = literal(/^-?(?:\d+|\d*\.\d+)$/.test(value) ? Number(value) : value);
  }
  return Object.keys(properties).length ? { kind: "object", properties } : undefined;
}

const location = {
  file: "browserless-dom.json",
  line: 1,
  column: 1,
  start: 0,
  end: 0,
};

let nextId = 0;
let shadowHosts = 0;
function convertNode(node: Json): Json | null {
  if (node.kind === "text") {
    if (!String(node.value ?? "")) return null;
    nextId += 1;
    return {
      kind: "text",
      id: `runtime-dom@${nextId}`,
      parts: [literal(node.value ?? "")],
      location,
    };
  }
  if (node.kind !== "element") return null;
  if ("shadowBoundary" in node) {
    shadowHosts++;
    const b = node.shadowBoundary;
    const children = node.children;
    const region = b?.region;
    const represented =
      Array.isArray(children) &&
      ((b?.projection === "empty-live-region" &&
        b.slots === 0 &&
        children.length === 0 &&
        ["polite", "assertive"].includes(region?.live) &&
        ["status", "alert"].includes(region?.role) &&
        ["empty", "absolute", "zeroClip", "contained"].every((key) => region[key] === true)) ||
        (b?.projection === "default-slot" &&
          b.slots === 1 &&
          children.length <= 16384 &&
          b.assigned === children.length &&
          children.every(
            (child: Json) =>
              child.kind === "text" ||
              (child.kind === "element" &&
                (child.attributes?.slot === undefined || child.attributes.slot === "")),
          )));
    if (
      !represented ||
      b.version !== 1 ||
      b.mode !== "open" ||
      b.nodes !== 1 ||
      b.nestedHosts !== 0 ||
      b.styleOwners !== 0 ||
      b.adoptedSheets !== 0 ||
      "truncated" in b
    )
      throw new Error("Cannot convert an unrepresented shadow tree");
  }
  nextId += 1;
  const elementId = nextId;
  const props: Record<string, Json> = {};
  for (const [name, value] of Object.entries(node.attributes ?? {})) {
    if (name === "style") continue;
    props[name] = literal(value);
  }
  const style = inlineStyleObject(String(node.attributes?.style ?? ""));
  if (style) props.style = style;
  const children = (node.children ?? []).map((child: Json) => convertNode(child)).filter(Boolean);
  return {
    kind: "element",
    id: `runtime-dom@${elementId}`,
    tag: node.tag,
    props,
    children,
    location,
  };
}

function main(): void {
  const [sourcePath, domPath, componentId, outPath] = [
    option("--source"),
    option("--dom"),
    option("--component"),
    option("--out"),
  ];
  if (!sourcePath || !domPath || !componentId || !outPath) {
    console.error(
      "usage: node scripts/browserless-dom-to-source-model.mts --source source-model.json --dom settled-dom.json --component ID --out synthetic-source.json",
    );
    process.exit(2);
  }
  const source = JSON.parse(readFileSync(sourcePath, "utf8"));
  const dom = JSON.parse(readFileSync(domPath, "utf8"));
  const original = (source.components ?? []).find(
    (component: Json) => component.id === componentId,
  );
  const root = convertNode(dom.tree);
  if (
    dom.documentScripts?.shadowHostCount !== undefined &&
    dom.documentScripts.shadowHostCount !== shadowHosts
  )
    throw new Error("Missing shadow boundary evidence");
  if (!root) throw new Error("settled DOM has no document element");
  const synthetic: Json = {
    id: componentId,
    name: original?.name ?? componentId.split("#").at(-1),
    location: original?.location ?? location,
    ...(original?.slots ? { slots: original.slots } : {}),
    root,
  };
  source.components = [synthetic];
  const files = Array.isArray(source.files) ? source.files : [];
  if (!files.some((file: Json) => file.path === "browserless-dom.json")) {
    files.push({
      path: "browserless-dom.json",
      language: "html",
      sha256: createHash("sha256").update(readFileSync(domPath)).digest("hex"),
    });
  }
  source.files = files;
  source.diagnostics = [
    ...(source.diagnostics ?? []),
    {
      code: "browserless-execution-spike",
      message:
        "Component root replaced by a settled browserless DOM tree; node identity is runtime-derived, not source-proven.",
    },
  ];
  writeFileSync(outPath, `${JSON.stringify(source)}\n`);
  console.log(JSON.stringify({ out: outPath, nodes: nextId }));
}

main();
