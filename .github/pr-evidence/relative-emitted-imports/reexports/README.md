# Named and star re-exports

Both mounted cards in this fixture come from a bare map of the same source directory. The initial page imports two components from separate barrels:

- The named barrel re-exports `Area as District` from `./area.js`. Only `area.tsx` exists, and its heading is “North depot”.
- The star barrel re-exports from `./frame.js`. Both `frame.ts` and `frame.tsx` exist. The preferred `frame.ts` forwards the station component from `./priority.js`, authored in `priority.tsx`. Its label is “Reserved platform”.

The observer waits for both mounted cards, then moves `frame.ts` out of the module graph. The open cards switch to the label from `frame.tsx`. Ten actual saves update that fallback file. The observer checks a visible marker on the selected card and two animation frames. A missed deadline means the marker did not become visible in five seconds.

The baseline is 556aa1e. It resolves the import filenames but leaves both component instances as placeholders. The measured correction is 9cde24f, including the merged external wrapper change. The independent fixture uses local component functions throughout. [Fixture samples](fixture.json) · [Private-app aggregate](workspace.json)

| Width | Named and star labels | Live fallback switch | Saves | Median / p95 |
|---|---|---|---:|---:|
| 1440×920 | both | passed | 10/10 | 133.0 / 218.8 ms |
| 390×844 | both | passed | 10/10 | 71.9 / 148.9 ms |
