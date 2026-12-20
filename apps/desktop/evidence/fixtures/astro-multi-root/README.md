# Astro-shaped multi-root fixture (desktop evidence)

A minimal Astro project shape with its build output checked in (`dist/`), mirroring the
`dui map` multi-root archive test from #1619. Every page body has four top-level roots
(skip link, header, main, footer), and `dist/_astro/site.css` is the compiled stylesheet
that exercises the desktop painter: per-side and dashed/dotted borders, outer and inset
box shadows, outline + outline-offset, rounded `overflow: hidden` clipping, inline text
ellipsis, text decorations and an inline SVG icon.

Regenerate the archive (no browser) and the desktop evidence from the repository root:

```sh
dui map apps/desktop/evidence/fixtures/astro-multi-root
apps/desktop/target/debug/dui-desktop --run <run-id> --view detail --full-1x \
  --screen / --theme light --width 1440 --height 920 --snapshot-out out.png
```
