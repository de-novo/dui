// What the page asks its server for while it takes in a message of that server. A message that says
// "something changed" is followed by a request for the change itself, in the same task, its microtasks
// or what they wait for (a digest, an earlier answer); the server that sent the message answers it.
// The address must also be one that this document came from: the page itself, or the folder of a
// script it loaded. Any other request of the page is the application's own and never gets here.
import { putUnits, readUnits, rules } from "../worker-rules.mts";
import { window } from "../host/sandbox.mjs";
import { hostTaskBoundary, hostWork } from "../time/instant-host.mts";
import { network } from "./ledger.mts";
import { signInAttempt } from "./sign-in-attempt.mts";
import {
  RESOURCE_IDLE_MS,
  RESOURCE_TIMEOUT,
  scriptAddresses,
  servedOrigin,
  servedStatistics,
} from "./served-origin.mts";

let takingMessage = false;

/** Runs `take`. What follows from the message ends at the next task boundary. */
export async function takingServerEvent(take: () => void, message: boolean) {
  takingMessage = message;
  try {
    take();
    await hostTaskBoundary();
  } finally {
    takingMessage = false;
  }
}

function belongsToDocument(target: URL): boolean {
  const addresses = [window.document.URL, ...scriptAddresses];
  const paths = addresses.map((address) => new URL(address).pathname);
  putUnits([target.pathname, ...paths].join("\0"));
  return Boolean(rules.dui_exchange_belongs(target.origin === servedOrigin));
}

type Redirect = { location: string; status: number; headers: Headers };
type Facts = { method: string; hasBody: boolean };

/** The server's answer, or null when the request does not follow from a message of the server. */
export function updateAnswer(
  url: string,
  facts: Facts,
  headers: HeadersInit | undefined,
  redirects: number,
): Promise<Response | Redirect> | null {
  const follows = rules.dui_exchange_update(
    signInAttempt.running,
    takingMessage,
    Boolean(servedOrigin),
    facts.method === "GET",
    facts.hasBody,
  );
  if (!follows || !belongsToDocument(new URL(url))) return null;
  servedStatistics.requests += 1;
  return hostWork(readAnswer(url, headers, redirects));
}

// A request carries no session of a real user. A decoded answer drops its encoding and length.
function retained(headers: HeadersInit | undefined, decoded: boolean): Headers {
  const kept = new Headers(headers);
  for (const name of new Headers(kept).keys()) {
    putUnits(name);
    if (!rules.dui_exchange_retains(decoded)) kept.delete(name);
  }
  return kept;
}

/** The address to ask next. It goes through the whole fetch decision again. */
function redirected(location: string, url: string, redirects: number): string {
  const next = new URL(location, url);
  putUnits(`${next.href}\0${url}`);
  const userinfo = Boolean(next.username || next.password);
  const length = rules.dui_exchange_redirect(next.origin === servedOrigin, userinfo, redirects);
  const text = readUnits(rules.dui_exchange_result(), Math.abs(length));
  if (length < 0) throw new TypeError(text);
  return text;
}

async function readAnswer(
  url: string,
  headers: HeadersInit | undefined,
  redirects: number,
): Promise<Response | Redirect> {
  const controller = new AbortController();
  const idle = setTimeout(() => controller.abort(new Error(RESOURCE_TIMEOUT)), RESOURCE_IDLE_MS);
  try {
    const own = retained(headers, false);
    const answer = await fetch(url, {
      signal: controller.signal,
      headers: own,
      cache: "no-store",
      redirect: "manual",
    });
    idle.refresh();
    const location = answer.headers.get("location");
    const action = rules.dui_exchange_action(answer.status, Boolean(location));
    if (action === 0) {
      await answer.body?.cancel();
      const next = redirected(location!, url, redirects);
      return { location: next, status: answer.status, headers: own };
    }
    const parts: Uint8Array[] = [];
    const reader = answer.body?.getReader();
    if (reader) {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        idle.refresh();
        parts.push(value);
      }
    }
    const body = Buffer.concat(parts);
    servedStatistics.bytes += body.byteLength;
    const { status, statusText } = answer;
    const response = new Response(action === 1 ? null : body, {
      status,
      statusText,
      headers: retained(answer.headers, true),
    });
    Object.defineProperty(response, "url", { value: answer.url, configurable: true });
    return response;
  } catch (error) {
    const reason = controller.signal.aborted ? RESOURCE_TIMEOUT : String(error);
    network.failed.push({ url, type: "fetch", source: "local-server", reason });
    throw error;
  } finally {
    clearTimeout(idle);
  }
}
