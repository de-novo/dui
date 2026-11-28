# Conditional JSX object spreads

Clean-room fixture, no private project. `Frame` renders `label`, `tone`, and `children`. The use site is:

```tsx
<Frame label="Kept" {...(compact ? { tone: "quiet" } : {})}>
  <h1>Train timetable</h1>
</Frame>
```

`compact` is an unknown boolean. The mounted card keeps the authored heading and the explicit label. `tone` stays an unresolved placeholder because it is present on only one arm.

| Viewport | Mounted card |
| --- | --- |
| 1440×920 | [desktop-1440.png](desktop-1440.png) |
| 390×844 | [mobile-390.png](mobile-390.png) |

Linux check: Rust 1.100.1, Chrome 151.0.7922.108, `cargo test -p dui-lang-typescript --test source_translation` — 30 passed. Visible text at both sizes: `Kept`, `[tone]`, `Train timetable`.

## Mounted edits and independent workspace acceptance

Ten actual edits to the fixture heading appeared in the selected card at both widths. The observer required a visible, hit-tested heading followed by two animation frames, with a five-second deadline. [Desktop capture](behavior-desktop.png) · [Desktop recording](behavior-desktop.webm) · [Mobile capture](behavior-mobile.png) · [Mobile recording](behavior-mobile.webm) · [Raw fixture samples](behavior.json)

| Boat Linux | Median / p95 |
|---|---:|
| 1440×920 | 128.4 / 165.6 ms |
| 390×844 | 75.3 / 155.9 ms |

The private workspace run combined e703f37 with #494 at 99ee4fa on the same retained Boat as the preceding run. Its upstream pin and scenario inputs were unchanged. Native Chrome was recaptured and all eight reference checks passed, including the mobile populated and empty landmarks after scrolling. In the full workspace, both populated checks now pass and all 20 saves appeared. The empty/loading/error states and strict pixel parity still fail. Both bare and configured outcomes are included in the [aggregate measurements](workspace.json). Private images and fixture values stay local.
