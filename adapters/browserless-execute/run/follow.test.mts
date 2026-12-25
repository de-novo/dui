// A followed page ends with the process that reads what it says.
import { test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

test("the page ends when its caller is gone", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script>new EventSource('/events')</script>"],
  });
  const page = open(context, server.origin, true);
  await page.next();
  page.hangUp();
  await page.ended;
});
