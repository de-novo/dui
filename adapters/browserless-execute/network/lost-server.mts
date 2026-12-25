// A followed page whose server is gone shows what was true before. The reactions of the page to a
// lost connection are left alone: its waiting times are virtual here, so it would try again without
// a pause, give up at once, or load a page that nobody serves. What the server did in the
// meantime is unknown, so the page is opened afresh when it answers again.
import net from "node:net";
import { servedOrigin } from "./served-origin.mts";

const PAUSE_MS = 500;

// A server that is called `localhost` can come back at the other address of this computer. Whoever
// opens the page afresh decides which one is meant.
function addresses(hostname: string): string[] {
  return hostname === "localhost" ? ["127.0.0.1", "::1"] : [hostname.replace(/^\[|\]$/g, "")];
}

/** Whether somebody listens at `host`. Nothing is asked. */
function listens(host: string, port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = net.connect({ host, port });
    const answer = (heard: boolean) => {
      socket.destroy();
      resolve(heard);
    };
    socket.setTimeout(PAUSE_MS, () => answer(false));
    socket.once("connect", () => answer(true));
    socket.once("error", () => answer(false));
  });
}

/** Resolves when the server can be reached again. It gets a moment first: a restart closes, then listens. */
export async function serverReturned(): Promise<void> {
  const { hostname, port } = new URL(servedOrigin!);
  const at = addresses(hostname);
  let heard: boolean[];
  do {
    await new Promise((resolve) => setTimeout(resolve, PAUSE_MS));
    heard = await Promise.all(at.map((host) => listens(host, Number(port) || 80)));
  } while (!heard.includes(true));
}
