# Full-route Cal.com wrapper verification

The pinned Cal.com route is `/event-types` at `ae027bb70e694e2d2c44569f398d6cbcee0389b1`. Runs used default whole-app `dui map apps/web`. Release binaries for base `e163bcb` and candidate `50be83f` ran on the same Boat Linux x86_64 VM with Chrome 151 as an independent observer. M1 handled coordination and artifact transfer. Both maps reported 51 screens, 102 planned cells, and no browser. See [raw measurements, samples and binary hashes](measurements.json).

| Profile | Desktop / mobile event title assertions | Desktop / mobile pixels within RGB tolerance 2 | Desktop save median / p95 | Mobile save median / p95 |
|---|---:|---:|---:|---:|
| Base, bare map | 0/2, 0/2 | 0.3141%, 25.2215% | 0/10 visible | 0/10 visible |
| Candidate, bare map | 0/2, 0/2 | 0.9211%, 23.8613% | 0/10 visible | 0/10 visible |
| Candidate, configured populated state | 2/2, 2/2 | 2.4986%, 23.8392% | 515.4 / 1,382.1 ms | 145.8 / 1,393.3 ms |

**Statically proven.** On the base, the composed route stopped at an unsupported component prop. The candidate reaches the main landmark and the page’s actual server-session guard at both widths. Bare local extraction cannot know the authenticated user's records. An independent synthetic fixture at both widths renders the authored nested wrapper headings and omits an overridden child. Its explicit unknown prop remains unresolved.

**Configured inputs.** The real route with documented `sourceInputs` receives a local synthetic session, onboarding result, and query/group states. It displays Benchmark Intro and Benchmark Deep Dive in source order. Both cards observed all ten edits inserted into the returned page. The same edit is downstream of the session guard on bare map. A miss means no visible marker within 5 seconds. Times are measured after a completed file write through visible text and two animation frames. Desktop and mobile observed each write concurrently. Successful timings for the configured state are specific to that run; the bare profiles have no successful sample.

**Fidelity and other states.** Chrome reference captures use a locally authenticated account and upstream Next/Postgres. The populated reference has ten seeded events; the configured query includes two. Ratios compare full logical card screenshots at 1440×920 and 390×844 against the same-size authenticated native screenshot, pixel for pixel, including the data difference. Placeholders for translations, icons and other controls remain. Empty reaches an unresolved empty-state component. Loading and error both stop at a query-length expression and do not provide independently verified state-specific content. [All four mounted state texts and bounds](whole-states.json)

| Size | Chrome | Bare before | Bare after | Configured after | Configured card recording |
|---|---|---|---|---|---|
| 1440×920 | [Reference](native-desktop.png) | [Base](before-desktop.png) | [Candidate](bare-desktop.png) | [Candidate](configured-desktop.png) | [WebM](configured-desktop.webm) |
| 390×844 | [Reference](native-mobile.png) | [Base](before-mobile.png) | [Candidate](bare-mobile.png) | [Candidate](configured-mobile.png) | [WebM](configured-mobile.webm) |
