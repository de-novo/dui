# Android round 2

Research measurement of `layout.overlay` child clip and the 16 `platform-mapping-rules` draw operations.

The recorded run is `experiments/style-wrapper-round2/android/evidence/results.json` (`status` `recorded`). Plates are `evidence/plate-clip-390.png`, `evidence/plate-clip-1440.png`, `evidence/plate-rows-390.png`, and `evidence/plate-rows-1440.png`. Per-arm PNGs sit beside them. `evidence/clip-plan.json` is the plan that run consumed. The source policy below was tightened after that capture. For the four measured Box lists the tightened policy assigns the same `childClip` values the run used.

## Oracle

Captured 2026-11-28T18:45:34Z through about 18:49Z on Boat `bx_yvwx9hk6` (`dui-render-grid`). `host.txt` uname is `Linux box-node-ea9eabfd90345d86 6.8.0-117-generic`. JDK `21.0.13.1`. Gradle 8.12. `ANDROID_HOME=/home/user/android-sdk`. `emulator` was empty. `/dev/kvm` was present and unused.

`results.json` `oracle.label`:

`org.robolectric:robolectric:unknown @GraphicsMode(NATIVE) @Config(sdk=33) android.graphics.Canvas. Compose pixels are captureToImage when that call returns, otherwise ComposeView.draw onto the same native Canvas. View pixels are View.draw. Not an emulator framebuffer. HardwareRenderer.syncAndDraw is not called.`

`robolectricPackageVersion` is null. The dependency declared in `build.gradle.kts` is `org.robolectric:robolectric:4.16.1`. SDK reported at runtime is 33. Java `21.0.13.1`. OS `Linux amd64 6.8.0-117-generic`.

Every Compose capture kind in this file is `compose-view-draw-after-ComposeTimeoutException`. `captureToImage` did not return a bitmap. View captures are `view-canvas-draw`. `nativeProbe.matchesDrawnColor` is true for a red pixel `[255, 0, 0, 255]` on `android.graphics.Canvas` / `ARGB_8888`. `compositor.constructed` is true. `syncAndDraw` is `not called: HardwareRenderer needs a Surface, and no emulator framebuffer is available`.

Classpath probe: `recyclerView` false, `navController` false, `material3Button` false. Those artifacts were not added.

Density on the clip layouts and on `length.resolve` is 1.0. Viewports are 390×844 and 1440×920. The fixtures are fixed dp, so the two widths are density replicates. Reference repeat `deltaOver20` is 0 on every clip pixel row and every mapping row at both widths. Nonblank counts pixels whose red, green, or blue channel is below 250. `withinComposeRepeat` / `visualWithinRepeat` is true when the compared `deltaOver20` is at most the Compose repeat `deltaOver20`. View pixels are observations. They are not the candidate.

`ClipIsolateTest.kt` was not executed. It is not evidence.

## Clip policy

`explainChildClip` in `clip-policy.mjs` classifies one Box from that Box's modifier list.

- `background`, and any name the caller lists in `proved`, are paint-plain. A proved body is an assertion that the modifier neither clips nor moves the clip rectangle.
- `offset`, `size`, `padding`, and `requiredSize` do not clip by themselves. Their order around `clipToBounds` is an unresolved diagnostic unless the whole list is a signed operation.
- An unknown name such as `decorate` is `unresolved` with diagnostic `opaque modifier "decorate" is unresolved until its body is proved`. The same list with `{ proved: ['decorate'] }` is `visible`.
- `['clipToBounds', 'padding']` and `['padding', 'clipToBounds']` are both `unresolved`, with different diagnostics: `order-sensitive bounds change is not modeled: clipToBounds, padding` and `order-sensitive bounds change is not modeled: padding, clipToBounds`.
- Shaped `clip(...)`, `graphicsLayer(clip=true)`, `opaque: true`, a non-Box, and a missing modifiers array stay `unresolved`.
- Another parent's clip is not an input. An unresolved inner list leaves an ancestor's `bounds` result in place.

Signed operations:

| name | modifiers | childClip |
| --- | --- | --- |
| `box-empty` | `[]` | visible |
| `box-offset-size-background` | `offset`, `size`, `background` | visible |
| `box-clipToBounds` | `clipToBounds` | bounds |
| `box-offset-size-clipToBounds-background` | `offset`, `size`, `clipToBounds`, `background` | bounds |

Measured cases, and the `childClip` the pixel run applied:

| case | signed operation | childClip |
| --- | --- | --- |
| positive parent | `box-offset-size-background` | visible |
| negative-origin parent | `box-offset-size-background` | visible |
| nested-mixed ancestor | `box-offset-size-clipToBounds-background` | bounds |
| nested-mixed inner | `box-offset-size-background` | visible |
| opaque-unresolved | none (`graphicsLayer(clip=true)`, `opaque: true`) | unresolved |

