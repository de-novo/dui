# Cal.diy empty-state workspace control

The prior authenticated dataset was reused on Boat Linux with release commit `4cdfcef` and upstream `ae027bb`. Only the project-relative slot IDs and entry-prop locations changed. The populated listing showed the same two event titles in order at both widths.

Selecting the workspace and the real route page as an explicit entry did not reach the listing. The wrapper's imports through the app's `~/*` mapping and its application-relative base URL remained external. The selected workspace has no root tsconfig; the app declares both settings in its nested tsconfig. The archive validator correctly rejected otherwise identical query-slot inputs because those components were absent.

Selecting the workspace and the listing file as an explicit entry reached the sibling package's empty component. Its caller became an unsupported-prop placeholder. The component declares a renamed binding (`Icon: icon`); extraction exposes its local binding as its public slot. Removing only that attribute in a reversible source experiment changed the real call site to an instance of the expected component. The independent three-way fixture reproduced this distinction. The upstream file was restored and its diff checked.

| Explicit listing entry | 1440×920 | 390×844 |
|---|---|---|
| Same-input populated title check | 2/2 | 2/2 |
| Positive empty heading | absent | absent |
| Captured empty card | [Desktop](workspace-direct-empty-1440.png) | [Mobile](workspace-direct-empty-390.png) |

The original whole-route desktop/mobile measurements remain in the parent directory. This diagnostic selects a listing entry and measures its rendered contents. Localized headline calls remain opaque in the current model. See [the independent source regression](https://github.com/de-novo/dui/issues/492), [its controls](renamed-control.json), and [the Cal source experiment](cal-counterfactual.json).
