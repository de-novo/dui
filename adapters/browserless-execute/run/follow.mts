// Keeps the settled document of a running local server open: the page's own update client gets
// what the server sends, applies it, and every settled change is written as a new result.
import { hostObserver } from "../host/observers.mts";
import { out } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { wallClockNow } from "../host/wall-clock.mts";
import { endOpening, forgetPastReads } from "../layout/past-reads.mts";
import {
  connections,
  hasQueuedMessage,
  serverLost,
  serverSpoke,
  serverSpokeWithin,
  takeServerEvents,
} from "../network/live-connections.mts";
import { serverReturned } from "../network/lost-server.mts";
import { servedStatistics } from "../network/served-origin.mts";
import { failures } from "../report/page-errors.mts";
import { controlStateRevision, scrollStyleRevision } from "../style/cssom-writes.mjs";
import { noteStyleInputChange } from "../time/instant-host.mts";
import { allowAnimationsAgain } from "../time/opacity.mts";
import { settleAgain } from "../time/time-states.mts";
import { page, rules } from "../worker-rules.mts";
import { forgetReload, nextDocument } from "./navigation.mts";
import { repairOfOpening } from "./opened-broken.mts";
import { needsRenewal } from "./renewal.mts";
import { settleDocument, type Progress } from "./replay-observations.mts";
import { serverMessage } from "./update-client.mts";

type Write = (file: string) => Promise<void>;

export async function followServer(progress: Progress, write: Write) {
  let changed = false;
  let number = 0;
  const observer = hostObserver(window, () => {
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
  endOpening();
  // A page that worked first takes in the repair itself, and keeps its state, as an open tab does.
  const isRepaired = repairOfOpening();
  let renewal: "memory" | "errors" | undefined;
  for (;;) {
    // A fresh document cannot replay a message this host already received.
    // Check after the await, in the same turn as the decision to close.
    if (!renewal && (await needsRenewal(serverSpoke))) renewal = "memory";
    if (renewal && !hasQueuedMessage()) return say({ follow: "reload", because: renewal });
    await serverSpoke();
    // The caller makes room before the page takes the change in. From here to the next result the
    // page computes, and whoever reads this limits that.
    say({ follow: "heard" });
    const started = wallClockNow();
    const { waitedMs, requests, scripts } = servedStatistics;
    const failed = failures();
    changed = false;
    const style = scrollStyleRevision;
    const controls = controlStateRevision;
    let events = 0;
    let outcome: number;
    let next: ReturnType<typeof nextDocument>;
    let isRedrawn: boolean;
    // Rust decides how long a changed page waits for the rest of its change.
    for (let first = true; ; first = false) {
      settleAgain();
      allowAnimationsAgain();
      noteStyleInputChange();
      const open = connections.open;
      rules.dui_held_takes(first);
      events += await takeServerEvents();
      // What the server said before that reached nobody here.
      if (connections.open > open) say({ follow: "listens" });
      if (serverLost()) {
        say({ follow: "lost", events, connections });
        await serverReturned();
        return say({ follow: "reload" });
      }
      await settleDocument(progress);
      next = nextDocument();
      const fails = failures();
      isRedrawn = changed || style !== scrollStyleRevision || controls !== controlStateRevision;
      outcome = rules.dui_follow_outcome(
        !!next,
        isRedrawn,
        failed.length,
        fails.length,
        fails.every((error, at) => error === failed[at]),
      );
      const patience = rules.dui_held_wait(outcome === page.follow.CHANGED);
      if (!patience) break;
      const since = wallClockNow();
      const answered = await serverSpokeWithin(patience);
      rules.dui_held_waited(answered, wallClockNow() - since);
      if (!answered) break;
      // Without this the picture would count as older than the answer in it.
      say({ follow: "heard" });
    }
    const facts = {
      events,
      requests: servedStatistics.requests - requests,
      connections,
      receivedAt: started,
      applyMs: wallClockNow() - started,
      fetchMs: servedStatistics.waitedMs - waitedMs,
      heldMs: rules.dui_held_ms(),
      heldFor: page.held[rules.dui_held_reason()],
    };
    if (outcome === page.follow.RELOAD) return say({ follow: "reload", ...next, ...facts });
    forgetPastReads();
    if (outcome === page.follow.CHANGED) {
      await publish({ follow: "changed", ...facts });
      rules.dui_held_published(hasQueuedMessage());
    } else say({ follow: "unchanged", ...facts });
    const isNewer = servedStatistics.scripts > scripts;
    if (isNewer && isRepaired(isRedrawn)) renewal = "errors";
  }
}
