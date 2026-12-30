// dui lays out what the page came to, and then knows which observed elements have another size than
// their observers were told. It says so on the pipe that the page reads its layouts from.
import { Socket } from "node:net";
import { hasNotice, readFrame } from "../document/mount-handles.mts";
import { rules } from "../worker-rules.mts";

let pipe: Socket | undefined;
let wake: (() => void) | undefined;

/** Listens until `stopListening`. A layout is asked for and read while nobody listens. */
function listen() {
  if (pipe) return void pipe.resume();
  const buffer = Buffer.allocUnsafe(65536);
  pipe = new Socket({
    fd: 0,
    readable: true,
    writable: false,
    // With its own buffer a paused pipe leaves what comes next to the synchronous reader.
    onread: {
      buffer,
      callback(length: number) {
        readFrame(Buffer.from(buffer.subarray(0, length)));
        wake?.();
        return true;
      },
    },
  } as ConstructorParameters<typeof Socket>[0]);
  pipe.on("error", () => {}).unref();
}

/** Resolves when `other` does, or when dui has found an outdated size. */
export async function unlessOutdated(other: Promise<void>): Promise<void> {
  if (hasNotice()) return;
  // What was sent before the last observer went is still to be read.
  if (!pipe && !rules.dui_resize_watches()) return other;
  const outdated = new Promise<void>((resolve) => {
    wake = resolve;
  });
  listen();
  await Promise.race([other, outdated]);
  wake = undefined;
  pipe?.pause();
}
