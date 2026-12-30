# Scrolled page

One page at 400×600, scrolled down by 300. It has normal, sticky, fixed, absolute and transformed boxes, a gradient, and a sticky box whose `top` is not resolved in the model.

| File | What it is |
|---|---|
| `page.html` | The page |
| `model.json` | The same page as a dui model, written by hand. It turns and moves `turned` in the other order, so one box is truly elsewhere |
| `chrome.json` | What Chrome 159 shows, in the form of `capture-chrome-reference`, after `scrollTo(0, 300)` |
| `web-boxes.json` | The boxes of the old web renderer in Chrome 159, kept as the record to compare with |
| `layout-boxes.json` | The boxes of `dui layout-boxes` |

The commands, with `DUI_CHROME` set to a headless Chrome for the first:

```sh
node adapters/render-web/dist/render-model.js \
  --model fixtures/scrolled-page/model.json --component page \
  --width 400 --height 600 --scroll-x 0 --scroll-y 300 --media-color-scheme light \
  --out render.png --boxes-out fixtures/scrolled-page/web-boxes.json
dui layout-boxes fixtures/scrolled-page/model.json --component page \
  --width 400 --height 600 --scroll-y 300 \
  --tree-out tree.json --out fixtures/scrolled-page/layout-boxes.json
```

`crates/dui/tests/scrolled_layout_boxes.rs` compares the two box files with what the command writes now. `tools/check/examples/chrome-oracle/geometry/scrolled.rs` compares the reports that both give against `chrome.json`.
