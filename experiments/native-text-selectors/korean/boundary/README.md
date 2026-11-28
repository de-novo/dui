## Korean word boundaries in Canvas and DOM text

**The 2.67 px discrepancy in the previous Canvas study is explained by Noto Sans KR's contextual alternate for internal spaces.** In the 24 px whole HarfBuzz run, both U+0020 spaces in “한글 글꼴과 화면” became glyph 22586 with a 6.71875 px advance. Independently shaping the spaces yielded glyph 1 at 5.375 px. The difference is 1.34375 px per space. Disabling each GSUB feature separately identified calt as the only toggle changing the glyph sequence. With calt disabled the whole run measured 165.296875 px, within 0.015 px of Chrome Canvas.

| Same phrase, static weight 400, size 24 | Measured width |
|---|---:|
| Chrome Canvas, whole / separate words and spaces | 165.312 / 165.312 px |
| Chrome DOM, inline-block with white-space: pre | 168.000 px |
| HarfBuzz, whole run with default features | 167.984 px |
| HarfBuzz, whole run with calt disabled | 165.297 px |

**For a DOM text reference, preserve contextual shaping in this case.** The default whole run already matches the DOM within 0.016 px. Splitting words or disabling calt reproduces the Canvas width for this phrase. The experiment directly observes HarfBuzz glyph IDs and browser widths; Chrome's private run boundaries and internal glyph IDs were not observed.

Canvas kerning auto/normal/none produced the same width for this phrase. Explicit 1 px Canvas wordSpacing added exactly 2 px. Replacing the ordinary space in “한 한” with a nonbreaking space changed the whole Canvas width from 49.536 to 50.880 px, while measuring its pieces independently gave 49.536 px. This rules out blindly splitting every whitespace character. The pictures show actual whole and split Canvas drawing with a red end marker. The raw JSON includes the independent DOM measurement, all nine strings, both sizes and both viewports. This study measures width; it does not attribute the residual ink error.

Two reused default Boat Linux x86_64 VMs ran the browser and font jobs independently. A follow-up on the browser worker isolated the font feature. Chrome 151.0.7922.108, playwright-core 1.65.1, uharfbuzz 0.57.0 and fontTools 4.69.1. Both workers used the same static font hash documented in the parent experiment. Supply the parent study's kr.ttf and run python font.py, node browser.mjs and python feature.py. Results and screenshots are in evidence.
