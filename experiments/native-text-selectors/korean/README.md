## Korean width and ink attribution

Two reused default Boat Linux x86_64 VMs ran independent width and pixel probes against local Chrome 151.0.7922.108, with identical SHA-256 c944ba4b1ad1c75a95d39269909a9d829ee742d808031778ad28f9f31c561fad for the weight-400 Noto Sans KR instance. Text was single-line, left-to-right at DPR 1. Neither probe measured hot reload or native device output.

**The earlier 2.67 CSS px discrepancy concentrates at the two internal word boundaries.** At 24 px, Chrome minus fractional HarfBuzz advance on successive prefixes of “한글 글꼴과 화면” was +0.004 after “한글”, +0.005 after the following space, then −1.337 with the next “글”. The difference held near −1.33 through the second space and reached −2.675 with the following “화”. Final widths were 165.312 versus 167.984 px. Eight repeated “한” glyphs differed by only 0.015 px at the same size. Prefix measurements reshape each prefix and do not expose the browser's internal glyph origins. They localize the discrepancy but cannot identify the browser's responsible spacing or shaping rule.

Eight source strings × two font sizes × two viewport widths gave 32 cases. With kerning enabled, fractional HarfBuzz advances kept every prefix within 0.1 px in 28/32 cases. Disabling kerning gave 24/32 with the same worst prefix error (2.675 px). Rounding individual glyph advances or rounding the total both gave 0/32. These counts include repeated viewport controls.

| FreeType placement for two phrases, both widths and sizes | Hinted | Unhinted |
|---|---:|---:|
| Fractional HarfBuzz positions | 62.14% | 62.14% |
| FreeType advances | 76.34% | 62.14% |
| Chrome measured prefix positions, diagnostic | 47.44% | 47.44% |

Each percentage pools pixels differing by more than 20 gray levels within the reference/candidate ink union (darker than 235). All candidates draw the same HarfBuzz glyph IDs with FreeType. In these samples, supplying Chrome prefix positions recovered 14.70 percentage points, and toggling outline hinting with positions held fixed left the pooled rate unchanged to two decimals. The remaining 47.44% includes rasterization and any surviving differences in glyph origins or glyph choice. Chrome-assisted placement is a diagnostic only. The plates pair the actual 24 px Chrome image with fractional/hinted and prefix-position/unhinted output.

### Reproduction

Install the previous study's pinned font as kr.ttf (SHA-256 194018e6b2b293a7964f037b25c0249ce1418bc9ab3c971060a03aa57861e252), playwright-core 1.65.1 and the Python packages fonttools 4.69.1, freetype-py 2.5.1, pillow 13.0.0 and uharfbuzz 0.57.0. On each Linux worker run python prepare.py and node oracle.mjs, then python width.py or python pixels.py. Raw advance arrays, ink counts and contact sheets are in evidence.
