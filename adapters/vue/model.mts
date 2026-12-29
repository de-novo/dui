// Project compiler bindings only. Rust owns source selection and model facts.
import { createRequire } from "node:module";
import { join } from "node:path";
import { createInterface } from "node:readline";
const require = createRequire(join(process.argv[2], "package.json"));
type Any = any;
function loadVueCompiler() {
  const candidates = ["@vue/compiler-sfc", "@vitejs/plugin-vue"];
  for (const candidate of candidates) {
    try {
      const base = require.resolve(candidate);
      const baseRequire = createRequire(base);
      const sfcPath =
        candidate === "@vue/compiler-sfc" ? base : baseRequire.resolve("@vue/compiler-sfc");
      const sfcRequire = createRequire(sfcPath);
      const sfc = sfcRequire(sfcPath);
      const domPath = sfcRequire.resolve("@vue/compiler-dom");
      const dom = sfcRequire(domPath);
      return { sfc, dom };
    } catch {
      // Try the next resolution path.
    }
  }
  try {
    const vuePackage = require.resolve("vue/package.json");
    const nested = createRequire(vuePackage);
    const sfcPath = nested.resolve("@vue/compiler-sfc");
    const sfcRequire = createRequire(sfcPath);
    return { sfc: sfcRequire(sfcPath), dom: sfcRequire(sfcRequire.resolve("@vue/compiler-dom")) };
  } catch {
    return undefined;
  }
}
function loadTypescript(): Any {
  try {
    for (const name of ["typescript", "@typescript/typescript6"]) {
      try {
        const api = require(name);
        if (typeof api.createSourceFile === "function" && api.ScriptTarget && api.ScriptKind)
          return api;
      } catch {}
    }
    return undefined;
  } catch {
    return undefined;
  }
}
const vueCompiler = loadVueCompiler();
const ts = loadTypescript();

function syntax(file: string, text: string) {
  if (!ts) return null;
  const sf = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  // Only serialize tree edges. Parent, symbol and flow links can form cycles.
  const nodes: Any[] = [];
  function encode(node: Any): number {
    const row: Any = {
      kind: node.kind,
      text: node.text,
      operator: node.operator,
      start: node.getStart(sf),
      end: node.end,
    };
    const id = nodes.push(row) - 1;
    const children = new Map<Any, number>();
    ts.forEachChild(node, (child: Any) => {
      children.set(child, encode(child));
    });
    row.children = [...children.values()];
    for (const [key, value] of Object.entries(node)) {
      if (children.has(value)) row[key] = children.get(value);
      if (Array.isArray(value) && value.length && children.has(value[0]))
        row[key] = value.map((v) => children.get(v));
    }
    return id;
  }
  encode(sf);
  return nodes;
}

function invoke({ op, file, text }: Any) {
  switch (op) {
    case "compiler":
      return { vue: !!vueCompiler, kinds: ts?.SyntaxKind };
    case "syntax":
      return syntax(file, text);
    case "sfc": {
      const descriptor = vueCompiler?.sfc.parse(text, { filename: file }).descriptor;
      return {
        template: descriptor?.template,
        scriptSetup: { content: descriptor?.scriptSetup?.content },
        script: { content: descriptor?.script?.content },
      };
    }
    case "template":
      return vueCompiler?.dom.parse(text, { comments: false });
  }
}
for await (const line of createInterface({ input: process.stdin })) {
  try {
    // Transport compiler child lists by index, keeping parser-specific expression
    // trees out of the wire format regardless of template nesting depth.
    const request = JSON.parse(line);
    const result = invoke(request);
    if (request.op !== "sfc" && request.op !== "template") {
      process.stdout.write(JSON.stringify({ result }) + "\n");
      continue;
    }
    const lists: Any[][] = [];
    const root = result?.template?.ast;
    const encode = (key: string, value: Any) => {
      if (key === "ast" && value !== root) return undefined;
      if (key === "children" && Array.isArray(value)) return lists.push(value) - 1;
      return value;
    };
    const row = JSON.stringify({ result }, encode);
    const groups = [];
    for (const list of lists) groups.push(JSON.stringify(list, encode));
    process.stdout.write(`{"row":${row},"lists":[${groups.join(",")}]}\n`);
  } catch (error) {
    process.stdout.write(JSON.stringify({ error: String(error) }) + "\n");
  }
}
