# shadcn-admin /403

The production `dui map` archive and the production shadow-card renderer passed the 1% pixel mismatch gate at both widths, with no adapter overlay. One reference loaded the public deployment and a second loaded the locally built, pinned app. Each comparison produced the same counts.

| Viewport | Pixels differing by >20 in any RGB channel | Pixels differing at all | Largest channel difference |
|---|---:|---:|---:|
| 390×844 | 0 / 329,160 | 139 | 18 |
| 1440×920 | 0 / 1,324,800 | 73 | 4 |

Boat Linux x86_64, Chrome 151.0.7922.108, DPR 1, light scheme, English, reduced motion and no scroll. The model came from [shadcn-admin e16c87f](https://github.com/satnaing/shadcn-admin/commit/e16c87f213a5ba5e45964e9b67c792105ec74d26) after a pnpm locked install and Vite production build. The release CLI and ModelDocument code came from [dui 0234313](https://github.com/de-novo/dui/commit/0234313be1325619abf88a34d38d9b38507963cc). Archive source-model SHA-256 was fc3ea0d5a4b9afb6765572eca20cfc22ad8ce106febc6d411259bd2e0e0f5a1a.

The source component is src/features/errors/forbidden.tsx#ForbiddenError. The card renders 11 elements including the style element, and reports 21 unresolved facts. Passing this light-state screenshot does not establish coverage for those facts or for interactions. Candidate and reference each used Chrome for layout and paint in this verification harness. No runtime DOM, computed geometry or screenshot was read into the candidate. The card used v1 and archived font assets on loopback, with the actual modelDocument renderer at full logical size, outside the surrounding viewer chrome.

[Deployed reference results](results.json) · [Pinned reference results](pinned-reference.json) · [390px comparison](comparison-390.png) · [1440px comparison](comparison-1440.png)
