// Serve a staged esbuild project's own output, including browser-history routes.
import { createRequire } from "node:module";
import { join } from "node:path";
const root = process.argv[2];
const { context } = createRequire(join(root, "package.json"))("esbuild");
const server = await context({ absWorkingDir: root, write: false });
await server.serve({
  host: "127.0.0.1",
  port: Number(process.env.PORT),
  servedir: join(root, "dist"),
  fallback: join(root, "dist/index.html"),
});
