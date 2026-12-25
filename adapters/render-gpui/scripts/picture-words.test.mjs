import assert from "node:assert/strict";
import { test } from "node:test";
import { compareWords, waysToWrite } from "./picture-words.mjs";

const frame = (x, y, width = 40, height = 20) => ({ x, y, width, height });
const line = (text, x, y, width = 20, height = 16, node = `${text} ${x} ${y}`) => ({ node, text, x, y, width, height });
const wrongIn = (places, painted) => compareWords(places, painted).wrong.map(({ text, ours }) => [text, ours]);

test("a calendar with another number in every day is wrong in every day", () => {
  const days = Array.from({ length: 31 }, (_, at) => ({ day: at + 1, x: (at % 7) * 44, y: Math.floor(at / 7) * 48 }));
  const places = days.map(({ day, x, y }) => ({ text: String(day), frame: frame(x, y) }));
  const painted = (write) => days.map(({ day, x, y }) => line(write(day), x + 10, y + 2));
  assert.deepEqual(wrongIn(places, painted(String)), []);
  assert.equal(wrongIn(places, painted((day) => String(99 - day))).length, 31);
});

test("one other letter in a long line is another text", () => {
  const text = "The quick brown fox jumps over the lazy dog and runs away";
  const place = { text, frame: frame(0, 0, 400) };
  assert.deepEqual(wrongIn([place], [line(text, 0, 2, 390)]), []);
  assert.equal(wrongIn([place], [line(text.replace("lazy", "lady"), 0, 2, 390)]).length, 1);
});

test("a text in several lines and parts is one text", () => {
  const place = { text: "One two three", frame: frame(0, 0, 60, 60) };
  assert.deepEqual(wrongIn([place], [line("One ", 0, 0), line("two", 0, 20), line("three", 0, 40)]), []);
  assert.equal(wrongIn([place], [line("One ", 0, 0), line("three", 0, 20), line("two", 0, 40)]).length, 1);
});

test("a cut text is right when its letters are those of the host's", () => {
  const place = { text: "Documents and settings", frame: frame(0, 0, 100) };
  assert.deepEqual(wrongIn([place], [line("Documents an…", 0, 2, 90)]), []);
  assert.deepEqual(wrongIn([place], [line("Docu…ings", 0, 2, 90)]), []);
  assert.equal(wrongIn([place], [line("Downloads an…", 0, 2, 90)]).length, 1);
  assert.equal(wrongIn([place], [line("…", 0, 2, 90)]).length, 1);
});

test("texts that lie over each other are told apart", () => {
  const places = [{ text: "14", frame: frame(0, 0) }, { text: "2", frame: frame(6, 4) }];
  assert.deepEqual(wrongIn(places, [line("14", 10, 2), line("2", 14, 6)]), []);
  assert.deepEqual(wrongIn(places, [line("15", 10, 2), line("2", 14, 6)]), [["14", "15 2"]]);
});

test("a place where dui paints no line is not judged by its word", () => {
  const place = { text: "One", frame: frame(0, 0) };
  assert.deepEqual(compareWords([place], [line("One", 200, 0)]), { wrong: [], unread: [place] });
});

test("the rest of a text that goes on below its place counts, another text there does not", () => {
  const place = { text: "One two three", frame: frame(0, 0, 60, 40) };
  const lines = (node) => [line("One ", 0, 0, 20, 16, "a"), line("two ", 0, 20, 20, 16, "a"), line("three", 0, 60, 20, 16, node)];
  assert.deepEqual(wrongIn([place], lines("a")), []);
  assert.equal(wrongIn([place], lines("b")).length, 1);
});

test("one line can hold the texts of several places", () => {
  const places = [{ text: "Jan 10", frame: frame(0, 0, 40) }, { text: " – ", frame: frame(40, 0, 10) }, { text: "Jan 16", frame: frame(50, 0, 40) }];
  assert.deepEqual(wrongIn(places, [line("Jan 10 – Jan 16", 0, 2, 90)]), []);
  assert.equal(wrongIn(places, [line("Jan 10 – Jan 17", 0, 2, 90)]).length, 1);
});

test("a hidden text shows one mark for each letter", () => {
  const place = { text: "abc", frame: frame(0, 0) };
  const wrong = (text, written) => compareWords([place], [line(text, 0, 0)], written).wrong.length;
  assert.deepEqual([wrong("●●●", ["marks"]), wrong("●●", ["marks"]), wrong("abd", ["marks"]), wrong("●●●")], [0, 1, 1, 1]);
});

test("a mark for the direction and one for a picture are no letters", () => {
  const frames = [{ text: "\u200eC", frame: frame(0, 0) }, { text: "\ufffc", frame: frame(40, 0) }];
  assert.deepEqual(wrongIn(frames, [line("C", 0, 0), line("⌘", 50, 0)]), []);
});

test("a text in capitals is the host's text only where the model writes capitals", () => {
  const place = { text: "Button", frame: frame(0, 0) };
  const wrong = (text, written) => compareWords([place], [line(text, 0, 0)], written).wrong.length;
  assert.deepEqual([wrong("BUTTON", ["uppercase"]), wrong("BUTTER", ["uppercase"]), wrong("BUTTON")], [0, 1, 1]);
});

test("a model says how it writes its texts", () => {
  const model = (property, value) => ({ children: [{ style: [{ property, value: { kind: "keyword", value } }] }] });
  assert.deepEqual([model("textMask", "disc"), model("textMask", "none"), model("textTransform", "uppercase"), model("textTransform", "none"), model("contentRedaction", "privacy"), model("listMarkerFormat", "{decimal}."), {}].map(waysToWrite), [["marks"], [], ["uppercase"], [], ["marks"], ["markers"], []]);
});

test("a list has a marker before each paragraph, and a text that shows its spaces a mark for each", () => {
  const place = (text) => ({ text, frame: frame(0, 0) });
  const wrong = (text, painted, written) => compareWords([place(text)], [line(painted, 0, 0)], written).wrong.length;
  const list = "One\nTwo";
  assert.deepEqual([wrong(list, "1.One2.Two", ["markers"]), wrong(list, "1.One2.Ten", ["markers"]), wrong(list, "1.One2.Two3.", ["markers"]), wrong(list, "1.One2.Two")], [0, 1, 1, 1]);
  assert.deepEqual([wrong("one two", "one\u2423two", ["spaces"]), wrong("one two", "one\u2423ten", ["spaces"])], [0, 1]);
});
