## Filtered nth selectors and Korean / bidirectional glyphs

Two reused default Boat Linux x86_64 VMs ran independent jobs. Each comparison used local Google Chrome 151.0.7922.108. The selector job used the previous fixture and compiler configuration. The pixel job compared single-line Chrome Canvas output at DPR 1 with FreeType/RAQM at the declared font size or at 4× followed by Lanczos reduction.

### Selectors

The previous stock scraper 0.29.0 adapter matched 40/46 Chrome observations (23 selectors, two viewport widths). The research build enabled the existing selectors 0.41.0 parser hook parse_nth_child_of. It matched **46/46** element-key sets. This recovered filtered nth-child, filtered nth-last-child and the filtered odd-index expression with a nested negation. Previously passing selectors stayed green. This is a parser integration change with zero new packages relative to the stock adapter. It does not establish a need to ship scraper or its HTML parser.

### Text

| Font and strings | Candidate | Maximum advance error (CSS px) | Differing ink pixels (pooled) | Cases with ≤1% differing ink |
|---|---|---:|---:|---:|
| Noto Sans KR, Korean and mixed Korean/Latin | 1× | 2.6728 | 61.55% | 0/8 |
| Same | 4× | 2.6728 | 65.28% | 0/8 |
| DejaVu Sans, Arabic/Hebrew mixed with Latin or digits | 1× | 0.0312 | 53.93% | 0/12 |
| Same | 4× | 0.0039 | 36.69% | 0/12 |

Each font file was shared byte-for-byte by the two renderers, with cmap coverage checked for every character. Noto Sans KR was instanced at weight 400. Five text/direction pairs were drawn at 17 and 24 CSS px, at the same left origin and alphabetic baseline on white, at widths 390 and 1440. Width repeats are consistency checks. The pixel denominator is the union of ink darker than 235; differences greater than 20 gray levels count. The score includes shaping, glyph positioning, hinting and rasterization. Close total advance alone cannot establish pixel or cluster-position parity. The plates pair actual pixels for all five 24 px runs at 1×. The corpus covers single-line fixtures, without wrapping, IME or platform fallback. A universal 4× policy is not supported by these measurements.

### Reproduction

For selectors, copy the preceding linux-grid-inline-cascade/selector-followup crate plus its neighboring common.py into a temporary directory. Run selector.sh there. It patches a disposable copy of the pinned scraper source and builds in release mode. The prior stock observations are in that experiment's evidence/follow.json.

For text, place oracle.mjs and glyph.py together, install playwright-core 1.65.1, Pillow 13.0.0 with RAQM and fontTools 4.69.1, and supply DejaVuSans.ttf at the Linux path in glyph.py. Use the Google Fonts Noto Sans KR variable file ofl/notosanskr/NotoSansKR[wght].ttf as kr.ttf (SHA-256 194018e6b2b293a7964f037b25c0249ce1418bc9ab3c971060a03aa57861e252). Run python3 glyph.py. Input and generated font digests, dimensions, directions, advances and ink counts are in evidence/glyph.json. Font binaries are not bundled.
