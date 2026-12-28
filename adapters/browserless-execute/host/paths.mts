// Transfer the names before calling Rust. Traversal needs the live DOM,
// while ordinal assignment and path serialization share one Rust rule.
import { isElement, localName } from "./node-type.mts";
import { putUnits, rules } from "../worker-rules.mts";

function paths(names: string, single: boolean) {
  putUnits(names);
  const length = rules.dui_dom_paths(single);
  const output = new Uint16Array(rules.memory.buffer, rules.dui_dom_result(), length);
  let value = "";
  for (let i = 0; i < output.length; i += 8192) {
    value += String.fromCharCode(...output.subarray(i, i + 8192));
  }
  return value;
}

export function xpath(node: Node | null) {
  const levels: string[] = [];
  for (let el = node; isElement(el); el = el.parentElement) {
    const names = [localName(el)];
    for (let prev = el.previousElementSibling; prev; prev = prev.previousElementSibling) {
      names.push(localName(prev));
    }
    levels.push(names.join("\0"));
  }
  return paths(levels.join("\0\0"), true);
}

export function childPaths(parent: Node, prefix: string) {
  const nodes = [...parent.childNodes];
  if (nodes.length === 0) return [];
  const names = nodes.map((node) => (isElement(node) ? localName(node) : ""));
  const suffix = paths(names.join("\0"), false).split("\0");
  return nodes.map((child, i) => ({ child, path: suffix[i] ? prefix + suffix[i] : "" }));
}
