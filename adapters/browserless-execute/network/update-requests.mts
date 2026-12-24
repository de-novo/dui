// What the page asks its server for while it takes in a message of that server. A message that says
// "something changed" is followed by a request for the change itself, in the same task, its microtasks
// or what they wait for (a digest, an earlier answer); the server that sent the message answers it.
// Any other request of the page is the application's own and never gets here.
import { hostTaskBoundary, hostWork } from '../host/task-boundary.mjs';
import { servedOrigin, servedStatistics } from './served-origin.mts';

let takingMessage = false;

/** Runs `take`. What follows from the message ends at the next task boundary. */
export function takingServerMessage(take: () => void) {
  takingMessage = true;
  try {
    take();
  } finally {
    void hostTaskBoundary().then(() => { takingMessage = false; });
  }
}

type Facts = { method: string; hasBody: boolean };

/** The server's answer, or null when the request does not follow from a message of the server. */
export function updateAnswer(url: string, facts: Facts, headers: HeadersInit | undefined): Promise<Response> | null {
  if (!takingMessage || !servedOrigin || new URL(url).origin !== servedOrigin) return null;
  if (facts.method !== 'GET' || facts.hasBody) return null;
  servedStatistics.requests += 1;
  return hostWork(readAnswer(url, headers)) as Promise<Response>;
}

async function readAnswer(url: string, headers: HeadersInit | undefined): Promise<Response> {
  const answer = await fetch(url, { headers, cache: 'no-store' });
  const body = await answer.arrayBuffer();
  servedStatistics.bytes += body.byteLength;
  const { status, statusText } = answer;
  const empty = status === 204 || status === 205 || status === 304;
  const given = new Headers(answer.headers);
  // The body is decoded already.
  given.delete('content-encoding');
  given.delete('content-length');
  const response = new Response(empty ? null : body, { status, statusText, headers: given });
  Object.defineProperty(response, 'redirected', { value: answer.redirected });
  Object.defineProperty(response, 'url', { value: answer.url, configurable: true });
  return response;
}
