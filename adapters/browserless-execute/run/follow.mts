// Keeps the settled document of a running local server open: the page's own update client gets
// what the server sends, applies it, and every settled change is written as a new result.
import { takeNotice } from "../document/mount-handles.mts";
import { hostObserver } from "../host/observers.mts";
import { out } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { wallClockNow } from "../host/wall-clock.mts";
import { tellSizesAgain } from "../layout/intersection-options.mts";
import { endOpening, forgetPastReads } from "../layout/past-reads.mts";
import {
  connections,
  hasEvents,
  hasQueuedMessage,
  serverLost,
  serverSpoke,
} from "../network/live-connections.mts";
import { serverReturned } from "../network/lost-server.mts";
import { servedStatistics } from "../network/served-origin.mts";
import { failures } from "../report/page-errors.mts";
import { controlStateRevision, scrollStyleRevision } from "../style/cssom-writes.mjs";
import { page, rules } from "../worker-rules.mts";
import { forgetReload, nextDocument } from "./navigation.mts";
import { repairOfOpening } from "./opened-broken.mts";
import { allowChanges, serverReloads, takeWords } from "./opening-words.mts";
import { unlessOutdated } from "./outdated-sizes.mts";
import { needsRenewal } from "./renewal.mts";
import { settleDocument, type Progress } from "./replay-observations.mts";
import { awaitedStart } from "./unstarted.mts";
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
  if (!serverReloads()) forgetReload();
  const elsewhere = nextDocument();
  if (elsewhere) return say({ follow: "reload", ...elsewhere });
  await publish({
    follow: "opened",
    requests: servedStatistics.requests,
    fetchMs: servedStatistics.waitedMs,
  });
  endOpening();
  // What the server said before the page connected reached nobody here.
  if (connections.open > 0) say({ follow: "listens" });
  // A page that worked first takes in the repair itself, and keeps its state, as an open tab does.
  const isRepaired = repairOfOpening();
  const something = () => unlessOutdated(serverSpoke());
  let drawnStyle = NaN;
  let renewal: "memory" | "errors" | undefined;
  for (;;) {
    if (serverLost()) {
      say({ follow: "lost", connections });
      await serverReturned();
      return say({ follow: "reload" });
    }
    // A fresh document cannot replay a message this host already received.
    // Check after the await, in the same turn as the decision to close.
    if (!renewal && (await needsRenewal(something))) renewal = "memory";
    if (renewal && !hasQueuedMessage()) return say({ follow: "reload", because: renewal });
    await something();
    const started = wallClockNow();
    const { waitedMs, requests, scripts } = servedStatistics;
    const failed = failures();
    const outdated = takeNotice();
    // The document has gone on since dui laid it out, so its boxes are not those of now.
    const isSame = !changed && drawnStyle === scrollStyleRevision && !hasEvents();
    changed = false;
    const waited = awaitedStart() !== null;
    const style = scrollStyleRevision;
    const controls = controlStateRevision;
    const open = connections.open;
    const events = hasEvents() || !outdated ? await takeWords() : 0;
    let resized: number | undefined;
    if (outdated) {
      if (!events) {
        say({ follow: "resizes" });
        allowChanges();
      }
      resized = tellSizesAgain(isSame ? outdated.boxes : null);
    }
    if (connections.open > open) say({ follow: "listens" });
    if (serverLost()) continue;
    await settleDocument(progress);
    const facts = {
      events,
      resized,
      requests: servedStatistics.requests - requests,
      connections,
      receivedAt: started,
      applyMs: wallClockNow() - started,
      fetchMs: servedStatistics.waitedMs - waitedMs,
    };
    const next = nextDocument();
    const fails = failures();
    const isRedrawn = changed || style !== scrollStyleRevision || controls !== controlStateRevision;
    // What the card says of the page can be over without another look.
    const begins = waited && awaitedStart() === null;
    const outcome = rules.dui_follow_outcome(
      !!next,
      isRedrawn || begins || resized !== undefined,
      failed.length,
      fails.length,
      fails.every((error, at) => error === failed[at]),
    );
    if (outcome === page.follow.RELOAD) return say({ follow: "reload", ...next, ...facts });
    forgetPastReads();
    changed = false;
    drawnStyle = scrollStyleRevision;
    if (outcome === page.follow.CHANGED) await publish({ follow: "changed", ...facts });
    else say({ follow: "unchanged", ...facts });
    const isNewer = servedStatistics.scripts > scripts;
    if (isNewer && isRepaired(isRedrawn)) renewal = "errors";
  }
}