`clipChildrenFor` maps `visible` to false, `bounds` to true, and `unresolved` to null. Ownership sets `clipChildren` on each owned `FrameLayout` from that value and leaves `unresolved` at the framework default. It does not assign the unowned viewport root. Blanket sets the root and every owned frame to false. Default assigns nothing.

Geometry, density 1: parent `(28, 18)` 160×90 `#e7e1d6`; positive child `(24, 16)` 36×20 `#921c36`; negative child `(-24, -16)`; ancestor `(10, 10)` 180×110 `#c4b8a4`; inner local `(20, 16)` 100×60. Background `#ffffff`.

## Clip measurement

Compose child ink is the reference. Layout rectangles matched across default, blanket, and ownership, so clip mode did not move layout. Child rects: positive `(52, 34)` 36×20; negative-origin `(4, 2)` 36×20; nested `(6, 10)` 36×20.

`deltaOver20` against Compose, child ink, and (nested only) child-colored pixels outside the ancestor rect. The same numbers were recorded at 390 and 1440. Compose repeat `deltaOver20` was 0.

| case | compose ink | default | blanket | ownership |
| --- | --- | --- | --- | --- |
| positive | 720 | 0 over20, ink 720, within repeat | 0 over20, ink 720, within repeat | 0 over20, ink 720, within repeat |
| negative-origin | 720 | 672 over20, ink 48, max delta 227 | 0 over20, ink 720, within repeat | 672 over20, ink 48, max delta 227 |
| nested-mixed | 640 | 592 over20, ink 48, max delta 156, outside 0 | 80 over20, ink 720, max delta 227, outside 80 | 592 over20, ink 48, max delta 156, outside 0 |

Negative-origin samples at the child center and outside the parent: Compose and blanket are child `#921c36` `(146, 28, 54)`. Default and ownership are white `(255, 255, 255)`.

Nested samples: outside the ancestor `(8, 20)`, Compose and ownership are white and blanket is the child color. Inside the ancestor and outside the inner `(16, 20)`, Compose is the child color and ownership is the ancestor `#c4b8a4` `(196, 184, 164)`.

Ownership flags on negative-origin: root `clipChildren` true, owned parent `childClip` `visible`, `clipChildren` false, `applied` true. The owned flag was set. Ink still matched default. Blanket's matching ink comes with root `clipChildren` false.

Nested ownership owned flags: ancestor `bounds` / `clipChildren` true, inner `visible` / `clipChildren` false, root true. Ancestor outside-ink stayed 0, which is the Compose count. The band inside the ancestor was not painted. Blanket painted 80 child pixels outside the ancestor; Compose painted 0.

Opaque case: `candidate` false, `childClip` `unresolved`, `ownershipClipChildren` true, `ownershipLeftFrameworkDefault` true. No plate. Target pixels are not a candidate.

`withinComposeRepeat` holds for ownership on positive only. It does not hold for ownership on negative-origin or nested-mixed. Default exceeds the repeat on both of those. Blanket is within the repeat on negative-origin and exceeds it on nested-mixed, where its outside-ancestor child ink is 80 against Compose's 0.

## Mapping rows

Sixteen registry ids. Compose reference versus a registry `plan.operation` View replay, a negative twin, a repeat, both viewports, nonblank counts, and plates. A row is a pixel candidate only when the harness left `candidate` true and `visualWithinRepeat` is true. Navigation, the list View replay, Material stand-ins, modifier order, and CompositionLocal versus a theme attribute are not candidates. `adapter-items` and `navigate` were skipped for the blockers below.

Numbers below are the 390 viewport. The 1440 viewport repeated them, except `text.run`'s negative width.

