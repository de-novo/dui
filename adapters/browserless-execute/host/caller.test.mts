// A page that is loaded once ends when its caller is gone, also when it computes without an end.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import type { AddressInfo, Socket } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

test("a page without a server ends with its caller", { timeout: 20000 }, async (context) => {
  const root = mkdtempSync(path.join(tmpdir(), "dui-caller-test-"));
  context.after(() => rmSync(root, { recursive: true, force: true }));
  const html = path.join(root, "index.html");
  writeFileSync(html, "<!doctype html><script>for (;;);</script>");
  writeFileSync(path.join(root, "state.json"), "{}");
  // The worker holds this connection for as long as it lives.
  const lifeline = createServer();
  context.after(() => lifeline.close());
  await new Promise<void>((resolve) => lifeline.listen(0, "127.0.0.1", resolve));
  const { port } = lifeline.address() as AddressInfo;
  const hold = `import net from 'node:net'; await new Promise((go) => {
    const line = net.connect(${port}, '127.0.0.1', () => line.write(String(process.pid), go)); });`;
  const args = [
    "--experimental-vm-modules",
    "--import",
    `data:text/javascript,${encodeURIComponent(hold)}`,
    fileURLToPath(new URL("../worker.mjs", import.meta.url)),
    `--html ${html} --root ${root} --document-scripts`.split(" "),
    ["--state-json", path.join(root, "state.json"), "--out", path.join(root, "out.json")],
  ].flat();
  const start = `require("node:child_process").spawn(process.execPath, ${JSON.stringify(args)},
    { stdio: "ignore" }); setInterval(() => {}, 1000);`;
  const caller = spawn(process.execPath, ["-e", start], { stdio: "ignore" });
  const line = await new Promise<Socket>((resolve) => lifeline.once("connection", resolve));
  const ended = new Promise((resolve) => line.once("close", resolve).on("error", () => {}));
  const worker = Number(await new Promise((resolve) => line.once("data", resolve)));
  context.after(() => {
    try {
      process.kill(worker, "SIGKILL");
    } catch {
      // It ended.
    }
  });
  // By now it computes: a page that starts would have ended for another reason.
  await new Promise((resolve) => setTimeout(resolve, 1500));
  assert.equal(line.destroyed, false, "the page ended before its caller");
  caller.kill("SIGKILL");
  await ended;
});
