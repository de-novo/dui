> 상태: 셀 증명 열 기준 dui 0.4 G3 실험 구현({total}개 셀 중 {all_proven}개가 증명됨: dui가 그중 {proven}개의 모델을 Chrome과 같게, {host_proven}개를 플랫폼 호스트의 툴킷과 같게 그림. {differs}개는 Chrome 그림과 다름. {not_proven}개는 Chrome이나 호스트의 그림으로 증명할 수 없으며, 이는 dui가 그것을 그리는지와 무관함. {placeholder}개는 placeholder로 그리는 미해결 값)이며, 출시된 GPUI WebAssembly 뷰어(`dui.sh/demo/`, `dui open`)를 제공한다.

인벤토리는 웹 column과 같습니다. **{total}개 셀**이며, [`adapters/render-web/src/cells.ts`](../../adapters/render-web/src/cells.ts)가 모델 validator에서 [`rules/render/web.json`](../../rules/render/web.json)으로 도출합니다. [`rules/render/gpui.json`](../../rules/render/gpui.json)은 각 셀에 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json)의 커밋된 그림 판정({browser}, `{options}`)과 [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json)의 플랫폼 호스트 증명 결과를 줍니다.

| 결과 | 셀 |
|---|---:|
| 증명됨: dui가 모델을 Chrome과 같게 그립니다 | {proven} |
| 증명됨: dui가 값을 플랫폼 호스트와 같게 그립니다 | {host_proven} |
| Chrome 그림과 다름 (`assertion-failed`) | {differs} |
| 증명 없음: Chrome이 이 값을 그릴 수 없음 (`no-official-renderer-proof`) | {chrome} |
| 증명 없음: 웹 렌더러가 아직 이 값을 그리지 않음 (`no-official-renderer-proof`) | {web_not_drawn} |
| 증명 없음: 이 값에 대한 웹 렌더러 자체의 그림이 증명되지 않음 (`no-official-renderer-proof`) | {web_unproven} |
| 미해결 값, placeholder로 그림 (`placeholder-only`) | {placeholder} |
| **합계** | **{total}** |

웹 column이 그 모델에 대한 웹 렌더러의 그림을 Chrome 자체 그림과 대조해 증명하고, dui가 같은 모델을 Chrome이 웹 렌더러를 거쳐 그리는 것과 같게 그릴 때 셀이 증명됩니다. "증명 없음"은 어떤 그림도 그 셀을 증명하지 못한다는 뜻이지, dui가 아무것도 그리지 않는다는 뜻이 아닙니다. Chrome이 그릴 수 없는 값은 대신 플랫폼 호스트의 그림으로 증명합니다(`compare-platform-pictures.mjs --proofs`). dui의 그림이 호스트의 그림과 같고, 모델이 그 값을 선언하며, 그 값 없이 그리면 그림이 달라져야 합니다. 같은 값을 다른 단위, `clamp`, 토큰, 상속으로 쓴 셀은 증명된 그림을 그렇게 그려 바이트까지 같을 때 증명됩니다. 그 밖의 셀은 detail에 호스트에서 찾은 것이나 그 값을 쓰는 호스트 그림이 없다는 것을 적습니다.

일반 Chrome 비교에서는 다른 그림의 인접 픽셀 범위를 색상 채널 하나라도 24보다 더 벗어나는 픽셀이 8개 이하이면 통과합니다. 통과해도 안티앨리어싱이나 색상에 차이가 있을 수 있습니다. 모든 픽셀이 일치하려면 크기가 같고 각 좌표의 모든 채널 값이 같아야 합니다. [글꼴 측정 결과](../../.github/pr-evidence/web-type-controls/rgb.tsv)에는 같은 좌표의 RGB 채널 중 하나라도 차이가 2를 초과하는 픽셀 수와 비율도 기록합니다. 이 수가 0이어도 더 작은 차이가 있을 수 있습니다. unsupported 행마다 `detail`이 그 이유와 dui가 모델에 대해 보고한 내용을 쉬운 말로 적습니다. `npm run check:column`은 그리지 않고 모든 행을 판정과 대조합니다.

두 비교를 모두 통과하면 플랫폼 호스트 항목에 한 번만 집계합니다. Chrome 비교도 계속 필수입니다.

{differences}
