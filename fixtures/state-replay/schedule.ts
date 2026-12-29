// The client's last result selects its next action. All payloads are
// synthetic and only observed outcomes are rendered.
const catalog = document.querySelector("main")!;
const output = document.createElement("output");
output.id = "result";
catalog.append(output);
function log(word: string) {
  output.textContent = [output.textContent, word].filter(Boolean).join(" ");
}
function offer(id: string, run: () => void) {
  const button = document.createElement("button");
  button.id = id;
  button.textContent = id;
  button.onclick = () => {
    catalog.replaceChildren(output);
    run();
  };
  catalog.append(button);
}

async function start() {
  const request = new AbortController();
  const expired = fetch("/old", { signal: request.signal });
  let ticks = 0;
  const timer = setInterval(() => {
    log("tick");
    if (++ticks !== 2) return;
    clearInterval(timer);
    setTimeout(() => {
      log("timeout");
      request.abort();
    }, 2);
  }, 5);
  try {
    await expired;
    log("unexpected");
    return;
  } catch (error) {
    if ((error as Error).name !== "AbortError") throw error;
    log("abort");
  }
  if (!(await fetch("/retry")).ok) return;
  log("retry");
  let last = "";
  await Promise.all(
    ["left", "right"].map(async (side) => {
      if (!(await fetch("/" + side)).ok) throw new Error("unavailable");
      last = side;
      log(side);
    }),
  );
  offer("inspect-" + last, () => log(last));
  offer("listen", listen);
}

function listen() {
  const feed = new EventSource("/feed");
  feed.onopen = () => log("feed");
  feed.onerror = () => log("offline");
  feed.onmessage = (event) => {
    if (event.data === "feed-sample-marker") log("news");
    if (event.data === "recovery-sample-marker") {
      log("restored");
      feed.close();
      updates(false);
    }
    if (event.data === "cancelled-sample-marker") log("unexpected");
  };
}
function updates(recovered: boolean) {
  const url = new URL("/updates", location.href);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  const connection = new WebSocket(url);
  connection.onopen = () => log("socket");
  connection.onmessage = (event) => {
    if (event.data === "socket-sample-marker") log("update");
    if (event.data === "retry-sample-marker") {
      log("online");
      connection.close();
      offer("done", () => log("finished"));
    }
  };
  connection.onclose = () => {
    if (!recovered) {
      log("closed");
      updates(true);
    }
  };
}
offer("start", start);
export {};
