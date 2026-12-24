// Leaving with step C: `node:url`. URL and URLSearchParams are those of whatwg-url, the package
// jsdom uses (it leaves with step E); the file functions follow Node's POSIX rules.
import { withAbsent } from "./host.cts";
// whatwg-url needs the text classes while it loads.
require("./text.cts");
// whatwg-url ships no types; its two classes are those of the web platform.
const { URL, URLSearchParams } = require("whatwg-url") as {
  URL: typeof globalThis.URL;
  URLSearchParams: typeof globalThis.URLSearchParams;
};
type URL = globalThis.URL;

function fileURLToPath(url: string | URL): string {
  const parsed = typeof url === "string" ? new URL(url) : url;
  if (parsed.protocol !== "file:") throw new TypeError("The URL must be of scheme file");
  if (parsed.hostname !== "" && parsed.hostname !== "localhost")
    throw new TypeError('File URL host must be "localhost" or empty on darwin');
  if (/%2f/i.test(parsed.pathname))
    throw new TypeError("File URL path must not include encoded / characters");
  return decodeURIComponent(parsed.pathname);
}

function pathToFileURL(path: string): URL {
  const absolute = path.startsWith("/") ? path : `${globalThis.process.cwd()}/${path}`;
  const url = new URL("file://");
  url.pathname = absolute
    .replace(/%/g, "%25")
    .replace(/\\/g, "%5C")
    .replace(/\n/g, "%0A")
    .replace(/\r/g, "%0D")
    .replace(/\t/g, "%09");
  if (path.endsWith("/") && !url.pathname.endsWith("/")) url.pathname += "/";
  return url;
}

const exported = withAbsent("url", { URL, URLSearchParams, fileURLToPath, pathToFileURL });
export = exported;
