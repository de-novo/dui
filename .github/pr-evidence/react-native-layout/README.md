# React Native layout through GPUI

The [source trees](../../../scripts/platforms/react-native-host/viewports.json) contain resolved React Native styles. The [expanded input](resolved-views.json) includes the viewport dimensions and one-key omissions. The [Yoga record](../../../scripts/platforms/react-native-host/yoga-viewports.json) comes from React Native 0.89.1. The [GPUI record](gpui.json) comes from the boxes reported by the repository's headless GPU painter, `draw-models`. Each key identifies a tree and a viewport width. Each array gives absolute x, y, width and height in preorder, in logical points.

At each size the 24 full trees have 44 one-key controls. All 136 trees (548 boxes) match the Yoga geometry within 0.001 points, including a second pass with the declaration order reversed. The 41 distinct layout keys removed across these combinations all change geometry. The largest coordinate difference is less than 0.000062 points. All 136 PNGs were byte-identical to their reverse-order captures. A reversal adds no new cases. The screenshot colors come from `backgroundColor` facts on the Views. Yoga measures geometry only. This does not establish Android or iOS paint support.

## RTL edge precedence

The first teal child has `marginStart: 44` over `marginHorizontal: 16`. In RTL this is the right edge. Removing the start margin increases the width by 28. Its `marginTop: 32` overrides `marginVertical: 18`. Removing the top margin moves it up by 14. These are independent omissions from the same input.

| Viewport | Full child x, y, w, h | Without marginStart | Without marginTop |
| --- | --- | --- | --- |
| 390 × 844 | [48, 80, 234, 247.04](rtl-edges-390.png) | [48, 80, 262, 247.04](rtl-edges-390-without-marginStart.png) | [48, 66, 234, 247.04](rtl-edges-390-without-marginTop.png) |
| 1440 × 920 | [48, 80, 1284, 271.36](rtl-edges-1440.png) | [48, 80, 1312, 271.36](rtl-edges-1440-without-marginStart.png) | [48, 66, 1284, 271.36](rtl-edges-1440-without-marginTop.png) |

The images are original 1× GPUI PNGs. The table rounds to two decimal places. The small viewport's three converted v1 documents are saved alongside the PNGs for the workspace test. GPUI reports the default root font size and light color scheme as unproven. The inputs use no text, relative font units or scheme-dependent colors. The screen reports have no unrenderable entries or open control marks.

As a regression check, disabling the React Native unordered-style option locally caused the live converter check to fail on both narrow logical-edge cases. Restoring it passed all comparisons.

See [reproduction instructions](../../../scripts/platforms/react-native-host/README.md) for the two layout tests, the independent measurement and the GPUI run.
