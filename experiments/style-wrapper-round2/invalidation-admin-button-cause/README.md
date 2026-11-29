# Which neutral step adds Button on `/403`

One text edit of `src/features/errors/forbidden.tsx` on shadcn-admin `e16c87f213a5ba5e45964e9b67c792105ec74d26` makes the neutral lane publish three components and sixteen screens. The component added beyond the route pair is `src/components/ui/button.tsx#Button`. The screens added beyond the six route cards are ten. This note stages the neutral computation from [invalidation-paired/overlay.py](../invalidation-paired/overlay.py) on frozen before and after models of that edit. It does not time a cohort or change product source.

The product pin is `0234313be1325619abf88a34d38d9b38507963cc`. The measured binary is the scratch release `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`. The stage function is the overlay's `select_invalidation` for `DUI_INVALIDATION_LANE=neutral`, with `collect_component` and `reverse_closure` from that pin. [cause.py](cause.py) replays it. [cause_test.py](cause_test.py) is a separate synthetic check. The frozen inputs are [evidence/before.json.gz](evidence/before.json.gz) and [evidence/after.json.gz](evidence/after.json.gz). The stage record is [evidence/report.json](evidence/report.json).

## What inserts Button

The changed file set is `src/features/errors/forbidden.tsx`. The only component whose body differs is `src/features/errors/forbidden.tsx#ForbiddenError`. `Button` and `src/routes/_authenticated/errors/$error.tsx#RouteComponent` are byte-identical before and after, and so are their file records.

The style gate opens on `ForbiddenError`. Inside that root the only non-location change is the heading text, from `Access Forbidden` to `Trace 1440 01`. Every moved source range moves by 3 bytes, the amount by which the replacement is shorter. The style declaration values match once locations are ignored, so the gate opens because those source ranges sit on the style records. [evidence/style-gate.json](evidence/style-gate.json).

The inherited walk then runs from `ForbiddenError`. It inserts `Button` and nothing else. `ForbiddenError` contains two instances of that component, `ForbiddenError@0.0.3.0` and `ForbiddenError@0.0.3.1`. The walk records the component id once. The path stored in the report ends at `@0.0.3.1`.

The shared-importer step runs afterward. It inserts `RouteComponent`, because `$error.tsx` imports the changed file and is not itself in the changed set. `button.tsx` imports `src/lib/utils.ts` only, and it is outside the reverse closure (`forbidden.tsx`, `main.tsx`, `routeTree.gen.ts`, `src/routes/(errors)/403.tsx`, `$error.tsx`). The shared step does not select `Button`. The route file-closure component set is the same pair as the historical route lane, without `Button`.

The reason stays `neutral-fact-and-inherited`. That string is set when the style gate opens. A later shared insert renames the reason only when it is still `neutral-changed-facts`, so the shared insert of `RouteComponent` leaves the string in place.

The independent check rebuilds the three predicates without reading the insertion log. Its only pathway for `Button` is the inherited walk. The stage insert and that predicate agree, as do the component list and both screen lists.

## The ten screens

Screen membership is `collect_component` of the screen root against the final component set. With `Button` removed, the six route screens remain: `route:/403`, `route:/errors/forbidden`, `route:/errors/internal-server-error`, `route:/errors/maintenance-error`, `route:/errors/not-found`, and `route:/errors/unauthorized`. The other ten are present only while `Button` is in the set. Each of those ten hits `Button` and no other affected component:

| Screen | Root | Instance path |
|---|---|---|
| `route:/` | `src/features/dashboard/index.tsx#Dashboard` | `Dashboard` → `Button` |
| `route:/401` | `src/features/errors/unauthorized-error.tsx#UnauthorisedError` | `UnauthorisedError` → `Button` |
| `route:/404` | `src/features/errors/not-found-error.tsx#NotFoundError` | `NotFoundError` → `Button` |
| `route:/500` | `src/features/errors/general-error.tsx#GeneralError` | `GeneralError` → `Button` |
| `route:/503` | `src/features/errors/maintenance-error.tsx#MaintenanceError` | `MaintenanceError` → `Button` |
| `route:/apps` | `src/features/apps/index.tsx#Apps` | `Apps` → `Button` |
| `route:/chats` | `src/features/chats/index.tsx#Chats` | `Chats` → `Button` |
| `route:/clerk/user-management` | `src/routes/clerk/_authenticated/user-management.tsx#UserManagement` | `UserManagement` → `UsersPrimaryButtons` → `Button` |
| `route:/tasks` | `src/features/tasks/index.tsx#Tasks` | `Tasks` → `TasksPrimaryButtons` → `Button` |
| `route:/users` | `src/features/users/index.tsx#Users` | `Users` → `UsersPrimaryButtons` → `Button` |

`UsersPrimaryButtons` and `TasksPrimaryButtons` are on those paths and are not in the affected set. The screen matches because the walk continues into `Button`.

The published components, screens, reason, and changed file match the historical neutral rows. The canonical model hashes match the historical fresh extracts: before `1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4`, after `707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c`.

## What this pair can separate

`Button` has one inserting step, the inherited walk. The final component list by itself would not show that the shared step inserted `RouteComponent` rather than `Button`. The stage log and the import closure separate those two inserts. The style gate does not separate a moved source range from a changed declaration value. On this edit the values are unchanged.

The stage log is the transcription's insert order. The release binary prints the finished set and does not print the insert step. `Button`'s file record and component body are identical across the pair, and `button.tsx` is outside the reverse closure, so the shared predicate does not depend on component equality.

## Verification

`python3 -m unittest cause_test.py` passed 7 tests locally and on the host (`cmd_rcdwnlopdq3r`, exit 0, 2026-11-29T22:30:14.634Z). `python3 freeze.py` wrote the report (`cmd_j3edw2eioogq`, exit 0, 2026-11-29T22:30:40.956Z). A local replay of the gzipped models matches that report. Report sha256 `8506d4e2bbf5bff53463ad9790245b8f1ebd860cdc990346ed3dd4281d2ca1d4`. Before gzip sha256 `a4d54b10b90342df5fa0008c937ff3af411860c45a3ee5544f6ab709ac7484f0`. After gzip sha256 `a2340156001f24d9aa2bcba1f0c64a94a655b967a020611e903dcfd402ee8451`.

The host is `bx_8n7e9nby` (`dui-render-web`). Resume was logged at 2026-11-29T22:29:41Z with `--no-env` and TTL 1800. `nextStartDollars` was 0. Included hours remaining were 295.98, above the 55.56 floor. Start counts before resume were 0/3/13 against 8/45/150. Ready state had `url` null, `desktopUrl` null, and inbound `boat-only`. The scratch was `/home/user/h3-invalidation-admin-button-cause`. The donor fixture was copied there, edited, and restored. Donor and scratch `forbidden.tsx` both hash to `5451c13f3f0bcdcbfb70283bde8daa1032670d402263ec1bb884c681702bdd3e`, and the donor porcelain is empty. Stop `stop_f3ff2ac44b6d6db3` completed unforced at 2026-11-29T22:32:23.660Z. Snapshot status completed, verified at 2026-11-29T22:32:23.547Z. `url` is null. Inbound stayed `boat-only`. No product tree was edited and nothing was committed. The host record is [evidence/host.json](evidence/host.json).
