// What the page asks its server for while it takes in a message of that server. A message that says
// "something changed" is followed by a request for the change itself, in the same task, its microtasks
// or what they wait for (a digest, an earlier answer); the server that sent the message answers it.
// The address must also be one that this document came from: the page itself, or the folder of a
// script it loaded. Any other request of the page is the application's own and never gets here.
import { window } from "../host/sandbox.mjs";
import { hostTaskBoundary, hostWork } from "../host/task-boundary.mjs";
import { network } from "./ledger.mjs";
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

const folderOf = (url: URL) => url.pathname.slice(0, url.pathname.lastIndexOf("/") + 1);

function belongsToDocument(target: URL): boolean {
  if (target.pathname === new URL(window.document.URL).pathname) return true;
  const folder = folderOf(target);
  for (const address of scriptAddresses) if (folderOf(new URL(address)) === folder) return true;
  return false;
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
  if (signInAttempt.running) return null;
  if (!takingMessage || !servedOrigin || facts.method !== "GET" || facts.hasBody) return null;
  const target = new URL(url);
  if (target.origin !== servedOrigin || !belongsToDocument(target)) return null;
  servedStatistics.requests += 1;
  return hostWork(readAnswer(url, headers, redirects));
}

const MAX_REDIRECTS = 5;
// The page's own headers and nothing else: no session of a real user goes along.
function pageHeaders(headers: HeadersInit | undefined): Headers {
  const own = new Headers(headers);
  own.delete("cookie");
  return own;
}

async function readAnswer(
  url: string,
  headers: HeadersInit | undefined,
  redirects: number,
): Promise<Response | Redirect> {
  const controller = new AbortController();
  const idle = setTimeout(() => controller.abort(new Error(RESOURCE_TIMEOUT)), RESOURCE_IDLE_MS);
  try {
    const own = pageHeaders(headers);
    const answer = await fetch(url, {
      signal: controller.signal,
      headers: own,
      cache: "no-store",
      redirect: "manual",
    });
    idle.refresh();
    const location = answer.headers.get("location");
    if ([301, 302, 303, 307, 308].includes(answer.status) && location) {
      await answer.body?.cancel();
      const next = new URL(location, url);
      if (next.origin !== servedOrigin || next.username || next.password)
        throw new TypeError("Invalid update redirect");
      if (redirects === MAX_REDIRECTS) throw new TypeError(`${url} redirects too often`);
      next.hash = "";
      // Let the normal fetch decision check the next address, including its declared answer.
      return { location: next.href, status: answer.status, headers: own };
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
    const empty = status === 204 || status === 205 || status === 304;
    const given = new Headers(answer.headers);
    // The body is decoded already.
    given.delete("content-encoding");
    given.delete("content-length");
    const response = new Response(empty ? null : body, { status, statusText, headers: given });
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
