English | [简体中文](../zh-CN/react-native-model-proof.md) | [한국어](../ko/react-native-model-proof.md)

# What the shared examples prove for React Native

[UI map](react-native-ui.md) · [Style inputs](react-native-styles.md) · [Conversion](react-native-model.md) · [Proof boundaries](react-native-model-proof.md) · [Cases](react-native-model-cases.md)

At [the conversion revision](react-native-model.md), the shared [model schema](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/schemas/source-model.v1.schema.json) and [support matrix](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/support-matrix.v1.json) agree on `553` property names. Exactly `96` list RN inputs. Of these, `61` affect geometry, `16` inherit and `13` do both. The geometry flag indicates a shared layout dependency. It cannot establish a particular RN box.

<a id="primary"></a>

## Count a model example once

Group [GPUI examples](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L10) by the property between `style.` and `=`. Reconcile each [destination](../evidence/react-native/0.89.1/model/destinations.tsv) by [primary evidence](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L38). All `1971` examples across these properties are included in the totals, even where the model value has no corresponding RN input. **No app coverage percentage follows from this denominator.**

| Primary class | Count | Interpretation |
| --- | --- | --- |
| `chrome` | 1804 | The model fixture has a matching stored comparison. |
| `nativeHost` | 14 | Measured fixtures cover `11` and detached controls `3`. The host context matters. |
| `unresolved` | 96 | One unresolved value per property, already included in placeholders. |
| `concretePlaceholder` | 5 | [Percentage border widths](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L14773) for all sides together and each side. Check the SDK type before assuming an RN gap. |
| `noOfficialProof` | 52 | `elevation` 29, `blendMode` 14, `cornerFillColor` 5, `elevationLight` 2, `contentTintColor` 2. |

The `1818` supported and `153` remaining example labels come from the stored tables. Of the `96` properties, `95` have at least one supported example. `cornerFillColor` has `5` without official proof plus the unresolved entry. The [`14` blend labels without proof](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L34701) do not occur among the [`17` mapped blend values](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L24860). Apply the same reachability test to each unit and conditional write.

<a id="hosts"></a>

## Compare hosts without inflating the primary count

[Host rows](../evidence/react-native/0.89.1/model/hosts.tsv) retain `70` recorded comparisons for `29` distinct full cells, `13` variants and `11` host names. Raw outcomes are `41` direct, `17` equivalent and `12` without a visible effect. [Required series](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L53) for `15` host-cell pairs contain `60` equal entries. An absent series contributes no scale evidence. After the series check, take the [highest finding](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L91) per [platform and full cell](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L222).

| Matrix group | Direct | Equivalent | Unequal | No visible effect |
| --- | --- | --- | --- | --- |
| Android | 3 | 4 | 0 | 0 |
| iOS | 1 | 2 | 0 | 1 |
| Flutter | 13 | 0 | 0 | 0 |
| macOS | 16 | 3 | 0 | 0 |

The `43` platform-cell outcomes describe other host inputs. [Android](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L4) includes layoutlib. The [iOS classification](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L144) combines [a simulator](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L194) and [Mac Catalyst](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L283) for the tint cases. Neither is an RN app observation. A direct comparison requires a visible effect when the value is removed. An equivalent result borrows another example with the same picture. Keep the original host, value and comparison class.

<a id="recheck"></a>

## Recheck the source evidence

[Fixture digests](../evidence/react-native/0.89.1/model/fixtures.tsv) cover `1557` files with `44061510` bytes verified against Git objects. Split each fixture reference at `#` and count the path once per group. For each group sort unique repository paths lexically. Hash the UTF-8 concatenation of each path, tab, lowercase SHA-256 over its raw file bytes and LF. Check each fragment against the nested cell key.

`1522` single fixtures and `282` entries in `31` sets identify `dui-render-web-fixture` `0.2.0` models. Their [picture keys](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L296) all have a [stored equal result](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/picture-verdicts.json#L2). A separate native result can take precedence. Reading only a picture file bypasses [earlier conditions](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L275). The audit read data and sources without running tools that generate UI or verdicts.
