// The rules and examples of HTML's "server-sent events", on the pure parser.
import assert from "node:assert/strict";
import { test } from "node:test";
import { EventStreamParser } from "./event-stream.mts";

const events = (...parts: string[]) => {
  const parser = new EventStreamParser();
  return parts.flatMap((part) => parser.push(part));
};
const message = (data: string, lastEventId = "", type = "message") => ({ type, data, lastEventId });

test("lines of data are one message", () => {
  assert.deepEqual(events("data: YHOO\ndata: +2\ndata: 10\n\n"), [message("YHOO\n+2\n10")]);
});

test("comments say nothing, and an id stays until another one is given", () => {
  const stream =
    ": test stream\n\ndata: first event\nid: 1\n\ndata:second event\nid\n\ndata:  third event\n\n";
  assert.deepEqual(events(stream), [
    message("first event", "1"),
    message("second event"),
    message(" third event"),
  ]);
});

test("an empty data line is an empty message, and an unfinished event is none", () => {
  assert.deepEqual(events("data\n\ndata\ndata\n\ndata:"), [message(""), message("\n")]);
});

test("an event has the type it names, and one without data is not dispatched", () => {
  assert.deepEqual(events("event: add\ndata: 7\n\nevent: idle\n\ndata: 8\n\n"), [
    message("7", "", "add"),
    message("8"),
  ]);
});

test("every line end counts, also between two parts", () => {
  assert.deepEqual(events("data: a\r", "\n\r\nda", "ta: b\r\r", "data: c\n\n"), [
    message("a"),
    message("b"),
    message("c"),
  ]);
});

test("a byte order mark is dropped, and the reconnection time takes digits only", () => {
  const parser = new EventStreamParser();
  assert.deepEqual(parser.push("\uFEFFdata: x\nretry: 50\n\nretry: 9s\n\n"), [message("x")]);
  assert.equal(parser.reconnectionTime, 50);
});

test("a new connection starts without the unfinished event and with the last id", () => {
  const parser = new EventStreamParser();
  parser.push("id: 4\ndata: x\n\ndata: lost");
  parser.reset();
  assert.equal(parser.lastEventId, "4");
  assert.deepEqual(parser.push("data: y\n\n"), [message("y", "4")]);
});
