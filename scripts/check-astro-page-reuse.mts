// Single-page Astro reuse must equal a full warm extract's page, and shared,
// structural, dynamic, markdown, expression, and dist changes must parse again.
import assert from "node:assert/strict";
import { spawn, spawnSync, type ChildProcessWithoutNullStreams } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

const repo = resolve(import.meta.dirname, "..");
const script = join(repo, "adapters/vite/astro-model.mts");
const stage = mkdtempSync(join(tmpdir(), "dui-astro-reuse-"));
const project = join(stage, "project");

function write(relative: string, body: string) {
  const path = join(project, relative);
  mkdirSync(join(path, ".."), { recursive: true });
  writeFileSync(path, body);
}

function html(heading: string, extra: string) {
  return `<!doctype html><html><head><title>Document</title></head><body><main><h1>${heading}</h1>${extra}</main><footer>Shared footer phrase</footer></body></html>`;
}

write("package.json", JSON.stringify({ dependencies: { astro: "^7.0.0" } }));
write(
  "src/layouts/Base.astro",
  "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
);
write(
  "src/pages/index.astro",
  "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n",
);
write(
  "src/pages/blog/index.astro",
  "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
);
write(
  "src/pages/blog/post.astro",
  "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
);
write("src/pages/about.astro", "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n");
write("src/pages/[slug].astro", "<h1>Dynamic title</h1>\n");
write("src/pages/notes.md", "# Notes heading\n");
write("src/styles/site.css", "body { color: #111; }\n");
write("dist/index.html", html("Mingalaba", '<a href="/blog">Blog</a>'));
write("dist/blog/index.html", html("Blog index", '<a href="/blog/post">Post</a>'));
write("dist/blog/post/index.html", html("Post title", "<p>Post body</p>"));
write("dist/about/index.html", html("About title", ""));

type Extract = {
  mode: string;
  empty?: boolean;
  error?: string;
  model?: { files: { path: string }[] };
  parsedFiles: string[];
  reusedFiles: string[];
  component?: { root?: unknown };
  sourceState: {
    files: Record<string, { sha256: string }>;
    reuse?: { clean: boolean; routes: { route: string }[] };
  };
};

