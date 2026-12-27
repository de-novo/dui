// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";

// The DOM keeps the node kind on the implementation, even for a form proxy
// or a node adopted from another Window. Reading the wrapper can run page code.
export function nodeTypeOf(node: unknown): number | undefined {
  return idlUtils.implForWrapper(node)?.nodeType;
}
