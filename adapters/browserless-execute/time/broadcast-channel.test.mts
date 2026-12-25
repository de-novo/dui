// The rules of HTML §9.5 for BroadcastChannel.
import assert from "node:assert/strict";
import { test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

test("a message reaches the other open channels of its name, in the order they were made", async (context) => {
  const text = `<!doctype html><pre></pre><script>
    const failure = (run) => { try { run(); return 'none'; } catch (error) { return error.name; } };
    const heard = [];
    const [sender, first, second, other, closed] = ['a', 'a', 'a', 'b', 'a'].map((name) => new BroadcastChannel(name));
    const hear = (name) => (event) => heard.push([name, event.data, event.origin === location.origin]);
    sender.onmessage = hear('sender');
    second.onmessage = hear('second');
    first.addEventListener('message', hear('first'));
    other.onmessage = hear('other');
    closed.onmessage = hear('closed');
    const message = { value: 1 };
    sender.postMessage(message);
    message.value = 2;
    closed.close();
    heard.push('after the call');
    const uncloned = [sender, other].map((channel) => failure(() => channel.postMessage(() => {})));
    const late = new BroadcastChannel('a');
    late.onmessage = hear('late');
    setTimeout(() => {
      document.querySelector('pre').textContent = JSON.stringify([
        heard, uncloned, sender.name, failure(() => closed.postMessage(1)), failure(() => new BroadcastChannel()),
        String(sender), late.onmessageerror, sender instanceof EventTarget,
      ]);
    }, 20);
  </script>`;
  const server = await serve(context, { "/": ["text/html", text] });
  const page = open(context, server.origin, false);
  await page.ended;
  const { html, missingBrowserApis } = page.result();
  assert.deepEqual(JSON.parse(/<pre>(.*?)<\/pre>/.exec(html)![1]), [
    ["after the call", ["first", { value: 1 }, true], ["second", { value: 1 }, true]],
    // Also where no other channel is open.
    ["DataCloneError", "DataCloneError"],
    "a",
    "InvalidStateError",
    "TypeError",
    "[object BroadcastChannel]",
    null,
    true,
  ]);
  assert.ok(!(missingBrowserApis ?? []).includes("BroadcastChannel"));
});
