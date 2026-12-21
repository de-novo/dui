// Retain node identities for model references. Walk all branches, including
// templates and expressions that are not direct children of a screen root.
export function preparePublicModel(value: unknown) {
  if (Array.isArray(value)) {
    for (const item of value) preparePublicModel(item);
    return;
  }
  if (!value || typeof value !== "object") return;
  const node = value as Record<string, unknown>;
  if (typeof node.tag === "string" && node.tag.toLowerCase() === "script") {
    for (const key of ["props", "propSources", "children", "attributes", "text"]) delete node[key];
  }
  for (const field of [node.props, node.propSources]) {
    if (field && typeof field === "object")
      delete (field as Record<string, unknown>).dangerouslySetInnerHTML;
  }
  for (const child of Object.values(node)) preparePublicModel(child);
}

// Object keys can themselves be private data. Only report known structural fields.
const publicFields = new Set([
  "cells",
  "renderTree",
  "text",
  "attributes",
  "nodes",
  "components",
  "root",
  "children",
  "props",
  "propSources",
  "parts",
  "value",
  "tag",
  "location",
  "file",
]);

export function assertPublicModel(value: unknown, privateRoots: string[] = []) {
  function check(item: unknown, path: string, context?: "codeText" | "codePart" | "token") {
    if (typeof item === "string") {
      if (
        /(?:file:\/\/\/|^\/(?:private|tmp|var\/folders)\/)/i.test(item) ||
        (context !== "token" && /<script\b/i.test(item)) ||
        privateRoots.some((root) => root.length > 1 && item.includes(root))
      )
        throw Error("Private path or script in Pages model at " + path);
      return;
    }
    if (!item || typeof item !== "object") return;
    if (Array.isArray(item)) {
      for (const child of item)
        check(child, path + "[]", Array.isArray(child) ? undefined : context);
      return;
    }
    const node = item as Record<string, unknown>;
    if (
      typeof node.tag === "string" &&
      node.tag.toLowerCase() === "script" &&
      ["props", "propSources", "children", "attributes", "text"].some((key) => key in node)
    )
      throw Error("Script payload in Pages model at " + path);
    for (const [key, child] of Object.entries(node)) {
      if (
        [
          "executedDocument",
          "dangerouslySetInnerHTML",
          "__html",
          "bootstrapJs",
          "artifactRoot",
          "routeShells",
        ].includes(key)
      )
        throw Error("Execution payload in Pages model at " + path + "." + key);
      // The whole code example must be a single inert opening tag. Never
      // carry permission into attributes, siblings, or another text part.
      let next: typeof context;
      if (Array.isArray(child) && child.length === 1) {
        if (
          key === "children" &&
          node.kind === "element" &&
          node.tag === "code" &&
          /^\$\.components\[\]\.root(?:\.children\[\])*$/.test(path)
        )
          next = "codeText";
        if (key === "parts" && context === "codeText" && node.kind === "text") next = "codePart";
      }
      if (
        child === "<script>" &&
        ((key === "text" && node.tag === "code" && path === "$.cells[].renderTree[]") ||
          (key === "value" &&
            node.kind === "literal" &&
            context === "codePart" &&
            path.endsWith(".parts[]")))
      )
        next = "token";
      check(child, path + "." + (publicFields.has(key) ? key : "*"), next);
    }
  }
  check(value, "$");
}
