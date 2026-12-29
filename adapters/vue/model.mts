// Holds the project's own Vue compiler, which only Node can load. Rust selects the sources and
// reads the model from what it answers (`crates/dui/src/vue`).
import { createRequire } from "node:module";
import { join } from "node:path";
import { createInterface } from "node:readline";

type Any = any;

const app = createRequire(join(process.argv[2], "package.json"));

/** The compiler that the project has itself, or the one of its Vite plugin or of Vue. */
function load(): { sfc: Any; dom: Any } | undefined {
  for (const owner of [undefined, "@vitejs/plugin-vue", "vue/package.json"]) {
    try {
      const start = owner ? createRequire(app.resolve(owner)) : app;
      const entry = start.resolve("@vue/compiler-sfc");
      const own = createRequire(entry);
      return { sfc: own(entry), dom: own("@vue/compiler-dom") };
    } catch {
      // Not installed for this owner.
    }
  }
  return undefined;
}
const compiler = load();

function parse({ op, file, text }: { op: string; file: string; text: string }): Any {
  if (op === "template") return compiler?.dom.parse(text, { comments: false });
  const descriptor = compiler?.sfc.parse(text, { filename: file }).descriptor;
  return {
    template: descriptor?.template,
    scriptSetup: { content: descriptor?.scriptSetup?.content },
    script: { content: descriptor?.script?.content },
  };
}

/**
 * Child lists travel by index. This keeps the expression trees of the parser out of the answer and
 * its depth independent of the template.
 */
function answer(result: Any): string {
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
  return `{"row":${row},"lists":[${groups.join(",")}]}`;
}

process.stdout.write(JSON.stringify({ vue: compiler !== undefined }) + "\n");
for await (const line of createInterface({ input: process.stdin })) {
  let reply;
  try {
    reply = answer(parse(JSON.parse(line)));
  } catch (error) {
    reply = JSON.stringify({ error: String(error) });
  }
  process.stdout.write(reply + "\n");
}
