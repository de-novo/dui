import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";

const image = (systemName) => ({ type: "UIKit.UIImage", arguments: { systemName } });
const pages = (values, calls = []) => convertWidget("ios", { type: "UIKit.UIPageControl", arguments: { numberOfPages: 3, currentPage: 1, ...values }, calls });
/** What a page shows: a picture in the room of another one, or of a dot, lies over it. */
const nameOf = ({ symbol, control, content }) => symbol ?? (content?.length ? nameOf(content.at(-1)) : control.kind);
const shown = (values, calls) => pages(values, calls).content?.map(nameOf);
const setFor = (name, page, picture) => ({ name: `${name}(_:forPage:)`, arguments: { _: picture, forPage: page } });

test("one picture stands for every page, and the shown page can have another", () => {
  assert.deepEqual(shown({ preferredIndicatorImage: image("star") }), ["star", "star", "star"]);
  assert.deepEqual(shown({ preferredIndicatorImage: image("star"), preferredCurrentPageIndicatorImage: image("house") }), ["star", "house", "star"]);
});

test("a page without a picture keeps its dot", () => {
  assert.deepEqual(shown({}, [setFor("setIndicatorImage", 0, image("star"))]), ["star", "page-dot", "page-dot"]);
  assert.deepEqual(shown({ preferredCurrentPageIndicatorImage: image("house") }), ["page-dot", "house", "page-dot"]);
});

test("the picture of one page is stronger than the one for all, and the last one said counts", () => {
  const calls = [setFor("setIndicatorImage", 1, image("moon")), setFor("setCurrentPageIndicatorImage", 1, image("sun")), setFor("setCurrentPageIndicatorImage", 2, image("cloud"))];
  assert.deepEqual(shown({ preferredIndicatorImage: image("star") }, calls), ["star", "sun", "star"]);
  assert.deepEqual(shown({}, [setFor("setIndicatorImage", 0, image("star")), setFor("setIndicatorImage", 0, null)]), undefined);
});

test("without the number of pages the pictures stay unconverted", () => {
  const { open } = convertWidget("ios", { type: "UIKit.UIPageControl", arguments: { preferredIndicatorImage: image("star") } });
  assert.match(open[0], /preferredIndicatorImage/);
});
