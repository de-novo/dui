# Android overlay pilot

Paired Compose reference and Android View replay of the registry `layout.overlay` plan. The plan is produced by [plan.mjs](plan.mjs) from [the registry](../../platform-style-rules/registry.mjs): source `compose` / `Box`, target `view` / `layered-views`. Parent offset stays `(28, 18)`. The positive child offset is `(24, 16)`. The negative-origin child offset is that pair with the sign flipped, `(-24, -16)`. Paint size and color stay in the authored fixture because lowering drops them: parent `160×90` `#e7e1d6`, child `36×20` `#921c36`, viewport background `#ffffff`. Viewports are `390×844` and `1440×920`.

The View replay places both layers in a `FrameLayout` with `Gravity.TOP|START` and the plan offsets as margins. `clipChildren` stays at the framework default. The Compose reference is a `Box` with the same offsets and sizes.

## Oracle

Emulator binary was absent (`command -v emulator` empty). `/dev/kvm` was present. The image had `adb` and `/usr/lib/android-sdk/platform-tools` only. No emulator framebuffer was captured.

Oracle label, from the run:

`org.robolectric:robolectric:4.16.1 @GraphicsMode(NATIVE) @Config(sdk=33) android.graphics.Canvas via Compose captureToImage and View.draw. Not an emulator framebuffer.`

What that run actually painted:

- Native probe: `Canvas.drawColor(#ff0000)` read back `[255, 0, 0, 255]` on `android.graphics.Canvas` / `ARGB_8888`. `nativeProbe.matchesDrawnColor` is true.
- Compose `captureToImage` threw `ComposeTimeoutException` on every pass. Pixels are from the attached `ComposeView.draw` onto the same native `Canvas` (`kind` `compose-view-draw-after-ComposeTimeoutException`).
- View pixels are `View.draw` onto that `Canvas`.
- `HardwareRenderer` and `RenderNode` constructed. `beginRecording` returned `android.graphics.RecordingCanvas`. `syncAndDraw` was not called: it needs a `Surface`, and there was no emulator surface.

Recorded density was not set by the harness. `DisplayMetrics` and Compose density were `1.0`, `densityDpi` `160`. Qualifiers: `en-rUS-ldltr-sw320dp-w320dp-h470dp-normal-notlong-notround-nowidecg-lowdr-port-notnight-mdpi-finger-keyssoft-nokeys-navhidden-nonav`. Logical viewports therefore matched pixel size.

Host: Boat sandbox `bx_yvwx9hk6`, Linux `6.8.0-117-generic` x86_64, JDK `21.0.13.1`, Gradle `8.12`, Node `24.22.1` (plan regenerated on the VM). Captured `2026-11-28T18:01:48Z`. No pixel counts were taken on the Mac.

## Counts

Nonblank means a pixel with any RGB channel below 250. Mismatch is the max absolute channel difference. Repeat is pass `a` against pass `b`. The `360×300` region is the top-left of the bitmap. Ink rects are exact authored colors. Parent area is `14400` px. Child area is `720` px.

| Case | Width | Nonblank Compose / View | Repeat delta>0 | View vs Compose delta>20 | Child ink Compose | Child ink View |
|---|---:|---:|---:|---:|---|---|
| positive | 390 | 14400 / 14400 | 0 | 0 | `(52,34) 36×20` count 720 | same, count 720 |
| positive | 1440 | 14400 / 14400 | 0 | 0 | `(52,34) 36×20` count 720 | same, count 720 |
| negative-origin | 390 | 15072 / 14400 | 0 | 672 | `(4,2) 36×20` count 720 | `(28,18) 12×4` count 48 |
| negative-origin | 1440 | 15072 / 14400 | 0 | 672 | `(4,2) 36×20` count 720 | `(28,18) 12×4` count 48 |

Positive layout rects from both engines are parent `(28,18) 160×90` and child `(52,34) 36×20`. Samples at the child center `(70,44)` are `[146,28,54]` (`#921c36`) and at the parent interior `(180,100)` are `[231,225,214]` (`#e7e1d6`) on both engines. Whole-frame and region deltas are 0, so the View replay does not exceed Compose repeat variation. `viewClipChildren` is true. The child sits inside the parent, so the clip does not change pixels. Parent exact count is `13680` (`14400−720`).

Negative-origin layout rects from both engines are parent `(28,18) 160×90` and child `(4,2) 36×20`. Compose paints all `720` child pixels, including the `672` that fall outside the parent, so nonblank is `15072`. View layout reports the same child rect, and `clipChildren` stays true, so only the `12×4` overlap is painted (`48` px). The other `672` child pixels are white. Max channel delta on those pixels is `227`. That exceeds Compose repeat variation, which is `0`. The expected child center `(22,12)` is `[146,28,54]` on Compose and `[255,255,255]` on View. Parent interior samples still match.

Plates are the top-left `220×130`, three columns: Compose, View, delta (`>20` red, `1…20` blue). [390](evidence/plate-390.png) · [1440](evidence/plate-1440.png). Row order is `negative-origin`, then `positive`.

Per-pass PNGs, [results.json](evidence/results.json), [plan.json](evidence/plan.json), and [host.txt](evidence/host.txt) are in `evidence/`.

## Reproduce

On a Linux x86_64 host with JDK 21, Gradle 8.12, and an Android SDK the build can write:

```sh
export JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64
export ANDROID_HOME=$HOME/android-sdk
bash run.sh
```

`run.sh` writes the registry plan into `evidence/plan.json` when `node` is on `PATH`, otherwise it copies [frozen-plan.json](frozen-plan.json). The scored task is `testDebugUnitTest`. This run used compile SDK 34, AGP `8.7.3`, Kotlin `2.0.21`, Compose BOM `2024.10.01`, and Robolectric `4.16.1`.
