# Source-proven state attributes

Tested product commit `a6f4d2855804555470034148fe20afaa7a072228` (tree `363011d2c1c6096cb8198f2672c290c216edea8a`) on Linux with Google Chrome 151.0.7922.108 and rustc 1.100.1. Public fixture `fixtures/state-attributes`. Native Chrome and the mounted card were compared at both viewports. Ten source saves were observed on the same card.

| Viewport | Native and mounted `aria-busy` / `data-progress-state` / label | Hot `aria-busy` | Hot data state | Saves | Median / p95 |
| --- | --- | --- | --- | ---: | ---: |
| 1440×920 | true / busy / Shipment status | false | escaped idle text | 10/10 | 50 / 50.3 ms |
| 390×844 | true / busy / Shipment status | false | escaped idle text | 10/10 | 58.2 / 66.9 ms |

Reserved `data-model-*` and `data-dui-*` values from the source stay off the mounted element. The viewer keeps its own `data-model-node`. The shadow host stays inert. Attribute values that contain quotes, `<`, and `&` round-trip through `getAttribute`.
