# Responsive store record views

Boat Linux x86_64 measured the release fixture project shadcnstore/shadcn-dashboard-landing-template at `148234476980e909d85cd857f4e25ad3407c01bc` against dui source `8449b9b6cb92e9f6e7d33a46cdc59192bda7a96c`. The baseline Chrome reference uses the production build. Bare browserless map generated the source archive. The second archive supplies the upstream adapter's users, accounts and waiting state through supported source inputs. Both archives use the same source-backed viewport rules.

| Input | Logical viewport | CSS-visible tables | Table body rows | Exact pixels | RGB within 2 | Visible saves | Median ms | p95 ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| bare | 1440×920 | 0 | 0 | 0.00% | 45.43% | 0/10 | — | — |
| bare | 390×844 | 0 | 0 | 0.00% | 34.54% | 0/10 | — | — |
| fixture | 1440×920 | 1 | 20 | 0.00% | 18.49% | 10/10 | 1136.95 | 1523.3 |
| fixture | 390×844 | 0 | 0 | 0.00% | 34.54% | 10/10 | 1009.0 | 1413.5 |

With upstream query values, all 20 user names appear in source order in desktop table rows and all 20 appear outside the hidden table in the mobile list. Bare map reaches the Users heading at both widths and leaves the query external. Its row edit missed the six-second deadline in all trials. The timer observes the saved marker in the selected card. All four pixel captures use full native-size card crops at scale one. CSS visibility checks count elements that occupy layout space, including content below the fold.

The desktop model preserves the accessible names of four native sort buttons. It also shows an extra Joined column, unresolved sorting icons and incomplete selection and action controls. Pixel parity and full control parity remain open. At 390px the first viewport has identical agreement scores across the two data states.

The independent Ledger fixture chooses its compact CSS and hook branch at 390 and 847px and its expanded branch at 848 and 1440px, including the 53rem breakpoint.

| Evidence | Desktop | Mobile |
|---|---|---|
| Reference | [Screenshot](../store-render-callbacks/reference-1440.png) | [Screenshot](../store-render-callbacks/reference-390.png) |
| Bare map | [Screenshot](bare-card-1440.png) | [Screenshot](bare-card-390.png) |
| Query inputs | [Screenshot](fixture-card-1440.png) · [Video](fixture-1440.mp4) | [Screenshot](fixture-card-390.png) · [Video](fixture-390.mp4) |

[Pixel counts and visible text](pixel-results.json) · [All forty save observations](live.json) · [Independent mounted outputs](independent.json) · [Immutable binary and model hashes](SHA256)
