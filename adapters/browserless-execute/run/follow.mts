// Keeps the settled document of a running local server open: the page's own update client gets
// what the server sends, applies it, and every settled change is written as a new result.
import { fstatSync } from "node:fs";
import { out } from "../host/options.mjs";
import { window } from "../host/sandbox.mjs";
import { wallClockNow } from "../host/wall-clock.mjs";
import {
  connections,
  serverLost,
  serverSpoke,
  takeServerEvents,
} from "../network/live-connections.mts";
import { serverReturned } from "../network/lost-server.mts";
import { servedStatistics } from "../network/served-origin.mts";
import { failures } from "../report/page-errors.mts";
import { noteStyleInputChange } from "../time/clock.mjs";
import { allowAnimationsAgain } from "../time/script-animations.mjs";
import { settleAgain } from "../time/time-states.mjs";
import { forgetReload, nextDocument } from "./navigation.mts";
import { repairOfOpening } from "./opened-broken.mts";
import { needsRenewal } from "./renewal.mts";
import { settleDocument } from "./settle.mjs";
import { serverMessage } from "./update-client.mts";

type Write = (file: string) => Promise<void>;

/**
 * The caller holds the other end of a pipe: nobody reads the page's facts once it is closed. The
 * wait for that alone does not keep a page open that nothing can change any more.
 */
function endWithCaller() {
  const input = fstatSync(0);
  if (!input.isFIFO() && !input.isSocket()) return;
  process.stdin.on("end", () => process.exit()).resume();
  process.stdin.unref();
}

export async function followServer(progress: object, write: Write) {
  endWithCaller();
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
  forgetReload();
  const elsewhere = nextDocument();
  if (elsewhere) return say({ follow: "reload", ...elsewhere });
  await publish({
    follow: "opened",
    requests: servedStatistics.requests,
    fetchMs: servedStatistics.waitedMs,
  });
  // A page that worked first takes in the repair itself, and keeps its state, as an open tab does.
  const isRepaired = repairOfOpening();
  for (;;) {
    // The caller keeps the picture: the new page shows the same.
    if (await needsRenewal(serverSpoke)) return say({ follow: "reload", because: "memory" });
    await serverSpoke();
    // The caller makes room before the page takes the change in.
    say({ follow: "heard" });
    const started = wallClockNow();
    const { waitedMs, requests, scripts } = servedStatistics;
    const failed = failures();
    settleAgain();
    allowAnimationsAgain();
    noteStyleInputChange();
    changed = false;
    const open = connections.open;
    const events = takeServerEvents();
    // What the server said before that reached nobody here.
    if (connections.open > open) say({ follow: "listens" });
    if (serverLost()) {
      say({ follow: "lost", events, connections });
      await serverReturned();
      return say({ follow: "reload" });
    }
    await settleDocument(progress);
    const facts = {
      events,
      requests: servedStatistics.requests - requests,
      connections,
      receivedAt: started,
      applyMs: wallClockNow() - started,
      fetchMs: servedStatistics.waitedMs - waitedMs,
    };
    const next = nextDocument();
    if (next) return say({ follow: "reload", ...next, ...facts });
    // An error, or the end of one, is news also where the page looks the same.
    const fails = failures();
    const isRedrawn = changed;
    changed ||= fails.length !== failed.length || fails.some((error, at) => error !== failed[at]);
    if (changed) await publish({ follow: "changed", ...facts });
    else say({ follow: "unchanged", ...facts });
    const isNewer = servedStatistics.scripts > scripts;
    if (isNewer && isRepaired(isRedrawn)) return say({ follow: "reload", because: "errors" });
  }
}
