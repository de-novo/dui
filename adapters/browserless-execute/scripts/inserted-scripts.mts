// Script elements that a script puts into the document (HTML, "prepare the script element").
// An external one runs as a task of its own, in the order of insertion, and then fires `load`,
// or `error` when it could not be fetched. An inline module runs as a task too.
// A script whose answer this runtime does not know fires neither.
import { window } from "../host/sandbox.mjs";
import { errors, serializeError } from "../host/error-handles.mts";
import { hostWork } from "../host/task-boundary.mjs";

const newTask = () =>
  new Promise<void>((resolve) => {
    setImmediate(resolve);
  });
let queue: Promise<void> = Promise.resolve();

export type ScriptOutcome = "ran" | "failed" | "unknown";

/** Queues the execution of `script`; `run` says what came of its fetch. */
export function runInsertedScript(
  script: Element,
  run: () => ScriptOutcome | Promise<ScriptOutcome>,
) {
  queue = queue.then(async () => {
    await newTask();
    let outcome: ScriptOutcome = "ran";
    try {
      outcome = await run();
    } catch (error) {
      errors.push(serializeError(error, { type: "script-error" }));
    }
    await newTask();
    if (outcome === "unknown" || (outcome === "ran" && !script.hasAttribute("src"))) return;
    script.dispatchEvent(new window.Event(outcome === "ran" ? "load" : "error"));
    await newTask();
  });
  hostWork(queue);
}
