// A followed page whose server is gone shows what was true before. The reactions of the page to a
// lost connection are left alone: its waiting times are virtual here, so it would try again without
// a pause, give up at once, or load a page that nobody serves. What the server did in the
// meantime is unknown, so the page is opened afresh when it answers again.
import net from "node:net";
import { servedOrigin } from "./served-origin.mts";

const PAUSE_MS = 500;

/** Whether somebody listens at the address of the server. Nothing is asked. */
function listens(): Promise<boolean> {
  const { hostname, port } = new URL(servedOrigin!);
  return new Promise((resolve) => {
    const socket = net.connect({
      host: hostname.replace(/^\[|\]$/g, ""),
      port: Number(port) || 80,
    });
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
  do {
    await new Promise((resolve) => setTimeout(resolve, PAUSE_MS));
  } while (!(await listens()));
}
