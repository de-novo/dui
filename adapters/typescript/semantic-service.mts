// Private JSON-lines binding. Only Node can load the project's sync API and
// retain live compiler handles. The Rust oracle drives the session protocol.
import { writeSync } from "node:fs";
import readline from "node:readline";
import {
  NodeFlags,
  SymbolFlags,
  TypeFlags,
  SignatureKind,
  probe,
  root,
  sync,
} from "./semantic/compiler.mjs";
import { Handles } from "./semantic/inspect.mts";
import { ProjectSession } from "./semantic/project.mjs";

let handles: Handles | undefined;
let session: ProjectSession | undefined;

function send(value: unknown) {
  writeSync(1, JSON.stringify(value) + "\n");
}

function closeSession() {
  try {
    session?.close();
  } catch {}
}

send({
  probe: probe(JSON.parse(process.argv[4])),
  enums: { NodeFlags, SymbolFlags, TypeFlags, SignatureKind },
});

function invoke(request: any) {
  switch (request.op) {
    case "start":
      session = new ProjectSession(new sync.API({ cwd: root }));
      break;
    case "open": {
      const project = session!.open(request);
      handles = new Handles(project);
      return request.openFiles?.map((path: string) => Boolean(project.program.getSourceFile(path)));
    }
    case "extra":
      session!.openExtraFiles(request.params);
      break;
    case "call":
      return handles?.invoke(session!, request);
    case "finish":
      handles = undefined;
      break;
    case "close":
      closeSession();
      process.exit(0);
  }
}

const lines = readline.createInterface({ input: process.stdin, terminal: false });
lines.on("line", (line) => {
  const request = JSON.parse(line);
  try {
    const value = invoke(request);
    send({ id: request.id, value, rss: request.sample ? process.memoryUsage().rss : undefined });
  } catch (error) {
    send({ id: request.id, error: String(error) });
  }
});
lines.on("close", closeSession);
