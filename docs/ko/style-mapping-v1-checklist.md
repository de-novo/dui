# 프로젝트 비종속 스타일 매핑 기반 v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

Astra 6.2가 판정하며 Grok 4.7 Fast가 조사와 실측을 수행한다. v1은 네 플랫폼에서 아래 세 관문을 모두 충족하면 완료다.

- [x] 새 플랫폼 열과 웹뷰 별칭을 데이터만으로 등록하는 테스트가 Boat에서 통과했다.
- [x] 웹·iOS·Android·macOS에서 중립 의미 16개마다 읽기·그리기·손실을 등록했다. 데이터로 불러오는 툴킷 열은 일곱 개다. Boat에서 웹뷰 별칭과 지원되지 않는 그리기의 원본 위치 진단을 포함한 레지스트리 테스트가 5/5 통과했다. [레지스트리 테스트](../../experiments/platform-style-rules/registry.test.mjs)
- [ ] 64칸 모두 독립 정답·후보·반복 정답·차이를 드러내는 대조군을 연결한다. 두 너비에서 정답 대비 차이가 반복 편차 이내면 통과다. 초과하면 해당 행·플랫폼·원본 표현·측정 차이를 손실로 기록한다. 양성 화면이 비거나 없을 때, 또는 음성 대조군이 구별되지 않을 때 보류한다. 빈 목록을 의도한 대조군은 항목이 있는 정답과 구별되면 유효하다.
- [ ] 재사용 규칙과 일반 픽스처 전수 점검 및 자동 검사에서 프로젝트 전용 규칙 0개를 확인한다. 임의 이름·값 교체 검사는 통과했고 전수 감사는 진행 중이다.
- [ ] v1 완료 뒤 Windows·Linux·GPUI 열을 검증한다. 이후 변경 카드만 갱신되는지와 66ms 통과율을 짝지어 측정한다.

## 픽셀 근거 현황

P는 래퍼 픽스처 통과, L은 실측한 래퍼 손실, C는 캡처한 대조군, —는 짝지은 근거 대기다. C 옆 숫자는 관측한 픽셀 차이이며 중립 필드 재생 여부는 미검증이다. 숫자는 390/1440 전체 화면에서 RGB 채널 차이가 20을 넘은 픽셀 수다. 기록한 웹·Android 쌍의 반복 정답 편차는 두 너비 모두 0이었다. Android는 Robolectric SDK 33 native Canvas를 사용했다. 일반 픽스처 재생기는 연산 이름을 받고, 별도 오버레이 실험은 클리핑 정책을 읽는다. 웹 오버레이 오차를 고친 필드는 length.resolve의 부모 마진이었다.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | C 0/0 | — | C 0/0 | — |
| flow.inline | C 0/0 | — | C 70/70 | — |
| layout.axis | C 0/0 | — | C 0/0 | — |
| layout.grid | P 0/0 | — | C 972/972 | — |
| layout.overlay | C 0/0 | P | L 672/672 | — |
| text.run | C 2808/2808 | — | C 0/0 | — |
| image.fit | P 0/0 | — | C 0/0 | — |
| control.edit | C 1332/1332 | — | C 249/249 | — |
| control.action | C 960/960 | — | C 321/321 | — |
| list.items | C 4583/4583 | — | — | — |
| scroll.axis | C 0/0 | — | C 0/0 | — |
| navigation.destination | C 623/623 | — | — | — |
| style.winner | P 0/0 | — | C 0/0 | — |
| style.default | C 2352/2352 | — | C 320/320 | — |
| length.resolve | C 2832/1152 | — | C 0/0 | — |
| paint.order | C 0/0 | — | C 0/0 | — |

[Web](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [image.fit](../../experiments/wrapper-followup/image-recheck/results.json) · [iOS](../../experiments/wrapper-followup/ios/README.md) · [Android](../../experiments/wrapper-followup/android/README.md) · [Registry](../../experiments/platform-style-rules/README.md)

## 웹 이미지 맞춤 검증

다섯 맞춤 모드·PNG 세 개·두 너비를 조합한 30건에서 아카이브 재생과 Chrome 정답이 일치했다. 열 가지 모드 쌍은 각각 하나 이상의 입력에서 구별됐다. 16×4 표에서는 웹 한 칸으로 센다. 처음 웹 비교에서 열두 행은 기존 카드를 그대로 그린 대조군이었다. 그 픽셀로는 래퍼가 가져온 개선 폭을 추정할 수 없다. [390px](../../experiments/style-wrapper-round2/fit/plate-paired-390.png) · [1440px](../../experiments/style-wrapper-round2/fit/plate-paired-1440.png) · [JSON](../../experiments/style-wrapper-round2/fit/results.json)


앞선 웹 비교의 픽셀 결과는 일치 9행, 차이 7행이었다. 네 플랫폼의 완료 판정에서는 해당 중립 의미를 실제로 재생한 칸을 센다. [실측 근거와 원인](style-loss-causes.md) · [Android 비교](../../experiments/style-wrapper-round2/android/README.md) · [양쪽 표 검산](../../experiments/style-wrapper-round2/checklist.mjs)
