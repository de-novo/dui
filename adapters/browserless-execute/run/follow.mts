// Keeps the settled document of a running local server open: the page's own update client gets
// what the server sends, applies it, and every settled change is written as a new result.
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { out } from "../host/options.mjs";
import { window } from "../host/sandbox.mjs";
import { wallClockNow } from "../host/wall-clock.mjs";
import { connections, serverSpoke, takeServerEvents } from "../network/live-connections.mts";
import { servedStatistics } from "../network/served-origin.mts";
import { noteStyleInputChange } from "../time/clock.mjs";
import { settleAgain } from "../time/time-states.mjs";
import { settleDocument } from "./settle.mjs";
import { serverMessage } from "./update-client.mts";

let reloadRequested = false;
export function installReload() {
  const location = Object.getPrototypeOf(idlUtils.implForWrapper(window.location));
  location.reload = () => {
    reloadRequested = true;
  };
}

type Write = (file: string) => Promise<void>;

export async function followServer(progress: object, write: Write) {
  let changed = false;
  let number = 0;
  const observer = new window.MutationObserver(() => {
    changed = true;
  });
  observer.observe(window.document, {
    subtree: true,
    childList: true,
    attributes: true,
    characterData: true,
  });
  const say = (fact: object) => process.stdout.write(`${JSON.stringify(fact)}\n`);
  // A message of the server covers the page: what is below it is not what the source says.
  const publish = async (facts: object) => {
    const reason = serverMessage();
    if (reason !== null) return say({ ...facts, follow: "broken", reason });
    const file = `${out}.${number++}`;
    const started = wallClockNow();
    await write(file);
    say({ result: file, ...facts, reportMs: wallClockNow() - started });
  };
  await publish({
    follow: "opened",
    requests: servedStatistics.requests,
    fetchMs: servedStatistics.waitedMs,
  });
  for (;;) {
    await serverSpoke();
    const started = wallClockNow();
    const { waitedMs, requests } = servedStatistics;
    settleAgain();
    noteStyleInputChange();
    changed = false;
    const events = takeServerEvents();
    await settleDocument(progress);
    const facts = {
      events,
      requests: servedStatistics.requests - requests,
      connections,
      receivedAt: started,
      applyMs: wallClockNow() - started,
      fetchMs: servedStatistics.waitedMs - waitedMs,
    };
    if (reloadRequested) return say({ follow: "reload", ...facts });
    if (changed) await publish({ follow: "changed", ...facts });
    else say({ follow: "unchanged", ...facts });
  }
}
