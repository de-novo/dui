// Long-lived official-compiler semantic service for schema-v1 slot overlays.
// The service is JSON-lines over stdin/stdout. It never executes project code and
// all type answers come from the project's installed TypeScript 7 compiler.
import { writeSync } from "node:fs";
import readline from "node:readline";
import {
  capabilities,
  NodeFlags,
  SymbolFlags,
  TypeFlags,
  SignatureKind,
  compilerEvidence,
  compilerProblem,
  discoveryEvidence,
  root,
  sync,
  version,
} from "./semantic/compiler.mjs";
import { spawnSync } from "node:child_process";
import { Handles } from "./semantic/inspect.mts";
import { ProjectSession } from "./semantic/project.mjs";

let handles: Handles | undefined;

function sample() {
  const rss = process.memoryUsage().rss;
  const ps =
    process.platform === "win32"
      ? undefined
      : spawnSync("ps", ["-eo", "pid=,ppid=,rss="], { encoding: "utf8", timeout: 1000 });
  return { rss, processes: ps?.status === 0 ? ps.stdout : undefined };
}

const PROTOCOL = 1;

function send(value: unknown) {
  writeSync(1, JSON.stringify(value) + "\n");
}

let session: ProjectSession | null = null;
let unavailable = compilerProblem;
if (!unavailable) {
  try {
    session = new ProjectSession(new sync.API({ cwd: root }));
  } catch (error) {
    unavailable = `compiler service did not start: ${String(error)}`;
  }
}
send({
  status: unavailable ? "unavailable" : "ready",
  protocol: PROTOCOL,
  reason: unavailable ?? undefined,
  compiler: version ?? null,
  capabilities,
  compilerProvenance: compilerEvidence,
  compilerDiscovery: discoveryEvidence,
  memorySample: sample(),
  enums: { NodeFlags, SymbolFlags, TypeFlags, SignatureKind },
});

function health() {
  return {
    ok: !unavailable,
    compiler: version ?? null,
    capabilities,
    compilerProvenance: compilerEvidence,
    memorySample: sample(),
  };
}

function closeSession() {
  try {
    session?.close();
  } catch {}
}

function answer(request: any) {
  if (request.op === "health") return { status: "ok", health: health() };
  if (!["inspectFiles", "inspectProgramFiles", "query", "call", "finish"].includes(request.op))
    return { status: "error", reason: "unknown operation" };
  if (!session) throw Error(unavailable ?? "compiler service unavailable");
  if (request.op === "call") return { status: "ok", value: handles?.invoke(session, request) };
  if (request.op === "finish") {
    handles = undefined;
    return { status: "ok", memorySample: request.sample ? sample() : null };
  }
  const project = session.open(request);
  if (request.openFiles?.length) session.openExtraFiles(request.openFiles);
  handles = new Handles(project);
  return {
    status: "ok",
    compiler: version,
    compilerProvenance: compilerEvidence,
    memorySample: request.sample ? sample() : null,
  };
}

const lines = readline.createInterface({ input: process.stdin, terminal: false });
lines.on("line", (line) => {
  if (!line.trim()) return;
  let request;
  try {
    request = JSON.parse(line);
  } catch {
    send({ status: "error", reason: "invalid JSON request" });
    return;
  }
  const id = request.id;
  if (request.op === "close") {
    send({ id, status: "ok" });
    closeSession();
    process.exit(0);
  }
  try {
    send({ id, ...answer(request) });
  } catch (error) {
    send({ id, status: "error", reason: String(error) });
  }
});
lines.on("close", closeSession);
