> 상태: 셀 증명 열 기준 실험 구현({total}개 셀 중 {all_proven}개가 증명됨: dui가 그중 {proven}개의 모델을 Chrome과 같게, {host_proven}개를 플랫폼 호스트의 툴킷과 같게 그림. {differs}개는 모델을 그린 Chrome 그림과, {failed}개는 참조 페이지를 그린 Chrome 그림과 다름. {equality_only}개는 같음만 확인됨: Chrome 그림과 같지만 이 장면에는 값의 효과가 나타나지 않음. {not_proven}개는 Chrome이나 호스트의 그림으로 증명할 수 없으며, 이는 dui가 그것을 그리는지와 무관함. {placeholder}개는 placeholder로 그리는 미해결 값)이며, 출시된 GPUI WebAssembly 뷰어(`dui.sh/demo/`, `dui open`)를 제공한다.

인벤토리는 웹 column과 같습니다. **{total}개 셀**이며, [`adapters/render-web/model-validator`](../../adapters/render-web/model-validator/src/cells.rs)가 모델에서 [`rules/render/web.json`](../../rules/render/web.json)으로 도출합니다. [`rules/render/gpui.json`](../../rules/render/gpui.json)은 각 셀에 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json)의 커밋된 그림 판정({browser}, `{options}`)과 [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json)의 플랫폼 호스트 증명 결과를 줍니다.

| 결과 | 셀 |
|---|---:|
| 증명됨: dui가 모델을 Chrome과 같게 그립니다 | {proven} |
| 증명됨: dui가 값을 플랫폼 호스트와 같게 그립니다 | {host_proven} |
| Chrome 그림과 다름 (`assertion-failed`) | {differs} |
| 참조 페이지를 그린 Chrome 그림과 다르거나 dui가 그리지 않는다고 보고함 (`picture-check-failed`) | {failed} |
| 같음만 확인: Chrome 그림과 같지만 이 장면에는 값의 효과가 나타나지 않음 (`equality-only`) | {equality_only} |
| 증명 없음: Chrome이 이 값을 그릴 수 없음 (`no-official-renderer-proof`) | {chrome} |
| 증명 없음: 웹 렌더러가 아직 이 값을 그리지 않음 (`no-official-renderer-proof`) | {web_not_drawn} |
| 증명 없음: 이 값에 대한 웹 렌더러 자체의 그림이 증명되지 않음 (`no-official-renderer-proof`) | {web_unproven} |
| 미해결 값, placeholder로 그림 (`placeholder-only`) | {placeholder} |
| **합계** | **{total}** |

dui가 셀의 모델을 Chrome이 참조 페이지를 그리는 것과 같게 그리고, 그 값을 빼면 그림이 달라지며, dui가 같은 모델을 Chrome이 웹 렌더러를 거쳐 그리는 것과도 같게 그릴 때 셀이 증명됩니다. 첫 비교는 `gpui-pictures cells`가 하며 웹 column의 판정을 정합니다. 이 비교로 증명되지 않은 셀은 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json)에 적습니다. "증명 없음"은 어떤 그림도 그 셀을 증명하지 못한다는 뜻이지, dui가 아무것도 그리지 않는다는 뜻이 아닙니다. Chrome이 그릴 수 없는 값은 대신 플랫폼 호스트의 그림으로 증명합니다(`gpui-pictures platform --proofs`). dui의 그림이 호스트의 그림과 같고, 모델이 그 값을 선언하며, 그 값 없이 그리면 그림이 달라져야 합니다. 같은 값을 다른 단위, `clamp`, 토큰, 상속으로 쓴 셀은 증명된 그림을 그렇게 그려 바이트까지 같을 때 증명됩니다. 그 밖의 셀은 detail에 호스트에서 찾은 것이나 그 값을 쓰는 호스트 그림이 없다는 것을 적습니다.

일반 Chrome 비교에서는 다른 그림의 인접 픽셀 범위를 색상 채널 하나라도 24보다 더 벗어나는 픽셀이 8개 이하이면 통과합니다. 통과해도 안티앨리어싱이나 색상에 차이가 있을 수 있습니다. 모든 픽셀이 일치하려면 크기가 같고 각 좌표의 모든 채널 값이 같아야 합니다. [글꼴 측정 결과](../../.github/pr-evidence/web-type-controls/rgb.tsv)에는 같은 좌표의 RGB 채널 중 하나라도 차이가 2를 초과하는 픽셀 수와 비율도 기록합니다. 이 수가 0이어도 더 작은 차이가 있을 수 있습니다. unsupported 행마다 `detail`이 그 이유와 dui가 모델에 대해 보고한 내용을 쉬운 말로 적습니다. `npm run check:column`은 그리지 않고 모든 행을 판정과 대조합니다.

두 비교를 모두 통과하면 플랫폼 호스트 항목에 한 번만 집계합니다. Chrome 비교도 계속 필수입니다.

[Android](../../.github/pr-evidence/android-shapes/README.md)와 [SwiftUI](../../.github/pr-evidence/apple-treatments/README.md) 비교 프로그램은 둥근 모서리로 잘랐을 때 어떤 하위 타일이 보이는지 검사한다. 지원 표는 호스트별 관측을 보존하고 겹치는 셀은 한 번만 센다. Android에서는 명시한 대시 길이와 간격도 검사한다. [AppKit](../../.github/pr-evidence/apple-lines/README.md)에서는 글꼴 자체의 행간이 0일 때 명시한 줄 간격을 검사한다. 이 결과로 소스 추출, 채운 도형의 경계 평활화, 기본 대시 패턴, 글머리표, 행 줄무늬, 유리 효과, 자동 행간의 지원을 판단할 수 없다.

자료 보관일은 2026-12-27 KST이다. 선택적으로 재검증할 때는 macOS 26.5와 JDK 21 기반 Android layoutlib 17.1.1을 사용한다. 두 값과 생략 조건 모두 390×844와 1440×920에서 각각 1×와 2×로 모든 픽셀이 일치해야 한다. 값 교체와 삭제는 각각 여덟 픽셀을 초과하는 눈에 띄는 변화를 일으켜야 한다. 검사기는 UTC 재검증 시각을 출력하고 표시된 임시 디렉터리에 모델과 이미지를 보관한다.

{differences}
