English | [简体中文](../zh-CN/flutter-screen-effects.md) | [한국어](../ko/flutter-screen-effects.md)

# Flutter screen effects outside direct style writes

[Tables](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Start with a visible difference or a lost action.** Find the exact owner and member in [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv), then open the matching row from [`families`](../evidence/flutter/3.50.4/effects/families.tsv). For a conversion with surrounding inputs, start at [`bindings`](../evidence/flutter/3.50.4/effects/bindings.tsv). Work only on the part reached by the selected screen.

The [registry](flutter-registry.md) has 905 entries classified `unconverted`. This is a source classification. Some already contribute through context or drawing. Others describe content, environment, geometry or events. These are proposed checks at the pinned revision. Screen support remains `unverified`.

## Find a concrete comparison

| Area | Checks | Of 905 | Rule inputs | Look for |
| --- | --- | --- | --- | --- |
| [Space](flutter-context-boxes.md) | 22 | 81 | 81 | Insets, parent constraints, title fit, RTL |
| [Scroll](flutter-context-scrolling.md) | 21 | 35 | 58 | Viewport, header, wheel, thumb |
| [Paint](flutter-context-paint.md) | 16 | 56 | 242 | Clipping, images, font metrics and scale |
| [Controls](flutter-context-controls.md) | 15 | 44 | 46 | Focus, selection, elevation, overlays |
| [Parts](flutter-screen-parts.md) | 18 | 254 | — | Slots in controls, decoration, icons |
| [Values](flutter-screen-values.md) | 18 | 178 | — | Composite values, ranges, theme winner |
| [State](flutter-screen-states.md) | 18 | 182 | — | Lifecycle, environment, geometry and time |
| [Actions](flutter-screen-input.md) | 11 | 75 | — | Touch, keyboard, assistive action, displayed text |

`FX01–74` cover 427 rule inputs. Of those, 216 are among the 905, spread over 62 operations. Keep the other 12 operations to test related behavior. `FI01–65` handle the remaining 689 entries, including 2 mask callbacks with a [drawing route](flutter-screen-values.md#fi35). Count a spelling once. The same screen may need several checks.

## Decide what to inspect

| `when` | Inputs | Use |
| --- | --- | --- |
| `whenUsed` | 805 | Trace the actual consumer. Preserve the source, selected state and part. Check the outcome where it appears. |
| `geometryCheck` | 74 | Separate supplied geometry from measurements after layout. Never feed the expected rectangle back as a prediction. |
| `ownership` | 12 | Identify the app and OS portions, their actions and the limit of the host. |
| `defer` | 14 | Leave out debug data, cache limits, shader warmup and task switcher metadata. Reopen only on evidence of a screen consequence. |

Of 275 original `not-visual` entries, 71 relate to actions, 66 to layout, 47 to geometry, 22 to time, 22 to branches, 10 each to paint and assets, 5 to environment and 4 each to ownership and content. The 14 deferred entries above complete this group. The 261 candidates matter only when used.

## Choose the model evidence

| `inspect` | Inputs | First evidence and failure boundary |
| --- | --- | --- |
| `layout` | 372 | Capture parent limits, child order, direction, axis and units. Compare calculated bounds to independent measurements. A missing constraint can leave one axis open. |
| `paint` | 250 | Resolve the winner on its part and state. Keep a missing style concept in `unmodeledStyle`. Test drawing support with a concrete value. |
| `observe` | 74 | Tag source and coordinate space of rectangles and line metrics. A missing measurement stays unknown. |
| `action` | 73 | Keep target, enabled state, focus, semantic action and next selected state. An unobserved callback leaves the transition open. |
| `branch` | 40 | Follow actual slot, route or theme choice. Compare empty and populated branches. Retain a placeholder for an unavailable builder result. |
| `asset` | 27 | Require resource key, scale and selected frame. Check load, failure and fallback from declared inputs. |
| `timeline` | 24 | Record the triggering event, sampled time and eventual rest. A midpoint cannot establish the last frame. |
| `environment` | 15 | Keep viewport, insets and display features with the selected view. Require a known ratio for physical conversion. |
| `external` | 12 | Keep requested state and actual OS result distinct. Label the unavailable surface and preserve the app beneath. |
| `content` | 4 | Retain actual text and slot identity. Check visible truncation and accessible name separately. |
| `defer` | 14 | Require an observed UI dependency before opening work. |

## Resolve one difference

1. [An icon changes size](flutter-context-paint.md#fx67). For `SC078` keep the size 20, state and font fixed. Compare scaling off and on with 1.5. Look for 30 in box width, height and font size. Compare against the SDK scale at 20 and require a second base size for nonlinear scaling.
2. [A control vanishes](flutter-context-paint.md#fx13). Check intentional clip removal, replacement, zero space and offstage state before declaring an unsupported drawing. Compare the next touch and [semantic label](flutter-screen-input.md#fi59) separately.
3. [A header changes](flutter-context-scrolling.md#fx41). In `SC099`, minimum height is context. The main input is the visibility flag. Hold the title and scroll across the threshold. Compare frame time, title geometry, opacity and the action still reachable underneath.

Keep [declaration](flutter-registry.md), [host observation](flutter-host.md), [conversion](flutter-screen-fields.md), [drawing](flutter-paint-evidence.md) and [independent comparison](flutter-paint-cases.md) separate. Reuse the same versioned model in both viewers. Hold source, state, view, time and assets constant. Record an unsupported draw with its reason. A passing example cannot establish support for its family.
