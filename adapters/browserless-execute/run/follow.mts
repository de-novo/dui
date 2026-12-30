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
  hasOnlyRefusals,
  hasQueuedMessage,
  serverLost,
  serverSpoke,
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
import { unlessOutdated } from "./outdated-sizes.mts";
import { needsRenewal } from "./renewal.mts";
import { settleDocument, type Progress } from "./replay-observations.mts";
import { serverMessage } from "./update-client.mts";

type Write = (file: string) => Promise<void>;

// How long a server may be silent before an empty page counts as one, and how long it is heard at all.
const SILENCE_MS = 1000;
const HEARD_MS = 5000;
const UNSEEN = "script, style, template, noscript, [hidden]";
const DRAWN = "img, svg, canvas, video, iframe, input, textarea, select";

function showsNothing(): boolean {
  const { body } = window.document;
  const all: any[] = body ? [body, ...body.querySelectorAll("*")] : [];
  const isText = (node: any) => node.nodeType === 3 && node.data.trim() !== "";
  return !all.some(
    (one) => (one.matches(DRAWN) || [...one.childNodes].some(isText)) && !one.closest(UNSEEN),
  );
}

/**
 * Lets a page that is loaded once, and shows nothing yet, take in what its server sends. A client
 * can wait for that before it draws: `next dev` sends a missing page empty and the rest of its data
 * over the connection. A page that shows something is not changed by the server's news. No message can
 * make this page ask for a document: a reload is only noted and ends this, and its requests wait.
 */
export async function hearServer(progress: Progress) {
  const started = wallClockNow();
  while (connections.opened && showsNothing() && wallClockNow() - started < HEARD_MS) {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const silence = new Promise<boolean>((resolve) => {
      timer = setTimeout(() => resolve(true), SILENCE_MS);
    });
    const isSilent = await Promise.race([serverSpoke().then(() => false), silence]);
    clearTimeout(timer);
    if (isSilent) return;
    settleAgain();
    noteStyleInputChange();
    await takeServerEvents(false);
    if (nextDocument()) return;
    await settleDocument(progress);
  }
}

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
  const something = () => unlessOutdated(serverSpoke());
  let drawnStyle = NaN;
  let renewal: "memory" | "errors" | undefined;
  for (;;) {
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
    const isTold = hasEvents() || !outdated;
    // The caller makes room before the page takes the change in. From here to the next result the
    // page computes, and whoever reads this limits that.
    const refused = hasEvents() && hasOnlyRefusals();
    say({ follow: isTold ? "heard" : "resizes", ...(refused && { refused }) });
    settleAgain();
    allowAnimationsAgain();
    noteStyleInputChange();
    changed = false;
    const style = scrollStyleRevision;
    const controls = controlStateRevision;
    const open = connections.open;
    const events = isTold ? await takeServerEvents() : 0;
    const resized = outdated ? tellSizesAgain(isSame ? outdated.boxes : null) : undefined;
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
    const outcome = rules.dui_follow_outcome(
      !!next,
      isRedrawn || resized !== undefined,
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
