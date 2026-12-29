English | [简体中文](../zh-CN/react-native-scenarios.md) | [한국어](../ko/react-native-scenarios.md)

# React Native screen scenarios

[UI map](react-native-ui.md) · [Find a component](react-native-views.md#cases) · [First screen](react-native-screen.md) · [Evidence rules](react-native-ui.md#layers)

For the first real comparison, use the [RNTester switch](react-native-switch.md#ownership). Keep the same screen and data on each OS. Repeat one change at a time and return to the starting state between trials. For a missing service, stale result or timeout, stop at the last confirmed stage.

1. [Identify the build](react-native-builds.md#join) and [check discovery](react-native-screen.md#probe). Establish both initial values in [RN104](react-native-screen-cases.md#series).
2. [Tap one control](react-native-screen-cases.md#rn105). Check both labels and values. Use the [refusal case](react-native-screen-cases.md#rn106) separately.
3. Compare [theme](react-native-screen-cases.md#rn110) and [font size](react-native-screen-cases.md#rn111) separately. Include [failure](react-native-screen-cases.md#rn113) and [independent regression checks](react-native-screen-cases.md#rn114).

<a id="topics"></a>

## Find a case by topic

The 170 links below lead to the original cases at the [RN 0.89.1 baseline](react-native-entry.md#inputs). Read the last column as the first fact to compare. Existing measurements keep their own scope. The end-to-end app checks for [#2241](https://github.com/de-novo/dui/issues/2241) remain `unverified`.

| Range | Topic |
| --- | --- |
| RN01–RN10 | [Inputs, overrides and hit testing](#public) |
| RN11–RN22 | [Actions, lists and event payloads](#events) |
| RN23–RN30 | [Transforms, paint and sizing](#paint) |
| RN31–RN48 | [View structure, scrolling and layout](#layout) |
| RN49–RN54 | [Build identity and host limits](#host) |
| RN55–RN67 | [Appearance, window, text and accessibility](#environment) |
| RN68–RN85 | [Gestures, animation and system surfaces](#gestures) |
| RN86–RN103 | [Official examples and reference images](#references) |
| RN104–RN114 | [First app screen and regression checks](#first) |
| RN115–RN120 | [Shared model and loss of information](#model) |
| RN121–RN139 | [Starter, menu, tabs and nested roots](#app) |
| RN140–RN146 | [Host view configuration](#config) |
| RN147–RN153 | [Android view updates](#android) |
| RN154–RN162 | [iOS view updates and reuse](#ios) |
| RN163–RN170 | [Fabric defaults and resets](#fabric) |

<a id="public"></a>

## Inputs, overrides and hit testing

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN01](react-native-entry.md#button) | Button title, color and disabled state | Label, color layer and delivered press |
| [RN02](react-native-prop-cases.md#press) | One action and two declarations | Which event type reached the handler |
| [RN03](react-native-prop-cases.md#progress) | Progress and visibility | Progress mode and visible track |
| [RN04](react-native-prop-cases.md#presence) | Missing, empty and present | Omitted data, null and the empty view |
| [RN05](react-native-prop-cases.md#image) | Children and refs | Accepted child and mounted target |
| [RN06](react-native-style-cases.md#order) | Add, override and remove one value | Final opacity after removal |
| [RN07](react-native-style-cases.md#touch) | Parent and child touch targets | Hit owner at both points |
| [RN08](react-native-style-cases.md#selection) | Selection and hovering | Selected range and cursor |
| [RN09](react-native-style-cases.md#values) | Similar values with different outcomes | Accepted value, type and unit |
| [RN10](react-native-style-cases.md#rtl) | Logical and physical edges | Resolved left and right padding |

[Topics](#topics)

<a id="events"></a>

## Actions, lists and event payloads

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN11](react-native-value-cases.md#modal) | Open and dismiss a sheet | Window lifetime and dismissal request |
| [RN12](react-native-value-cases.md#press) | Hold, move and release | Event order before and after movement |
| [RN13](react-native-value-cases.md#list) | Insert a row and approach the end | Identity of the row after insertion |
| [RN14](react-native-value-cases.md#sticky) | Stick a header and pull to refresh | First clipped row and refresh state |
| [RN15](react-native-value-cases.md#keyboard) | Edit a field and submit | Focus and submitted text |
| [RN16](react-native-value-cases.md#spin) | Stop and restart a progress indicator | Space left when animation stops |
| [RN17](react-native-event-cases.md#switch) | Toggle, accept, refuse and reset | Callback sequence and committed value |
| [RN18](react-native-event-cases.md#edit) | Edit, select and receive a late response | Selection endpoints and event count |
| [RN19](react-native-event-cases.md#layout) | Resize a label and enlarge the font | Measured box and line ends |
| [RN20](react-native-event-cases.md#range) | Read a range and invoke an accessibility action | Spoken value and invoked action |
| [RN21](react-native-event-cases.md#window) | Scroll one row into view | Visible share of the row and viewport |
| [RN22](react-native-event-cases.md#pointer) | Move two contacts over a scrolled child | Contact identity and coordinate space |

[Topics](#topics)

<a id="paint"></a>

## Transforms, paint and sizing

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN23](react-native-transform-cases.md#order) | Reverse two operations | Marker position in each order |
| [RN24](react-native-transform-cases.md#matrix) | Change the matrix shape | Translation and rejected matrix shape |
| [RN25](react-native-transform-cases.md#axes) | Keep units, origins and rejection together | Pivot and length reference |
| [RN26](react-native-paint-cases.md#color) | Resolve color before comparing pixels | Composited pixel over both backgrounds |
| [RN27](react-native-paint-cases.md#shadow) | Compare four ways to cast a shadow | Outline, blur and clipped extent |
| [RN28](react-native-paint-cases.md#filters) | Apply and remove a filter chain | Filter order and child overflow |
| [RN29](react-native-paint-cases.md#layers) | Combine gradient layers | Visible stops and layer order |
| [RN30](react-native-paint-cases.md#type) | Resolve a ratio and change the font | Computed height and glyph metrics |

[Topics](#topics)

<a id="layout"></a>

## View structure, scrolling and layout

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN31](react-native-view-cases.md#view) | Count the boxes around a label | Source nodes, mounted views and boxes |
| [RN32](react-native-view-cases.md#text) | A linked word inside a sentence | Inline range and tap target |
| [RN33](react-native-view-cases.md#touch) | Press the same child four ways | Feedback layer and child ownership |
| [RN34](react-native-view-cases.md#drawer) | Open the navigation panel | Panel position and active navigation area |
| [RN35](react-native-window-cases.md#keyboard) | Keep the last field visible | Field bottom relative to keyboard top |
| [RN36](react-native-window-cases.md#inset) | Attach the accessory and rotate | Accessory identity and safe insets |
| [RN37](react-native-window-cases.md#bar) | Two screens share one status bar | Winning window effect and restoration |
| [RN38](react-native-window-cases.md#scroll) | Refresh, move and zoom | Offset, zoom and refresh state |
| [RN39](react-native-collection-cases.md#section) | Empty sections still have positions | Header, row and footer indices |
| [RN40](react-native-collection-cases.md#rules) | Which width sets the percentage | Containing block and computed width |
| [RN41](react-native-collection-cases.md#virtual) | A hidden item retains a footprint | Retained frame and child visibility |
| [RN42](react-native-collection-cases.md#collection) | Estimate the remaining row or column | Estimated size versus measured cells |
| [RN43](react-native-collection-cases.md#image) | Select a resource and keep the caption | Resource digest, crop and overlaid label |
| [RN44](react-native-layout-evidence.md#pixels) | One margin, two independent checks | Box coordinates and independent pixels |
| [RN45](react-native-layout-cases.md#ratio) | Stretch an item with an aspect ratio | Effect of removing the ratio |
| [RN46](react-native-layout-cases.md#absolute) | Percentage inside a padded block | Absolute position and inset reference |
| [RN47](react-native-layout-cases.md#reverse) | Offset one child on a reversed axis | Moved child and stationary siblings |
| [RN48](react-native-layout-cases.md#minimum) | Which item stops shrinking first | Minimum width and redistributed space |

[Topics](#topics)

<a id="host"></a>

## Build identity and host limits

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN49](react-native-builds.md#join) | Replace a build’s source map | Build and source map identity |
| [RN50](react-native-host-cases.md#rn50) | Discovery, recording and state identity | Route, instance and recorded state IDs |
| [RN51](react-native-host-cases.md#rn51) | Geometry and text scale | Measured edges and font environment |
| [RN52](react-native-host-cases.md#rn52) | Controlled change and rollback | Emitted change and restored control |
| [RN53](react-native-host-cases.md#rn53) | Platform and resource controls | Missing asset and platform default size |
| [RN54](react-native-host-cases.md#rn54) | Scroll, time and stale results | Item key and revision of the result |

[Topics](#topics)

<a id="environment"></a>

## Appearance, window, text and accessibility

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN55](react-native-appearance.md#scheme) | Override and reset | System appearance after clearing an override |
| [RN56](react-native-appearance.md#color) | Named color, miss and transparency | Name resolution and final alpha |
| [RN57](react-native-appearance.md#rn57) | High contrast with the same scheme | Contrast variant at fixed brightness |
| [RN58](react-native-appearance.md#resume) | Foreground, focus and stale state | Foreground and focus event sequence |
| [RN59](react-native-metrics.md#window) | Which window changed | Window, screen and root dimensions |
| [RN60](react-native-metrics.md#rn60) | A real height threshold | Layout on each side of the cutoff |
| [RN61](react-native-metrics.md#scale) | Fractional size and density | Rounded physical edges and density |
| [RN62](react-native-metrics.md#rn62) | Font scaling, inheritance and a cap | Effective maximum and inherited scale |
| [RN63](react-native-metrics.md#direction) | Writing direction and system edges | Logical edges and system insets |
| [RN64](react-native-accessibility.md#rn64) | Query, subscribe and change | Initial query and subsequent event |
| [RN65](react-native-accessibility.md#rn65) | Two labels can diverge | Labels before and after subscription |
| [RN66](react-native-accessibility.md#rn66) | Focus and announcement | Mounted focus target and spoken result |
| [RN67](react-native-accessibility.md#rn67) | A disappearing action | Requested and actual availability window |

[Topics](#topics)

<a id="gestures"></a>

## Gestures, animation and system surfaces

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN68](react-native-gesture.md#rn68) | Press, hold and release | Order and timing of press callbacks |
| [RN69](react-native-gesture.md#rn69) | Hit and retention boundaries | First hit, cancellation and reentry |
| [RN70](react-native-gesture.md#rn70) | A drag loses ownership | Last owner and final translation |
| [RN71](react-native-gesture.md#rn71) | Keyboard resize while visible | Keyboard frame and visible last field |
| [RN72](react-native-gesture.md#rn72) | Back, modal and owner refusal | Back handler and remaining surface |
| [RN73](react-native-motion.md#rn73) | Determine the active driver | Actual driver and first changed frame |
| [RN74](react-native-motion.md#rn74) | Which properties have an example | Admitted style key and available example |
| [RN75](react-native-motion.md#rn75) | Change or replace a value | Value identity and replacement state |
| [RN76](react-native-motion.md#rn76) | Time, velocity and settling | Sampled position and final callback |
| [RN77](react-native-motion.md#rn77) | Range and easing boundaries | Boundary values and extrapolation |
| [RN78](react-native-motion.md#rn78) | Events and composition | Event target and composed motion |
| [RN79](react-native-motion.md#rn79) | Layout completion can precede the last frame | Completion signal and final visible frame |
| [RN80](react-native-system.md#rn80) | Alert button order and dismissal | Visible button order and cancel path |
| [RN81](react-native-system.md#rn81) | Text entry in a prompt | Input mode and delivered value |
| [RN82](react-native-system.md#rn82) | Anchored sheet and disabled choices | Anchor, disabled indices and selection |
| [RN83](react-native-system.md#rn83) | Share sheet and completion | Presented surface and completion result |
| [RN84](react-native-system.md#rn84) | Rationale, request and owner UI | App explanation and system decision |
| [RN85](react-native-system.md#rn85) | Transient text | Message position and disappearance |

[Topics](#topics)

<a id="references"></a>

## Official examples and reference images

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN86](react-native-catalog-cases.md#rn86) | Pair the correct module | Tab, module key and selected example |
| [RN87](react-native-catalog-cases.md#rn87) | An item with no direct URL | Reachable path through the app menu |
| [RN88](react-native-catalog-cases.md#rn88) | Hidden rows and platform restrictions | Hidden and platform-specific entries |
| [RN89](react-native-catalog-cases.md#rn89) | Family present, case conditional | Availability under the active feature flags |
| [RN90](react-native-catalog-cases.md#rn90) | Return to the previous screen | Preserved module and selected route |
| [RN91](react-native-visual-tests.md#rn91) | Find checks missing from the suite list | Suite manifest and individual flow files |
| [RN92](react-native-visual-tests.md#rn92) | Follow the target through a wrapper | Selector and resolved native target |
| [RN93](react-native-visual-tests.md#rn93) | Scroll a sticky header and invert it | Pinned edge and current scroll offset |
| [RN94](react-native-visual-tests.md#rn94) | Pressed state versus a result after release | Capture instant relative to release |
| [RN95](react-native-visual-tests.md#rn95) | Inspect crop boundaries and tolerances | Original frame, crop and tolerance |
| [RN96](react-native-visual-tests.md#rn96) | Keep functional baselines separate | Purpose and origin of each reference |
| [RN97](react-native-reference-text.md#rn97) | Measure the visible change | Line width and surrounding empty space |
| [RN98](react-native-reference-text.md#rn98) | Check the native decision | Width mode selected by the native path |
| [RN99](react-native-reference-text.md#rn99) | Trace the shared model | Converted width and measured geometry |
| [RN100](react-native-reference-images.md#rn100) | Prefetch and blur have separate outcomes | Prefetch, load and blur completion order |
| [RN101](react-native-reference-images.md#rn101) | Transparent source and opaque composition | Asset alpha and final background |
| [RN102](react-native-reference-images.md#rn102) | A loaded image can lose color distinctions | Source colors and composited pixels |
| [RN103](react-native-reference-images.md#rn103) | Missing data and stale completion | Current request and late frame owner |

[Topics](#topics)

<a id="first"></a>

## First app screen and regression checks

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN104](react-native-screen-cases.md#series) | Establish one instance | Exact route and the two control IDs |
| [RN105](react-native-screen-cases.md#rn105) | Follow all four combinations | Both values and their adjacent labels |
| [RN106](react-native-screen-cases.md#rn106) | Reject a change | Temporary movement and owner rollback |
| [RN107](react-native-screen-cases.md#rn107) | Disabled controls | Touch and accessibility attempts |
| [RN108](react-native-screen-cases.md#rn108) | Shared state across siblings | Which siblings actually change together |
| [RN109](react-native-screen-cases.md#rn109) | Track, thumb and surrounding pixels | Thumb, track and background separately |
| [RN110](react-native-screen-cases.md#rn110) | Change appearance while mounted | State retention through a theme round trip |
| [RN111](react-native-screen-cases.md#rn111) | Increase text size | Text growth, clipping and hit bounds |
| [RN112](react-native-screen-cases.md#rn112) | Window threshold and chrome | Window height and surrounding controls |
| [RN113](react-native-screen-cases.md#rn113) | Missing service and stale result | Last valid result and missing host service |
| [RN114](react-native-screen-cases.md#rn114) | Acceptance and regression | Per-platform observations and viewer differences |

[Topics](#topics)

<a id="model"></a>

## Shared model and loss of information

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN115](react-native-model-cases.md#rn115) | Fill outside a rounded image | Color outside the image corners |
| [RN116](react-native-model-cases.md#rn116) | Tint versus image fit and repeat | Tint, transparent holes and repeated edges |
| [RN117](react-native-model-cases.md#rn117) | Paragraph padding and baseline | Font padding and baseline movement |
| [RN118](react-native-model-cases.md#rn118) | Coupled elevation and light | Shadow extent and sibling stacking |
| [RN119](react-native-model-cases.md#rn119) | Grouped decoration and font weight | Both decorations and the chosen font weight |
| [RN120](react-native-model-cases.md#rn120) | Preserve loss at each boundary | First missing fact along the switch path |

[Topics](#topics)

<a id="app"></a>

## Starter, menu, tabs and nested roots

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN121](react-native-starter.md#rn121) | Check the width boundary | Window width and card width limit |
| [RN122](react-native-starter.md#rn122) | Switch the image with the theme | Selected image and resource identity |
| [RN123](react-native-starter.md#rn123) | Nested scrolling and larger text | Scroll owner and reachable last item |
| [RN124](react-native-starter.md#rn124) | Press, cancel and isolate the action | Press feedback and chosen destination |
| [RN125](react-native-popup.md#rn125) | First and last items | Menu index, highlight and callback |
| [RN126](react-native-popup.md#rn126) | Cancel and reposition | Retained selection and new anchor position |
| [RN127](react-native-popup.md#rn127) | Detached anchor or changed list | Anchor lifetime and current item identity |
| [RN128](react-native-popup.md#rn128) | Non-Android import and missing host | Fallback surface or missing native provider |
| [RN129](react-native-app-views.md#rn129) | Select and reselect a tab | Selected tab and retained screen state |
| [RN130](react-native-app-views.md#rn130) | Window and bar boundaries on iOS | Tab bar, safe area and deep link state |
| [RN131](react-native-app-views.md#rn131) | Android selection and the first layout | First layout and selected Android tab |
| [RN132](react-native-app-controls.md#rn132) | First color and event feedback | Initial color and event-driven update |
| [RN133](react-native-app-controls.md#rn133) | Displayed opacity and native alpha | Displayed number and applied alpha |
| [RN134](react-native-app-controls.md#rn134) | Overlay edges, clipping and removal | Overlay count before and after removal |
| [RN135](react-native-app-controls.md#rn135) | Coordinates and delayed callbacks | Coordinate origin and callback freshness |
| [RN136](react-native-app-controls.md#rn136) | Event count and large labels | Delivered events and expanded label bounds |
| [RN137](react-native-app-roots.md#rn137) | Compare inserted children with a regular view | Child order and parent bounds |
| [RN138](react-native-app-roots.md#rn138) | Native button changes a nested background | Nested root and changed background |
| [RN139](react-native-app-roots.md#rn139) | Intrinsic size returns across the boundary | Reported height and outer layout response |

[Topics](#topics)

<a id="config"></a>

## Host view configuration

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN140](react-native-input-cases.md#rn140) | One edit, two public callbacks | Event count and callback order per edit |
| [RN141](react-native-input-cases.md#rn141) | Links inside an iOS input | Detected link and available action |
| [RN142](react-native-input-cases.md#rn142) | Image children and loading cues | Accepted children and loading state |
| [RN143](react-native-input-cases.md#rn143) | Horizontal scroll with no local events | Selected host and inherited events |
| [RN144](react-native-input-cases.md#rn144) | Paragraph and nested text | Paragraph owner, inline span and selection |
| [RN145](react-native-input-cases.md#rn145) | A state called `on` | State value and event registration |
| [RN146](react-native-input-cases.md#rn146) | Progress and an ignored input | Displayed progress and ignored input |

[Topics](#topics)

<a id="android"></a>

## Android view updates

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN147](react-native-android-cases.md#rn147) | Back face, shadow and stacking | Frontmost touch target and actual shadow |
| [RN148](react-native-android-cases.md#rn148) | A border that changes sides | Color and radius on each physical corner |
| [RN149](react-native-android-cases.md#rn149) | State removal and keyboard focus | Removed semantics and keyboard focus |
| [RN150](react-native-android-cases.md#rn150) | A late edit and a changed typeface | Composing range and retained typeface |
| [RN151](react-native-android-cases.md#rn151) | Selectable and prepared paragraphs | Selected host, inline image and link |
| [RN152](react-native-android-cases.md#rn152) | Keep the same row in sight | Focused row key and visible offset |
| [RN153](react-native-android-cases.md#rn153) | A close request is still on screen | Close request and actual window removal |

[Topics](#topics)

<a id="ios"></a>

## iOS view updates and reuse

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN154](react-native-ios-cases.md#rn154) | Move, resize, then change appearance | Frame, corner path and resolved color |
| [RN155](react-native-ios-cases.md#rn155) | Spoken range and focus order | Spoken alternative and focus sequence |
| [RN156](react-native-ios-cases.md#rn156) | Text arriving out of order | Last accepted edit and selection range |
| [RN157](react-native-ios-cases.md#rn157) | Same words, different paragraph | Line endings, attachments and hit range |
| [RN158](react-native-ios-cases.md#rn158) | Rotation while the keyboard is visible | Adjusted insets and visible caret |
| [RN159](react-native-ios-cases.md#rn159) | First refresh and first switch value | Initial native value and first animation |
| [RN160](react-native-ios-cases.md#rn160) | Replace an image during blur | Current image after late blur completion |
| [RN161](react-native-ios-cases.md#rn161) | Dismiss an attached sheet | Attachment, dismissal and returned focus |
| [RN162](react-native-ios-cases.md#rn162) | Looking at a hidden row can change it | State before and after inspecting the row |

[Topics](#topics)

<a id="fabric"></a>

## Fabric defaults and resets

| Case | Change to test | Check first |
| --- | --- | --- |
| [RN163](react-native-fabric-cases.md#rn163) | Switch value and color | Platform key, label and final thumb position |
| [RN164](react-native-fabric-cases.md#rn164) | Modal over the switch | Covered control and next accepted tap |
| [RN165](react-native-fabric-cases.md#rn165) | Android padding and text history | Prior value, reset field and baseline |
| [RN166](react-native-fabric-cases.md#rn166) | Wrap, edit and enlarge | Line count and selection after scaling |
| [RN167](react-native-fabric-cases.md#rn167) | Competing edges in a scroll row | Winning edge and next reachable row |
| [RN168](react-native-fabric-cases.md#rn168) | Background aliases through a theme change | Which background inputs survived filtering |
| [RN169](react-native-fabric-cases.md#rn169) | iOS scale and reuse | Layer scale and pixels after reuse |
| [RN170](react-native-fabric-cases.md#rn170) | Role, focus and action | Derived traits and real action dispatch |

[Topics](#topics)
