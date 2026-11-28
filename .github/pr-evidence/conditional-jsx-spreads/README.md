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
