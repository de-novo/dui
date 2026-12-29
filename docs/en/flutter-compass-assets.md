English | [简体中文](../zh-CN/flutter-compass-assets.md) | [한국어](../ko/flutter-compass-assets.md)

# Flutter Compass assets and repeat identity

[Compass navigation](flutter-compass.md) · [Build inputs](flutter-assets.md) · [Selection](flutter-images.md) · [Scenarios](flutter-resource-scenarios.md)

An [official case study](https://docs.flutter.dev/app-architecture/case-study) supplies a useful negative test. In the [local configuration](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99), a single selected activity reference can select two distinct data rows. Keep the data occurrence, element key and selected reference separate. This is a source and data result. Visible rows, callbacks and final booking screens have not been observed.

## Source assets


Revision `a5bccd247163b1017d2eb9320cf3b94a95ccfb5e`. Matched all 4 paths from [the manifest](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L43) to the Git tree by path, size and blob identity. SHA-256 below identifies raw bytes before any build. The files total 2,128,794 bytes. The [local service](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L49) reads JSON strings with `rootBundle` and supplies the profile asset path. A production service can return other data.

| Input | Bytes | Rows × keys or dimensions | SHA-256 |
| --- | --- | --- | --- |
| [`assets/activities.json`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json) | 1,995,467 | 2,723 × 10 | `b602f109709f6e88ab5f99bc9dbd345694faa16a68df694b996330a23677f2bb` |
| [`assets/destinations.json`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json) | 81,231 | 137 × 7 | `f09ffb50df91bd0ba3fcb04b536a4e89739ee6794b1e700ffa926f3720b77fbe` |
| [`assets/logo.svg`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/logo.svg) | 10,174 | 179 × 41 · `viewBox` | `b295a2b0ffe5c84915b7fdd91314f65f30a0b172884020eeb94a5f508b3364cf` |
| [`assets/user.jpg`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/user.jpg) | 41,922 | 400 × 400 · JPEG | `580f72e5217cfdde749b197a84004a32779a8c447f081dee8e6f71a2d41a2f65` |

| Collection | Rows | Keys | Distinct `ref` | Distinct `name` | Distinct `imageUrl` | Missing URL |
| --- | --- | --- | --- | --- | --- | --- |
| `activities` | 2723 | 10 | 2578 | 2584 | 2721 | 0 |
| `destinations` | 137 | 7 | 137 | 136 | 137 | 0 |

Each collection has one observed key set. All 137 destination references appear in the activity data. No activity points outside that set. There are 18–20 activity rows per destination. Each destination has 3 tags. The 411 entries are occurrences. For counts use exact strings and 0-based input positions, preserve case, and avoid inferring schema rules from observed extrema.

| Fields | Observed inputs and interpretation |
| --- | --- |
| `ref` · `name` · `imageUrl` | Strings in both files. Two destinations share a display name. 94 activity references occur more than once, at most 8 times each. |
| `country` · `continent` · `knownFor` · `tags` | Destination strings and a list. There are 7 continent labels in the source data. Check localized labels separately. |
| `description` · `locationName` · `destinationRef` · `familyFriendly` | Activity strings and a boolean. The boolean split is 2,190 true and 533 false. |
| `price` · `duration` | Observed integers 1–5 for price. Duration spans 1–152, with 54 occurrences of 1.5 and 6 of 2.5. The [decoder](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/activity/activity.g.dart#L13) uses [`toInt`](https://api.dart.dev/dart-core/num/toInt.html). Those values become 1 and 2. Keep the original numeric source alongside the typed value. Direct display of duration remains unconfirmed. |
| `timeOfDay` | `any` 1,424 · `morning` 569 · `afternoon` 307 · `evening` 242 · `night` 181 |

## One selection can cover two rows


[Filter by destination](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/activity/activity_repository_local.dart#L19) and then apply the [day and evening split](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L70). The first three time labels yield 2,300 daytime occurrences and the other two yield 423 evening occurrences. Only `slovenia` has no evening activities. Check its [empty section title](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_title.dart#L28) independently of load errors.

Both destinations below display `Okavango Delta`. They occur at source positions 16 and 88. [Results](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L160) distinguish them using the destination reference. Of 2,721 distinct destination and activity reference pairs, two pairs occur twice. The table lists those pairs, with input and filtered positions in source order. Each pair shares the same price and image URL.

| `destinationRef` | `ref` | Input | Day | Evening | Day positions | Differences |
| --- | --- | --- | --- | --- | --- | --- |
| `botswana` | `scenic-helicopter-flight` | `[320, 331]` | 17 | 3 | `[2, 11]` | `description`, `locationName` |
| `okavango-delta` | `wildlife-photography-workshop` | `[1762, 1767]` | 17 | 3 | `[12, 16]` | `description`, `locationName`, `duration`, `timeOfDay`, `familyFriendly` |

1. [Row builder](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L38) wraps each keyed entry in a separate padding parent. Equal local keys at different parents are insufficient evidence of a sibling-key conflict. A source position identifies each occurrence for this snapshot only.
2. With an empty selection, choose either duplicate. The [set](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L30) receives one reference. Both [row checks](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L43) can evaluate true. Compare the [count and enabled action](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L166) with each [checkbox](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L60), scrolling each row into view.
3. Save with a valid destination and dates. The [saved list](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L144) can hold one reference while the [booking filter](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66) yields two rows. Compare [booking occurrences](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_body.dart#L29), then deselect and verify both checks clear. Repeat with a unique reference as a control.

## External resources and fonts


The 2,721 distinct activity URLs and 137 destination URLs are disjoint. Adding 7 [local continent URLs](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L16) and 3 [login URLs](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L26) yields 2,868 distinct source strings. This count says nothing about online availability, cache hits or which routes are visited. No image URL was fetched.

The following direct call spellings were checked in the 111 Dart source files of the sample. Track the SVG package decoder, the profile clip and dimensions, network loading or failure, and font provenance independently. A family method call gives no proof that a face was bundled or selected. Keep remote inputs unresolved without an authorized local fixture.

| Call | Site |
| --- | --- |
| `CachedNetworkImage` | [`ui/activities/widgets/activity_entry.dart#L32`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L32) |
| `CachedNetworkImage` | [`ui/auth/login/widgets/tilted_cards.dart#L83`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L83) |
| `CachedNetworkImage` | [`ui/booking/widgets/booking_body.dart#L60`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_body.dart#L60) |
| `CachedNetworkImage` | [`ui/booking/widgets/booking_header.dart#L148`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_header.dart#L148) |
| `CachedNetworkImage` | [`ui/results/widgets/result_card.dart#L26`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L26) |
| `CachedNetworkImage` | [`ui/search_form/widgets/search_form_continent.dart#L100`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L100) |
| `GoogleFonts.openSans` | [`ui/core/ui/tag_chip.dart#L102`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/tag_chip.dart#L102) |
| `GoogleFonts.openSans` | [`ui/search_form/widgets/search_form_continent.dart#L120`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L120) |
| `GoogleFonts.rubik` | [`ui/home/widgets/home_title.dart#L70`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/home/widgets/home_title.dart#L70) |
| `GoogleFonts.rubik` | [`ui/results/widgets/result_card.dart#L66`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L66) |
| `Image.asset` | [`ui/home/widgets/home_title.dart#L38`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/home/widgets/home_title.dart#L38) |
| `SvgPicture.asset` | [`ui/auth/login/widgets/tilted_cards.dart#L90`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L90) |
| `rootBundle.loadString` | [`data/services/local/local_data_service.dart#L60`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L60) |
