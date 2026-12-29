English | [简体中文](../zh-CN/flutter-resource-scenarios.md) | [한국어](../ko/flutter-resource-scenarios.md)

# Flutter resource scenarios

Proposed observations for [#2038](https://github.com/de-novo/dui/issues/2038) and [#2048](https://github.com/de-novo/dui/issues/2048). Use [host limits](flutter-host.md) and [the frame record](flutter-observations.md). Keep build, target, fixture, bundle identity, byte hashes, density, locale, theme and clock fixed except for the stated change. Compare declaration, resolved selection, model, paint and independent result. Each new execution and pixel comparison is `unverified`. Use only authorized local inputs. No live network is required.

## [Inclusion and lookup](flutter-assets.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| R01 | `assets/` · `2.0x/` · `nested/` | Compare direct files and density variants against ordinary nested files. Declare the nested directory separately, then remove the main file. Record the manifest and actual keys. <a id="case-r01"></a> |
| R02 | `platforms: [ios]` · `flavors: [red]` | Choose `red` then `blue` for Android, iOS and `tester`. The test target can admit a file excluded on Android. The flavor restriction still applies. <a id="case-r02"></a> |
| R03 | `dependencies` ↔ `dev_dependencies` | Use an exclusive development dependency, then a shared dependency. Compare eligibility before reading the test cache and app bundle. <a id="case-r03"></a> |
| R04 | Same key, conflicting flavors or shader overlap | Check validation before filtering. Keep the failure and previous bundle separate. A stale image must not count as a fresh success. <a id="case-r04"></a> |
| R05 | Transformer order `A → B` ↔ `B → A` | Hold the source name fixed. Compare dependencies, output digests, equality and invalidation. Include a failed second transformation. <a id="case-r05"></a> |
| R06 | `DefaultAssetBundle` ↔ `rootBundle` | Supply distinct bytes for one key. Replace only the inherited bundle. Compare reads through context with direct root reads and separately evict caches. <a id="case-r06"></a> |
| R07 | 51,199 · 51,200 · 51,201 bytes | Use valid multibyte text then malformed input. Compare inline decoding below 51,200 and scheduled decoding at or above it. Repeat after bypass and eviction. <a id="case-r07"></a> |
| R08 | Absent key · deferred entry · empty data | Inspect the binary index, delivered file and load exception independently. A listed key alone cannot establish availability. <a id="case-r08"></a> |

## [Images](flutter-images.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| R09 | `1x, 3x` · DPR `1.99 → 2 → 2.01` | Expect `3x → 1x → 3x` by the low-density rule and lower tie. Record logical and physical dimensions independently. <a id="case-r09"></a> |
| R10 | `Image.asset` · `scale: 1.0` ↔ `null` | Use a missing base and available alternatives. Check exact-key failure versus automatic variant choice. <a id="case-r10"></a> |
| R11 | Same path in two packages | Vary only package, then bundle, then scale. Compare cache keys, file digests and model references. A shared path may hide different images. <a id="case-r11"></a> |
| R12 | `400 × 200` → `600 × 100` | Compare `exact` at `400 × 100` with `fit` at `200 × 100` without upscaling. Compare final crop and box separately. <a id="case-r12"></a> |
| R13 | `400 × 200` · width 41 · DPR 2.5 | Enable logical cache sizing and compare the derived `103 × 51` with actual decoder dimensions. A zero cache width is a separate assertion case. <a id="case-r13"></a> |
| R14 | `pending` · `live` · `keepAlive` | Remove the listener, evict, then reattach. Repeat with an entry above the retention budget. Compare live reuse and key membership. <a id="case-r14"></a> |
| R15 | `gaplessPlayback` · `errorBuilder` | Switch from a decoded image to delayed failure. Compare old pixels, placeholder, first frame, error subtree and semantics before and after the switch. <a id="case-r15"></a> |
| R16 | `repetitionCount: -1` | Bound observation by a frame limit and a clock. Record frame index, duration, listener loss and resume. Do not wait for all activity to stop. <a id="case-r16"></a> |

## [Fonts](flutter-fonts.md) and [icons](flutter-icons.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| R17 | `weight: 450` · `FontWeight(450)` | Compare manifest validation with the runtime style domain. Change a face declaration without changing the bytes. Record the actual matched style or mark it unknown. <a id="case-r17"></a> |
| R18 | `fontWeight: 450` · `wght: 600 → 700` | Supply both axis entries in order. Compare requested style 450, final coordinate 700 and measured advances with a variable and a static face. <a id="case-r18"></a> |
| R19 | `package: 'p'` · `fontFamily: null` | Check `packages/p/null` and fallback prefixes. Repeat with a prequalified family, a duplicate entry and mixed Hangul, Latin and emoji. <a id="case-r19"></a> |
| R20 | `FontLoader` · partial failure | Resolve the first file, fail the next future, then try adding and loading again. Check registrations, `StateError`, notifications, wrap, baseline, caret and selection. <a id="case-r20"></a> |
| R21 | `FlutterTest` · `Ahem` · unknown family | Compare explicit and unknown requests with automatic asset fonts disabled. Check test manager reachability before attributing a substitution. Compare a device result independently. <a id="case-r21"></a> |
| R22 | `Icons.adaptive.share` · `Icons.adaptive.more_rounded` | Change the target, then only the theme platform. Compare `share` and `ios_share`, `more_vert_rounded` and `more_horiz_rounded`. Retain an unknown target. <a id="case-r22"></a> |
| R23 | `share` · `share_up` · `square_arrow_up` | In Cupertino compare 3 names, 2 points and 1 glyph in the full font. Repeat with the delivered subset. Also test a Material scalar above `U+FFFF`. <a id="case-r23"></a> |
| R24 | `Icon(null)` · `applyTextScaling` · RTL | Compare a labelled empty box with a real glyph. Toggle scaling, large text and dark theme. Check box, ink, mirror flag and exclusion of internal text semantics. <a id="case-r24"></a> |
| R25 | `recorded_uses.json` · `IconData` | Compare absent recordings, nonconstant use, no use and a known used point. Separate tool failure, logged family absence, retained dummy point and actual coverage. <a id="case-r25"></a> |

## [Animated icons](flutter-animated-icons.md) and [shaders](flutter-shaders.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| R26 | `add_event` · `event_add` · `ellipsis_search` · `search_ellipsis` | Compare the affected endpoints with their opposite endpoints. Require the same number of subpaths. Check the exact operation after each `Z` and inspect internal contours independently of parse status. <a id="case-r26"></a> |
| R27 | `list_view` · `arrow_menu` · RTL | Use progress `0, 0.5, 1` and an unknown input. Compare rotation with horizontal reflection at asymmetric features. Keep missing progress separate from zero. <a id="case-r27"></a> |
| R28 | `impellerc` · retry | Compare all requested stages with the retry excluding SkSL. Check whether the selected device and host each have an active stage. <a id="case-r28"></a> |
| R29 | `FragmentProgram.fromAsset` | Repeat a key with spaces before and after completion. Hold distinct shader instances, change a float on only one, compare both draws and dispose it. <a id="case-r29"></a> |
| R30 | `Paint.shader` ↔ `ImageFilter.shader` | Supply a first sampler only through the engine. Compare the paint assertion with filter input ownership, backend rejection and a missing extra sampler. <a id="case-r30"></a> |
| R31 | `getUniformVec2Array` · reload | Give elements 0 and 1 distinct values. Retain both handles across a uniform reorder. Compare their indices and output with fresh handles and a clean start. <a id="case-r31"></a> |
| R32 | `InkSparkle` · 240 ms | Compare first use before load and after load. Use seed 1337 at output ratios 1 and 2. Hold press, clipping, time and input resolution constant across backends. <a id="case-r32"></a> |
| R33 | `StretchEffect` · `-1, 0, 1e-10, 0.5, 1` | Vary axis and capability. Compare threshold, program readiness, identity, signed direction, effective scale, clipping and filter inputs. <a id="case-r33"></a> |

## [Compass sample](flutter-compass-assets.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| R34 | `botswana` · `320, 331` ↔ `okavango-delta` · `1762, 1767` | Choose one duplicate and save. Compare 1 selected reference against 2 matching input rows. Scroll both into view, check both labels and the booking list, then clear. <a id="case-r34"></a> |
| R35 | `slovenia` · `duration: 1.5, 2.5` | Inspect the empty evening group without inventing rows. Independently compare raw durations, typed values 1 and 2, and displayed labels wherever those inputs occur. <a id="case-r35"></a> |
| R36 | `assets/logo.svg` · `assets/user.jpg` · `CachedNetworkImage` | Hold local files and change the supplied external response from present to absent. Check SVG decoder, JPEG crop, cache, failure, theme and text scaling. A URL count cannot prove decoded pixels. <a id="case-r36"></a> |
