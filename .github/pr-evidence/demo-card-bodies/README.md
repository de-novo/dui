# Demo card bodies and project labels

`/demo` evidence for the general-mechanism rework. `dui-*.png` is the approximate render of the expanded viewer model; `chrome-*.png` is the coordinator-owned Chrome reference copied unchanged for side-by-side review.

| Viewport | dui render | Chrome reference |
| --- | --- | --- |
| 1440×920 | [dui-1440.png](dui-1440.png) | [chrome-1440.png](chrome-1440.png) |
| 390×844 | [dui-390.png](dui-390.png) | [chrome-390.png](chrome-390.png) |

Desktop expansion proves all 22 capture-card aspect ratios. Their multiset exactly matches the ratio multiset inferred from the Chrome capture-frame rectangles: `1280 / 800` ×15, `1280 / 840` ×2, and `1280 / 872`, `1280 / 1307`, `1280 / 816`, `1280 / 1014`, `1280 / 1056` ×1 each. All ten project selector options have real labels; none is empty. Details are in [demo-evidence.json](demo-evidence.json). The full 14-label main-versus-branch measurement comparison is in [measure-comparison.json](measure-comparison.json).