| id | operation | what was recorded | pixels | candidate |
| --- | --- | --- | --- | --- |
| flow.block | vertical-layout | gap 12 on the positive arm and 0 on the negative arm, Compose and View | deltaOver20 0, nonblank 2800 / 2800 | yes |
| flow.inline | styled-text | icon present on the positive arm and absent on the negative arm, both engines | deltaOver20 70, max 229, nonblank 329 / 329 | no |
| layout.axis | linear-layout | icon to the right of the label on the positive arm; icon below the label on the negative arm; both engines | deltaOver20 0, nonblank 1818 / 1818 | yes |
| layout.grid | grid-layout | span width 108 and cell width 54 on the positive arm; both 54 on the negative arm; both engines | deltaOver20 972, nonblank compose 3888, view 2916 | no |
| layout.overlay | layered-views | positive child offset 24, 16 on both engines. Negative View offset 0, 0. Compose did not record parent/child placement on the negative arm | deltaOver20 0, nonblank 14400 / 14400 | yes, for the positive pixels |
| text.run | layout-text | positive 90×91 on both engines. Negative height 19 on both. Negative width 390 on Compose and 420 on View at the 390 viewport; both 420 at 1440 | positive deltaOver20 0, nonblank 1135 / 1135 | yes for the positive pixels. The 390 negative width disagrees. Font scale was not swapped |
| image.fit | scale-image | positive bounds `(8, 8)` 48×32, left-edge sample not red, both engines (crop). Negative View left-edge sample is red (`FIT_CENTER`). Compose did not record an image rect on the negative arm. Intrinsic 80×40 | positive deltaOver20 0, nonblank 100 / 100 | yes for the positive crop. The fit twin is a View sample |
| control.edit | editable-text | View text `Ada` / empty. BasicTextField, not Material. Decoration and IME were not run | deltaOver20 249, nonblank 175 / 175, negative compose nonblank 0 | no |
| control.action | button | View text `Save`, width 72. Positive `isEnabled` false and `performClick` still ran the listener (`clicked` true). Negative `isEnabled` true and `clicked` true. Foundation clickable box versus `android.widget.Button`. material3 loadable false | deltaOver20 321, nonblank 2286 / 2264 | no |
| list.items | adapter-items | Compose keys `a`, `b` on the positive arm and none on the negative arm. View not drawn | compose nonblank 3000, view absent, `visualWithinRepeat` null | no. Blocker below |
| scroll.axis | scroll-container | positive lower stripe `(22, 116, 92)` and overflow white, both engines. Negative lower stripe `(146, 28, 54)` and overflow white, both engines | deltaOver20 0, nonblank 1860 / 1860 | yes |
| navigation.destination | navigate | no viewport, no bitmap | none | no. Blocker below |
| style.winner | resolve-attributes | positive edge sample burgundy on both engines. Negative View edge stayed burgundy. Compose did not record the card rect on the negative arm | deltaOver20 0, nonblank 2640 / 2640 | no. Agreement is not a modifier-order result |
| style.default | resolve-theme | positive Compose sibling `(17, 17, 17)`, View sibling `(250, 250, 250)`. View resolved `android.R.attr.colorBackground` to `-328966` (`#fafafa`). Negative siblings both `(146, 28, 54)` | deltaOver20 320, nonblank 640 / 320 | no |
| length.resolve | resolve-dimension | positive child width 100, parent 200, dp width 48, both engines, density 1. Negative child 10 and parent 200 on both. Compose did not record the dp rect on the negative arm; View dp width stayed 48 | deltaOver20 0, nonblank 2368 / 2368 | yes for the positive widths. A second density was not configured |
| paint.order | order-by-z | positive overlap sample `(22, 116, 92)` on both engines. Negative View overlap `(146, 28, 54)`. Compose did not record the overlap on the negative arm | deltaOver20 0, nonblank 3560 / 3560 | yes for this software-canvas overlap sample. `HardwareRenderer.syncAndDraw` was not called |

`layout.grid` Compose reference is `LazyVerticalGrid`. foundation-layout 1.7.5 has no non-lazy Grid. The span widths matched and the ink did not.

`flow.inline` drew the mark as a sibling box. A `Spannable` replacement span was not measured.

`list.items` blocker: `androidx.recyclerview.widget.RecyclerView loadable=false`. The prior scratch has no recyclerview artifact, and this run did not add one. Compose LazyColumn was measured. No adapter-items replay pixels were used as a candidate. The positive Compose keys are `a` and `b`. That does not show whether a later key was composed.

`navigation.destination` blocker: `androidx.navigation.NavController loadable=false`. navigation-compose is not in the prior Robolectric scratch, and this run did not resolve it. No back stack was executed. A screenshot is not a destination or back-stack oracle.

## Reproduce

On the Linux boat, from a tree that contains `experiments/platform-style-rules` and this directory:

```sh
bash experiments/style-wrapper-round2/android/run.sh
```

`run.sh` sets `JAVA_HOME` default `/usr/lib/jvm/java-21-openjdk-amd64` and `ANDROID_HOME` default `/home/user/android-sdk`, runs `node --test clip-policy.test.mjs`, writes `evidence/clip-plan.json` and `evidence/rows-plan.json`, then `gradle --no-daemon testDebugUnitTest --tests sh.dui.round2.Round2Test`. A re-run overwrites `evidence/`. The policy unit test also runs on a machine without the SDK:

```sh
node --test experiments/style-wrapper-round2/android/clip-policy.test.mjs
```

JUnit records measurements. A pixel disagreement does not fail the test. A harness exception does.

## Which fields reached the View

The general 16-row pilot passes `plan.operation` to `renderRow` and `drawRow`. The drawing code selects sizes, strings and other values using a fixture flag. The `consumed` entry in the original JSON copies `plan.fields` into the report. Those values did not enter that drawing call. Positive or negative agreement therefore establishes a toolkit control for these fixtures. A wrapper verdict requires a target that actually reads the changed field. The separate clipping experiment does read each owned frame’s `childClip`.

An independent check decoded the saved reference, replay, repeats and both negative PNGs. For `style.winner`, reversing the modifier order changed 2,448 reference pixels and zero View pixels at both widths. For `control.action`, neither side’s positive and negative pictures distinguished enabled from disabled. [Comparison script](../android-pixel-check.mjs) · [Counts for all available pairs](../android-negative-results.json)