function run(args: string[]): Extract {
  const result = spawnSync(
    process.execPath,
    ["--experimental-strip-types", script, project, ...args],
    { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
  );
  assert.equal(result.status, 0, result.stderr || result.stdout);
  return JSON.parse(result.stdout) as Extract;
}

const cold = run([]);
assert.equal(cold.mode, "full");
assert.deepEqual(cold.reusedFiles, []);
assert.equal(cold.sourceState.reuse?.clean, true);
assert.deepEqual(
  cold.sourceState.reuse?.routes.map((route) => route.route),
  ["/", "/about", "/blog", "/blog/post"],
);
const statePath = join(stage, "state.json");
writeFileSync(statePath, JSON.stringify(cold.sourceState));
const again = run([statePath]);
assert.deepEqual(again.model, cold.model);
assert.deepEqual(again.sourceState.files, cold.sourceState.files);
assert.deepEqual(again.sourceState.reuse, cold.sourceState.reuse);

const index = "src/pages/index.astro";
const originalIndex = "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n";
write(index, originalIndex.replace("Mingalaba", "Mingalaba saved"));
const page = run(["--reuse", "--changed", index, statePath]);
assert.equal(page.mode, "incremental");
assert.equal(page.empty, false);
assert.deepEqual(page.parsedFiles, ["dist/index.html", index]);
assert.ok(page.reusedFiles.includes("src/pages/blog/post.astro"));
assert.ok(page.reusedFiles.includes("dist/blog/post/index.html"));
assert.ok(!page.reusedFiles.includes(index));
assert.ok(!page.reusedFiles.includes("dist/index.html"));
assert.equal(page.sourceState.files[index].sha256, cold.sourceState.files[index].sha256);
assert.match(JSON.stringify(page.component), /Mingalaba saved/);
const warm = run([statePath]);
assert.equal(warm.mode, "full");
assert.match(JSON.stringify(warm.model), /Mingalaba saved/);
assert.match(JSON.stringify(warm.model), /Post title/);

function assertFull(changed: string) {
  const extracted = run(["--reuse", "--changed", changed, statePath]);
  assert.equal(extracted.mode, "full", changed);
  assert.deepEqual(extracted.reusedFiles, []);
  const full = run([statePath]);
  assert.deepEqual(extracted.model, full.model);
  return extracted;
}

write(
  "src/layouts/Base.astro",
  "<html><body><main><slot /></main><footer>Shared footer changed</footer></body></html>\n",
);
const layout = assertFull("src/layouts/Base.astro");
assert.match(JSON.stringify(layout.model), /Shared footer changed/);
assert.doesNotMatch(JSON.stringify(layout.model), /Shared footer phrase/);
write(
  "src/layouts/Base.astro",
  "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
);

write(
  "src/pages/blog/post.astro",
  "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p><p>Extra paragraph</p></Base>\n",
);
const structural = assertFull("src/pages/blog/post.astro");
assert.match(JSON.stringify(structural.model), /intentionally hidden/);
write(
  "src/pages/blog/post.astro",
  "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
);

write("src/pages/about.astro", "---\nconst title = \"About renamed\";\n---\n<h1>{title}</h1>\n");
const expression = assertFull("src/pages/about.astro");
assert.match(JSON.stringify(expression.model), /intentionally hidden/);
assert.doesNotMatch(JSON.stringify(expression.model), /About renamed/);
write("src/pages/about.astro", "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n");

write("src/pages/[slug].astro", "<h1>Dynamic renamed</h1>\n");
assertFull("src/pages/[slug].astro");
write("src/pages/[slug].astro", "<h1>Dynamic title</h1>\n");

write("src/pages/notes.md", "# Notes changed\n");
assertFull("src/pages/notes.md");
write("src/pages/notes.md", "# Notes heading\n");

write("src/styles/site.css", "body { color: #222; }\n");
const css = run(["--reuse", "--changed", "src/styles/site.css", statePath]);
assert.equal(css.mode, "incremental");
assert.equal(css.empty, true);
assert.deepEqual(css.parsedFiles, []);
assert.equal(css.sourceState.files[index].sha256, cold.sourceState.files[index].sha256);
const untouched = run(["--reuse", "--changed=", statePath]);
assert.equal(untouched.mode, "incremental");
assert.equal(untouched.empty, true);

write(
  "src/pages/index.astro",
  "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Journal</a></Base>\n",
);
write(
  "src/pages/blog/index.astro",
  "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Entry</a></Base>\n",
);
assertFull("src/pages/index.astro,src/pages/blog/index.astro");
write(index, originalIndex);
write(
  "src/pages/blog/index.astro",
  "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
);

write("dist/blog/post/index.html", html("Post rebuilt", "<p>Post body</p>"));
const rebuilt = run(["--reuse", "--changed", "dist/blog/post/index.html", statePath]);
assert.equal(rebuilt.mode, "full");
assert.deepEqual(rebuilt.reusedFiles, []);
assert.match(JSON.stringify(rebuilt.model), /Post rebuilt/);
assert.doesNotMatch(JSON.stringify(rebuilt.model), /Post title/);
const listedEmpty = run(["--reuse", "--changed=", statePath]);
assert.equal(listedEmpty.mode, "full");
assert.match(JSON.stringify(listedEmpty.model), /Post rebuilt/);

const worker: ChildProcessWithoutNullStreams = spawn(
  process.execPath,
  ["--experimental-strip-types", script, "--worker"],
  { stdio: ["pipe", "pipe", "pipe"] },
);
const lines = createInterface({ input: worker.stdout });
const pending: ((value: Extract) => void)[] = [];
lines.on("line", (line) => {
  const resolve = pending.shift();
  if (resolve) resolve(JSON.parse(line) as Extract);
});
function ask(request: unknown): Promise<Extract> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("astro worker timed out")), 20_000);
    pending.push((value) => {
      clearTimeout(timer);
      resolve(value);
    });
    worker.stdin.write(`${JSON.stringify(request)}\n`, (error) => {
      if (error) reject(error);
    });
  });
}
write("dist/blog/post/index.html", html("Post title", "<p>Post body</p>"));
const first = await ask({
  project,
  state: cold.sourceState,
  reuse: true,
  changed: ["src/styles/site.css"],
});
write("dist/blog/post/index.html", html("Post rebuilt", "<p>Post body</p>"));
const second = await ask({
  project,
  state: cold.sourceState,
  reuse: true,
  changed: ["dist/blog/post/index.html"],
});
worker.kill();
assert.equal(first.mode, "incremental");
assert.equal(first.empty, true);
assert.equal(second.mode, "full");
assert.match(JSON.stringify(second.model), /Post rebuilt/);

rmSync(stage, { recursive: true, force: true });
console.log("astro page reuse ok");
