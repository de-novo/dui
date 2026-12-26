# iOS shadow routes

This change affects the offline native conversion tools. It adds no iOS device reference, renderer support or GPUI examples. The [existing SDK evidence, captures and clips](../ios-shadow-contracts/README.md) stay pinned to `fc86c33fde75e4c705854c44da90cb3203c7bf68`.

## Reading the route table

The [matrix convention](../../../docs/en/platform-inventory.md) includes companion defaults and conditional writes. UIKit uses bounds or an explicit path. Only CALayer can cast from the alpha of composited contents. The UIKit color, offset, opacity and radius bindings therefore lose their four filter routes. Both path spellings still share a shadowOutline reader that distinguishes explicit nil from an unreadable value.

[All 50 original routes](routes.tsv) are classified using rows 03–05 of the original sheets with the same non-default color and 30 single-occurrence omissions. Each probe also replaces that occurrence in place, retaining the active group. The two converters agree on all 90 results and reproduce the original [omission table](../ios-shadow-contracts/pairs.tsv) exactly. The classification counts distinct registered input/property pairs.

| Class | UIKit | CALayer | What the probe established |
|---|---:|---:|---|
| Direct | 6 | 10 | Changing a member changes a value present on both sides. Offset controls X and Y, radius controls blur, color and opacity control color, and path controls outline. CALayer also reads the four non-path members into its alpha filter. |
| Activation | 4 | 4 | Removing opacity disables X, Y, blur and spread. Changing a positive opacity leaves their values alone. |
| Companion | 8 | 8 | Color co-writes X, Y and blur. Offset co-writes blur and color. Radius co-writes X, Y and color. Each value comes from another member or its default. |
| Constant | 3 | 3 | Color, offset and radius co-write zero dp spread. None supplies a spread length. |
| Removed | 4 | 0 | The UIKit bindings cannot produce a filter. |

Of the 46 remaining routes, 24 change on omission and 22 do not. The latter 22 include the 16 companions and six constant spreads. A path can select a different representation of the whole group without supplying the other values. The probe counts only its registered outline destination. The four old mixed-family alias templates are replayed separately and remain diagnosed. The normal comparator and its negative controls are unchanged.

## Denominators

| Revision | Native links | Standard observed | Standard residual | With omissions observed | With omissions residual |
|---|---:|---:|---:|---:|---:|
| Frozen | 14,557 | 13,172 | 1,385 | 13,181 | 1,376 |
| After merging main | 14,560 | 13,173 | 1,387 | 13,182 | 1,378 |
| Corrected routes | 14,556 | 13,173 | 1,383 | 13,182 | 1,374 |

The middle row accounts for the three routes added upstream. GTK backgroundClip has a witness. Compose elevationUnderBox and overflowClipRadius remain unobserved. The audit checks both historical residual digests after accounting for those three additions and the four retired routes. All 5,725 linked spellings still have a witness, including 3,731 aliases (previously 3,735). The iOS row retains 908 linked spellings with 436 aliases (previously 440). Standard omissions leave 31 shadow routes without a witness. The extra omissions account for nine of them.

## Reproduce

Use the same macOS host requirements as the [original replay](../ios-shadow-contracts/README.md#replay) with Node dependencies installed, the frozen and merge git objects, and the current revision checked out. The audit logs destinations in a temporary source export. It does not modify the gate in the checkout.

```sh
nice -n 10 bash .github/pr-evidence/ios-shadow-routes/replay.sh "$(mktemp -d)/replay"
```

The host validates both models and renders each through draw-models. For each of 390×844 and 1440×920, the full and opacity-omitted sheets match the frozen model hashes, raw RGBA bytes and pinned PNGs. All 3,307,920 compared pixels agree and the host reported no unresolved or unrenderable entries. This checks for converter regressions on these sheets only. It leaves the original limits on transparent interiors and platform fidelity in place.
