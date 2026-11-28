# Document contrast

Public fixture `fixtures/document-contrast`. The native page and the source share `src/tokens.css` and `src/bar.css`. The source body color is `@apply bg-paper text-ink` through `@theme inline`; the native page sets `background-color: var(--surface)` and `color: var(--ink)`.

| Viewport | Native body | Mounted body | Native bar px | Mounted bar px | Native field px | Mounted field px | Contrast native / mounted | Edits median / p95 |
| --- | --- | --- | --- | --- | --- | --- | ---: | ---: |
| 1440×920 | rgb(36, 48, 68) | rgb(36, 48, 68) | 123,130,142 | 123,130,142 | 36,48,68 | 36,48,68 | 12.1 / 12.1 | 36.4 / 56.6 ms (0 misses) |
| 390×844 | rgb(36, 48, 68) | rgb(36, 48, 68) | 123,130,142 | 123,130,142 | 36,48,68 | 36,48,68 | 12.1 / 12.1 | 26.8 / 52.1 ms (0 misses) |

desktop-1440 server extraction median / p95 5.7 / 16.2 ms. Write median 0.4 ms. Style median 36.4 ms.
mobile-390 server extraction median / p95 7 / 17 ms. Write median 0.4 ms. Style median 26.8 ms.

Input files are the same bytes at both widths.

- `/tmp/dui-document-contrast-knlXDN/project/native.html` 514 bytes 0f0f4386eb3a7f60e773d2e84b877613b8da44f6d7f3f2231388698ce5890feb
- `/tmp/dui-document-contrast-knlXDN/project/src/tokens.css` 83 bytes 0ed76b500384194de05e6dc1bf104d6b2146381b30059369c989d78c56afe56d
- `/tmp/dui-document-contrast-knlXDN/project/src/bar.css` 121 bytes b87dbdbef2b6b44410b9f6a71cd9e41b33ebeee352d6176458e58c76eba55382
- `/tmp/dui-document-contrast-knlXDN/project/src/app.css` 162 bytes 06f34ee0aa1d36e900cca0c7b944297ba414f30c3a158206c4d976e458cf3d6c
- `/tmp/dui-document-contrast-knlXDN/project/src/App.tsx` 218 bytes 44aa873b38be57ca4a1bf7c4bbc448796a7dbb8cd8b7d3de92f1e24ef1e5f9a5
