# Document contrast (#504)

Chrome 151.0.7922.108 on Linux, headless, device scale 1. Product binary is debug `target/debug/dui` built from `6e2e0e293ab4c2488be4cd0a539165f1950a7d0c`. The harness is `scripts/check-document-contrast.mts`.

`before/` is the pre-fix extractor (sources at main `3b2f54fd7007e5069e5b13945271a052dddc6c0a`) with this harness. `after/` is the same harness on `6e2e0e2`. Each directory keeps the run's `results.json`, `README.md`, staged inputs, and 1440×920 / 390×844 screenshots and crops.

The staged input paths in those JSON files are temporary copies. Their bytes match `fixtures/document-contrast`:

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `native.html` | 514 | `0f0f4386eb3a7f60e773d2e84b877613b8da44f6d7f3f2231388698ce5890feb` |
| `src/tokens.css` | 83 | `0ed76b500384194de05e6dc1bf104d6b2146381b30059369c989d78c56afe56d` |
| `src/bar.css` | 121 | `b87dbdbef2b6b44410b9f6a71cd9e41b33ebeee352d6176458e58c76eba55382` |
| `src/app.css` | 162 | `06f34ee0aa1d36e900cca0c7b944297ba414f30c3a158206c4d976e458cf3d6c` |
| `src/App.tsx` | 218 | `44aa873b38be57ca4a1bf7c4bbc448796a7dbb8cd8b7d3de92f1e24ef1e5f9a5` |

`inputBytesMatchAcrossWidths` is true for both runs. Native bar crops are the same bytes at both widths (`98eadf47a38440c21aee0e5c587d3a0d2ddb98b5f203cdd31194fffb8d3624ab`). Native field crops match across widths (`28cc9372feb172288f37a0b21db1fadef28eb5c374c391c7a669242205abba78`).

Mounted bar crops are not byte-identical across widths. The crop is the center row at 40% of the scaled box, so 1440 and 390 produce different PNG sizes. Mean color still matches.

After mounted bar SHA-256:

- 1440: `f0700e5dfdb804582da522c81571b58da6a2f704602233d0c0637f19747ff023` (102 bytes)
- 390: `6de851a5e5484a6757975471d13c59a5263691b82f9ed57003029376940a7d5d` (102 bytes)

Both after crops mean `123,130,142` on field `36,48,68`.
