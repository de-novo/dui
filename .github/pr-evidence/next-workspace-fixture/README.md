# Independent two-app Next workspace

This directory is the #505 / #507 fixture. It is not the Cal.com workspace measurement, not the London or Paris timezone controls, and not the locale catalog.

Linux Chrome 151.0.7922.108 on Boat ran ordinary `dui map` and `dui serve` for commit `d593183567d057a90b5db80ef5582948a0378b1d`. The release binary SHA-256 is `6119a3fb745d4f2dca6048c54645a9e3dbe5cc3cf80dd78de95512a91fb88fe8`. Rust was 1.100.0. `workspace_route_tests` passed on that binary. HOME was a private temp directory.

The workspace has `apps/shop` and `apps/desk`. Both expose `/orders` and `/tickets` with different source strings. `dui.json` selects `apps/shop`. A root `tsconfig` path `@catalog/*` resolves `packages/catalog/src/orders.ts`. Nested layouts are the shop parent shell and the `(counter)` group. A second copy with `appRoot` `apps/desk` is a separate map. A project with no `dui.json` maps `src/app` only. Traversal, an absolute path, and an escaping symlink each exit 2.

The viewer frames are the normal serve page at 1440×920 and 390×844. They include the viewer rail and map controls. Nothing was cropped, rehosted, or restyled to fit. This recording does not compare compiled `.next` stylesheets. Those frames show route selection and source strings only.

The edited control on every trial is the shop orders heading. The source text starts as `Shop orders ledger` and becomes `Shop orders ledger 01` through `Shop orders ledger 10`. Trial 5 also writes `DESK-TOUCH-NOT-SHOP` into the desk sibling. The selected shop card did not show that string. Desktop is the first browser context. The mobile context opened after it, so its mount time is not a cold server.

| Viewport | Cold or later mount | Saves ≤66 ms | Samples (ms) |
|---|---:|---:|---|
| 1440×920 | 1286.0 ms, first context | 8/10 | 24.9, 23.0, 31.4, 82.3, 30.4, 83.2, 23.9, 28.0, 27.8, 25.8 |
| 390×844 | 272.8 ms, server already up | 10/10 | 25.6, 32.0, 23.1, 23.9, 23.6, 28.9, 24.9, 23.8, 22.9, 24.0 |

All 20 saves were visible. Two desktop saves, trials 4 and 6, exceeded 66 ms. None exceeded five seconds.

| Viewport | Shop orders | After archive switch | After save 10 |
|---|---|---|---|
| 1440×920 | [Orders](desktop-shop-orders.png) · [Video](desktop.webm) | [Desk](desktop-desk-orders.png) | [Save 10](desktop-shop-save-10.png) |
| 390×844 | [Orders](mobile-shop-orders.png) · [Video](mobile.webm) | [Desk](mobile-desk-orders.png) | [Save 10](mobile-shop-save-10.png) |

[Map checks](map-findings.json) · [Save samples](timings.json)
