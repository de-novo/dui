## Held-out Korean DOM glyph calibration

A constant gray-level correction or a uniform subpixel displacement did not improve the calibration score on this corpus. Keep the unmodified placement and transfer curve for these fixtures. The underlying residual is unresolved.

| Candidate | Selected x, y (CSS px), exponent | Calibration ink mismatch | Held-out ink mismatch |
|---|---|---:|---:|
| Unmodified FreeType | 0, 0, 1 | 52.43% | 52.98% |
| Gray transfer only | 0, 0, 1 | 52.43% | 52.98% |
| Subpixel position only | 0, 0, 1 | 52.43% | 52.98% |
| Joint search | 0, 0, 1 | 52.43% | 52.98% |

Each width was run independently on a reused default Boat Linux x86_64 VM with Chrome 151.0.7922.108, DPR 1, and the same static Noto Sans KR weight-400 font (SHA-256 c944ba4b1ad1c75a95d39269909a9d829ee742d808031778ad28f9f31c561fad). Both widths selected the same settings and scores. All strings fit a single line. The width repeat checks consistency.

An inline zero-size marker supplied each Chrome DOM baseline. HarfBuzz provided glyph IDs and fractional advances. FreeType rasterized the glyphs at those positions. The baseline was therefore supplied by the reference for all candidates. The joint search tested 175 settings, combining five x and five y offsets from −0.5 through +0.5 px at quarter-pixel intervals with seven grayscale exponents. The exponent acts on normalized white-background gray levels. This is an empirical correction, not a reconstruction of the browser's internal antialiasing or gamma pipeline. Ties favor settings closest to the unmodified candidate.

Parameters were selected on two phrases at 17 and 24 px and then fixed for four other phrases at both sizes. The mismatch is the pooled count of ink pixels differing by more than 20 gray levels divided by the union of ink pixels darker than 235. The PNGs show the held-out 24 px examples, with the actual Chrome DOM pixels above unmodified and selected candidate pixels. A single constant correction across all glyphs, phrases and sizes was tested. Per-glyph shape, device-scale behavior, fallback and native platforms remain outside this comparison.

To reproduce, put the parent shape.py and boundary/font.py alongside dom.mjs and sweep.py in a temporary directory; supply the parent study's pinned kr.ttf. Use playwright-core 1.65.1, Pillow 13.0.0, NumPy 2.5.5, freetype-py 2.5.1, fontTools 4.69.1 and uharfbuzz 0.57.0. Run python -c 'import font', then node dom.mjs WIDTH and python sweep.py WIDTH for 390 and 1440.
