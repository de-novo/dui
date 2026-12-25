// A worker that is started before its page is known. It loads what does not depend on a page: the
// facts about the window first (the DOM engine keeps what it finds when it loads), then the engine
// and its libraries. One line on standard input then gives the page: the worker's arguments, its
// working folder and its home folder. From there it runs the worker entry exactly as a worker
// started with those arguments: every module of ours loads after the line, as it would.
// Only that one line is read; the rest of standard input stays for the page (the measurements of a
// resize). When standard input ends before a line, there is no page and the worker ends.
import "../style/window-facts/environment.mts";
import "jsdom";
import { readSync } from "node:fs";

interface Page {
  argv: string[];
  cwd: string;
  home: string;
}

function readLine(): string | undefined {
  const bytes: number[] = [];
  const one = Buffer.alloc(1);
  for (;;) {
    let read: number;
    try {
      read = readSync(0, one, 0, 1, null);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "EAGAIN") continue;
      throw error;
    }
    if (read === 0) return undefined;
    if (one[0] === 0x0a) return Buffer.from(bytes).toString("utf8");
    bytes.push(one[0]);
  }
}

const line = readLine();
if (line === undefined) process.exit(0);
const page = JSON.parse(line) as Page;
const entry = new URL("./worker.js", import.meta.url);
process.argv = [process.argv[0], entry.pathname, ...page.argv];
process.chdir(page.cwd);
process.env.HOME = page.home;
await import(entry.href);
