# Declaration positions and inherited style fan-out

On shadcn-admin `e16c87f213a5ba5e45964e9b67c792105ec74d26`, shortening the heading in `src/features/errors/forbidden.tsx` shifted style declarations by three bytes. When the experimental invalidation policy compared those positions, the server selected 16 screens. Excluding positions from the comparison reduced that set to six while preserving the original model. Two controls changed the resolved color or the declaration order in a copy of the model. Both kept all 16 screens selected. The measured outcome is the server's selection for a single edit.

The product pin is `0234313be1325619abf88a34d38d9b38507963cc`. The neutral computation is `select_invalidation` in [invalidation-paired/overlay.py](../invalidation-paired/overlay.py), transcribed by `neutral_stages` in [invalidation-admin-button-cause/cause.py](../invalidation-admin-button-cause/cause.py). The frozen inputs are [before.json.gz](../invalidation-admin-button-cause/evidence/before.json.gz) and [after.json.gz](../invalidation-admin-button-cause/evidence/after.json.gz). [control.py](control.py) keeps that transcription and replaces only the equality used for the style gate. [evidence/report.json](evidence/report.json) is the run.

The old equality compares `style` and `unresolvedStyle` records complete, including `from.location`. The intervention removes `from.location` from mapped declarations and `location` from unresolved declarations, then compares the lists in order. It still compares `property`, `value`, `when`, `from.syntax`, and `from.text`. It does not write those fields, or the locations, out of the model.

## What the frozen declarations can represent

The before model has 750 style declarations. Every one has `property`, `value`, and `from`. `from` has `syntax`, `text`, and `location`. None has `when`, `important`, or `priority`. Schema v1 has no importance or priority field on a style declaration. A same-value priority change cannot be represented on this pair, so there is no priority counterexample.

Declaration order is representable. `ForbiddenError` has one element, `root.children[0]`, with two `direction` declarations: `row` from `flex` at index 4, then `column` from `flex-col` at index 7. The canvas renderer maps `direction` to `flex-direction` and calls `setProperty` in list order, so the later declaration wins. On the frozen element the winner is `column`.

## Title-only edit

The committed pair is the old and new input. Two elements in `ForbiddenError` have style lists that differ. Both lists match after declaration positions are removed. Paired `from.location` numeric fields differ by `0` or `-3`. The heading text still changes, from `Access Forbidden` to `Trace 1440 01`, so `ForbiddenError` stays in the direct set. Ignoring unresolved locations as well as mapped positions produces the same gate, components, and screens. The first mapped declaration still carries provenance after the run: class `h-svh` at `forbidden.tsx` line 8, column 21, start 246, end 251. Both model digests are unchanged.

| Policy | Reason | Components | Screens |
|---|---|---|---|
| Full record | `neutral-fact-and-inherited` | `ForbiddenError`, `RouteComponent`, `Button` | 16, the historical neutral set |
| Ignore declaration positions | `neutral-fact-and-shared` | `ForbiddenError`, `RouteComponent` | the six route screens |

`Button` is inserted only by the inherited walk, and only under the full record. The intervention does not insert it. The shared-importer step still inserts `src/routes/_authenticated/errors/$error.tsx#RouteComponent`. The ten screens present only while `Button` is included are `route:/`, `route:/401`, `route:/404`, `route:/500`, `route:/503`, `route:/apps`, `route:/chats`, `route:/clerk/user-management`, `route:/tasks`, and `route:/users`. The six that remain are `route:/403`, `route:/errors/forbidden`, `route:/errors/internal-server-error`, `route:/errors/maintenance-error`, `route:/errors/not-found`, and `route:/errors/unauthorized`.

The full-record component and screen lists match `neutral_stages` with its original equality, and they match the historical neutral row.

## Resolved color change

The value pair is the frozen after model against a copy. One declaration changes: `root.children[0].children[2].style[1]`, property `color`, token `src/styles/theme.css#--color-muted-foreground`, class `text-muted-foreground`. The resolved color changes from `#62748e` to `#112233`. The token, class text, syntax, and source location stay. The canvas reader paints a token from its resolved color. This copy is not a new extraction.

Both policies open the gate on `ForbiddenError`, use reason `neutral-fact-and-inherited`, and select the same three components and the same 16 screens as the historical neutral row. No component or screen is added or dropped by ignoring positions.

## Order counterexample

The order pair is the frozen after model against a copy that swaps the two `direction` declarations on `root.children[0]`. Each declaration keeps its value, class text, and source location. The list was `row` from `flex`, then `column` from `flex-col`. After the swap the later declaration is `row`. The multiset of position-stripped declarations is the same. This copy is not a new extraction.

Both the full record and the intervention open the gate and select the same three components and 16 screens. A diagnostic equality that also discards list order leaves the gate closed, omits `Button`, and returns the same two components and six screens as the title-only intervention. Order is the supported same-value counterexample. Priority is not supported on these declarations.

## Limits

The value and order pairs are in-memory edits of the frozen after model. `when` is part of the comparison, and this model has none. `from.syntax` and `from.text` stay in the comparison, so a class-text change with the same value and order would still open the gate. The shared-importer step is untouched: a closed gate still selects `RouteComponent` and the six route screens, including the five unchanged error cards from the shared-instance control. The walk follows component instances inside `ForbiddenError`. It does not compute CSS inheritance. No save was timed.

## Verification

`python3 -m unittest control_test.py` passed 9 tests on Boat `bx_b2433yv3` (`dui-render-forms`, small, Python 3.12.3) at 2026-11-29T23:01:42.128Z, command `cmd_zst5ps8agf75`, exit 0, 0.271 seconds. `python3 control.py` wrote the same 18,254-byte report, sha256 `8ff58158e1dd40b01e3fc4da99a641d267f3d8fb84ebb6af650cd91d0afd25d1`, command `cmd_kr9dewxmx6l6`, exit 0. The transferred archive sha256 was `318a532ef08d0adcea42e064f502d50d7d7163ecd7d4d518178005fe8fc29d09`, command `cmd_kgumx5bo6xln`.

Resume was logged at 2026-11-29T23:00:34Z with `--no-env` and TTL 1800. `nextStartDollars` was 0. Included hours remaining were 295.94, above the 55.56 floor. The start log counted 0/5/16 against 8/45/150. The limits API counted 0/4/11. Active sandboxes were 0, and this VM was stopped with a completed snapshot from 2026-11-29T22:44:09.094Z. Ready state had `url` null, `desktopUrl` null, inbound `boat-only`, and `archiveAfter` 2026-11-29T23:30:35.970Z. `boat push` and `boat ssh` returned 403 `inbound_closed`. The inputs went through `boat exec` into `/tmp/style-value`. Stop `stop_6f4f502b4b9ef988` completed unforced at 2026-11-29T23:02:01.714Z. Snapshot status completed, verified at 2026-11-29T23:02:01.647Z. `url` is null. Inbound stayed `boat-only`. After that stop, `boat list` showed `bx_8n7e9nby` idle. This run did not resume or stop it. The host record is [evidence/host.json](evidence/host.json).
