import { spawn, type ChildProcess } from "node:child_process";
import net from "node:net";

export type DuiOpenServer = {
  child: ChildProcess;
  url: string;
  stop: () => void;
};

async function unusedPort(): Promise<number> {
  const probe = net.createServer();
  await new Promise<void>((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", () => resolve());
  });
  const address = probe.address();
  if (!address || typeof address === "string") throw new Error("could not reserve a loopback port");
  const port = address.port;
  await new Promise<void>((resolve) => probe.close(() => resolve()));
  return port;
}

export async function startDuiOpen(
  binary: string,
  archiveDirs: string | string[],
  env: NodeJS.ProcessEnv = process.env,
): Promise<DuiOpenServer> {
  const port = await unusedPort();
  const child = spawn(binary, ["open", "--no-open", "--port", String(port)].concat(archiveDirs), {
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  let output = "";
  child.stdout?.on("data", (chunk) => {
    output = (output + String(chunk)).slice(-4096);
  });
  child.stderr?.on("data", (chunk) => {
    output = (output + String(chunk)).slice(-4096);
  });
  const url = `http://127.0.0.1:${port}`;
  const deadline = Date.now() + 30_000;
  let exited: number | null = null;
  child.once("exit", (code) => {
    exited = code;
  });
  while (Date.now() < deadline) {
    if (exited !== null) {
      throw new Error(`dui open exited with ${exited}: ${output.trim()}`);
    }
    if (
      await new Promise<boolean>((resolve) => {
        const socket = net.connect(port, "127.0.0.1");
        socket.once("connect", () => {
          socket.end();
          resolve(true);
        });
        socket.once("error", () => resolve(false));
        socket.setTimeout(500, () => {
          socket.destroy();
          resolve(false);
        });
      })
    ) {
      return { child, url, stop: () => child.kill("SIGTERM") };
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  child.kill("SIGTERM");
  throw new Error(`dui open timed out: ${output.trim()}`);
}
