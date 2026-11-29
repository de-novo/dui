# Why `/403` also refreshes five unchanged error cards

An edit of `src/features/errors/forbidden.tsx` on shadcn-admin `e16c87f213a5ba5e45964e9b67c792105ec74d26` returns six cards. `route:/403` is the changed card. The other five are stale: same output stamp, new model stamp. They are `route:/errors/forbidden`, `route:/errors/internal-server-error`, `route:/errors/maintenance-error`, `route:/errors/not-found`, and `route:/errors/unauthorized`. This note uses the pinned overlay key, the committed renderer-entry comparison, and the committed invalidation sets. It does not claim a latency change.

The product pin is `0234313be1325619abf88a34d38d9b38507963cc`. The measured client is the scratch overlay in [invalidation-paired/overlay.py](../invalidation-paired/overlay.py): `invalidationRenderKey(model, componentId)` looks up `affectedComponents`. The unpatched frame at that pin depends on the whole `model` object instead. [Comparison](../invalidation-renderer-entry/evidence/comparison.json) records the returns. [Report](evidence/report.json).

## Support

All 40 selective rows (route and neutral, 1440 and 390, edits 1–10) return the same six instances. The memo list is `ForbiddenError` once and `src/routes/_authenticated/errors/$error.tsx#RouteComponent` five times. The comparison's shared-component group is those five instances. The frozen map gives `route:/403` the root `src/features/errors/forbidden.tsx#ForbiddenError` and gives each of the five the root `RouteComponent`.

The single variable is the memo lookup. The same key function stores `affectedComponents` and looks them up by component id, or stores `affectedScreens` and looks them up by instance id. On all 40 rows the component lookup matches the returned instances. The five extras share one token object. `route:/403` has a different token. A shared parent, modeled as every mounted card, matches none of the 40 rows: 29 cards are mounted and 6 return. A key that names only `route:/403` also matches none.

The route lane's server set is `route-file-closure`. Its components are `ForbiddenError` and `RouteComponent`. Its screens are the same six that return, so the screen lookup also matches those 20 rows. The recorded files are `forbidden.tsx`, `main.tsx`, `routeTree.gen.ts`, `src/routes/(errors)/403.tsx`, and `src/routes/_authenticated/errors/$error.tsx`. At the fixture revision, `$error.tsx` imports `ForbiddenError` from `@/features/errors/forbidden`. The pin's `reverse_closure` adds a file that imports a changed file. `403.tsx` imports the same component and is in the file list, and it does not add a third component id.

The neutral lane's reason is `neutral-fact-and-inherited` on all 20 rows. Its components are those two plus `src/components/ui/button.tsx#Button`. Its screens are those six plus ten more (`route:/`, `route:/401`, `route:/404`, `route:/500`, `route:/503`, `route:/apps`, `route:/chats`, `route:/clerk/user-management`, `route:/tasks`, `route:/users`). The screen lookup matches 0 of those 20 rows. The wire patch and the invalidation event carry the same lists on all 40 rows. `Button` is not a screen root. The ten extra screens' roots are not `ForbiddenError` or `RouteComponent`. The route component set is the neutral set without `Button`, and the pin adds a screen when `collect_component` of its root hits an affected component. Those ten screens are in the neutral list because that walk meets `Button`.

The five stale returns are the mounted instances of `RouteComponent`. That id is in `affectedComponents`, and the memo key is that id.

## Counterexample

Two cards, `card-a` and `card-b`, both root `pkg#Shared`. A third card roots `pkg#Other`. The changed component is `pkg#Shared`, so both shared cards have to refresh and the third does not. When `affectedScreens` names both shared cards, the component lookup and the screen lookup each return those two and not the third. When `affectedScreens` names only `card-a`, the screen lookup returns `card-a` and the component lookup still returns both, on one shared token. Replacing the component key with the edited screen id drops a card whose root component changed.

## Hypothesis

The neutral reason string says an inheritable style change was taken. The overlay can still insert a shared importer after that without renaming the reason. A subsequent [stage replay](../invalidation-admin-button-cause/README.md) attributes `Button` to the inherited walk and `RouteComponent` to the shared-importer step. The ten extra screens do not return either way.

The stale stamps say the five `RouteComponent` markups did not change. They do not say whether that component inlines `ForbiddenError` or keeps it as an instance.

## Verification

`python3 -m unittest control_test.py` passed 3 tests on Boat `bx_b2433yv3` (`dui-render-forms`, small, Python 3.12.3) at 2026-11-29T22:08:49Z, command `cmd_fiiljpgxbvap`, exit 0. `python3 control.py` wrote the same 3,934-byte report, sha256 `b9189e2d72512176d0d379b202cd5d8faee3e1b4e30a02583606f1d2c6031cad`, command `cmd_x6gatwj6unnc`. Resume was `--no-env --ttl 1800` at 2026-11-29T22:08:01Z. Ready state had inbound `boat-only`, `url` null, and `desktopUrl` null. `boat push` returned 403 `inbound_closed`, so the six files went through `boat exec` into `/tmp`. Stop `stop_1e0d9bede3a0e0cc` completed unforced at 2026-11-29T22:09:03.188Z. The snapshot had completed at 2026-11-29T22:09:03.074Z. `bx_8n7e9nby` was not resumed. No product tree was edited and nothing was committed. The host record is [evidence/host.json](evidence/host.json).
