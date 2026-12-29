[English](../en/android-compose-observations.md) | [简体中文](../zh-CN/android-compose-observations.md) | 한국어

# Android Compose · 저장된 프레임으로 확인할 수 있는 것

[Compose](android-compose.md) · [호스트 입력](android-compose-host.md) · [모델](mobile-model.md) · [화면 재현 우선순위](roadmap.md#visual-priority)

**글머리표 간격부터 본다.** `cases.tsv` 4행과 50행은 모두 `style.bullets_default`다. 앞은 기본 사례이고 뒤는 밝은 화면 이미지가 남은 별도 대조군이다. `groups.tsv` 2행에서 지름을 0.25 em으로 유지하고 50, 56, 60행을 비교한다. 안쪽 여백만 0.25 em, 0.5 em, 0으로 바뀐다. 글머리표 가장자리와 두 줄의 글자 시작점을 확인한다. 배율별 외곽 크기는 이 3개 대조군에서 같다.

[`cases.tsv`](../evidence/android/compose-observations/cases.tsv) · [`nodes.tsv`](../evidence/android/compose-observations/nodes.tsv) · [`facts.tsv`](../evidence/android/compose-observations/facts.tsv) · [`theme.tsv`](../evidence/android/compose-observations/theme.tsv) · [`groups.tsv`](../evidence/android/compose-observations/groups.tsv)

## 호스트에서 얻은 사실 구분

[dui `7b37090318ef917400ed11a9585b4f8324a834e1`](https://github.com/de-novo/dui/commit/7b37090318ef917400ed11a9585b4f8324a834e1) · [`dui.tsv`](../evidence/android/compose-observations/dui.tsv) · [ComposeCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L57-L65) · [LengthCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/LengthCases.kt#L28-L78) · [StyleCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L47-L55) · [TextCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/TextCases.kt#L19-L49) · [LightCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/LightCases.kt#L59-L98)

[기본 목록](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/rules/controls/measured/compose-styles.v1.json)에는 48개, [대조 자료](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/native/facts-0.json)에는 39개가 있다. `style.bullets_default`와 `style.text_background_border`만 겹친다. 두 사례 모두 `scenes` 이외의 필드가 일치한다. ID별로 두 기록을 보존한다. 자료 양쪽의 호스트는 Android 17, SDK 37.2, 빌드 `CLR4.261002.059`, 411 × 891이다. [클래스 경로](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/compose.txt#L10-L23)에는 Compose 1.14.0-alpha01이 있다. 프로젝트에서 실제로 선택한 의존성은 다시 확인한다.

| 필드 | 기본 목록 | 대조군 | 해석 기준 |
| --- | --- | --- | --- |
| `tree` | 131 / 362 | 144 / 451 | 컴포저블과 함께 작성한 노드와 속성 기록 수다. 인수와 자식 순서를 모델 변환 결과와 비교한다. |
| `parts` | 3 / 0 | 3 / 0 | 모든 사례가 같은 경계의 `Room` → `ComposeView` → `AndroidComposeView`를 기록했다. 레이블은 0개다. 안쪽 위치, 의미 정보와 동작은 별도로 관측한다. |
| `states` | 1 | 0 | 캐럿만 `focused`를 요청한다. 실제 초점, 선택 영역과 키보드 영향을 검증한다. 빈 목록으로 다른 상태를 배제할 수 없다. |
| `scenes` | 96 | 78 | 밝은 테마와 어두운 테마의 색상 목록은 비어 있다. 기본 목록의 `measured`는 빈 객체이고 대조군은 필드를 생략한다. 두 자료 모두 테마 키 34개의 값이 모드에 따라 달라진다. 테마 값만으로 픽셀 위치와 색을 알 수 없다. |
| `frame1x` | 11 | 30 | [호스트](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/src/dui/host/Host.java#L58-L111)는 첫 2배율 프레임을 dp로 저장하고 1배율 크기가 다르면 따로 남긴다. ID마다 한 칸이다. 두 필드 모두 테마별 사각형을 따로 제공하지 않는다. |

## 이미지와 비교 기록을 함께 읽기

[`images.tsv`](../evidence/android/compose-observations/images.tsv) · [`originals.tsv`](../evidence/android/compose-observations/originals.tsv) · [`fonts.tsv`](../evidence/android/compose-observations/fonts.tsv) · [`comparisons.tsv`](../evidence/android/compose-observations/comparisons.tsv) · [Case.java](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/src/dui/host/Case.java#L79-L85) · [Compare](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/compare.mjs#L46-L81) · [Limits](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/scripts/compare-platform-pictures.mjs#L782-L784) · [Verdict](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/scripts/compare-platform-pictures.mjs#L645-L655)

밝은 화면의 Android PNG 78개는 컨트롤 주변을 잘라낸 이미지다. 1배율에서는 `frame1x`가 있으면 쓰고 그 외에는 `geometry.frame`을 쓴다. 각 변에 8 dp씩 더하고 배율을 곱하면 78개 모두 파일 치수와 일치한다. 사례 50은 102 × 68픽셀과 206 × 136픽셀이다. 공통 ID 2개의 원본 해시 16개 중 여기서 이름과 해시로 확인할 수 있는 파일은 4개다. 나머지 12개의 바이트는 이 자료에 없다. 명시한 글꼴 3개 중 1개만 여기서 바이트 대조가 가능하다.

각 이미지를 390 × 844와 1440 × 920에서 다시 사용한다. 뷰포트가 달라지는 쪽은 GPUI다. 비교 156건 중 124건은 차이 표시가 0개, 24건은 1–3개인데도 `equal`이다. 집계 대상 차이의 기본 허용치는 8개다. 글자 규칙은 별도이며 조건에 따라 판정이 낮아질 수 있다. 나머지 8건은 `near`다. 보존된 전체 GPUI 이미지 12개는 사례 50, 51, 76만 다룬다. 여기서는 픽셀을 새로 비교하지 않았다.

**사례 66을 따라간다.** 고정 글꼴에서 시작 쪽 배경을 7 dp 늘리면 저장된 높이가 1배율에서 72 dp, 2배율에서 100 dp다. 이미지 34, 35행은 182 × 88과 364 × 232다. 비교 26, 65, 104, 143행에서 두 너비 모두 차이 표시 9개와 27개가 반복된다. 여백 때문이라고 판단하기 전에 줄바꿈을 확인한다. 나머지 차이는 모두 2배율에서 기기 글꼴의 시작 쪽 24개와 고정 글꼴의 위쪽 19개다.

## 값에서 판정 근거까지 추적하기

[`opportunities.tsv`](../evidence/android/compose-observations/opportunities.tsv) · [`failures.tsv`](../evidence/android/compose-observations/failures.tsv) · [`replay.tsv`](../evidence/android/compose-observations/replay.tsv) · [`forms.tsv`](../evidence/android/compose-observations/forms.tsv) · [`clamp.tsv`](../evidence/android/compose-observations/clamp.tsv) · [`ledger.tsv`](../evidence/android/compose-observations/ledger.tsv) · [Series](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/controls.mjs#L141-L156) · [Replay](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/results/replay.json) · [GPUI](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/rules/render/gpui.json)

17개 그룹마다 원래 값, 변경 값과 0이 있다. 각 그룹에서 표시한 인수만 빼면 작성한 트리가 같다. 크기 2개와 배율 2개로 총 68번 시도했다. 기존 기록에는 점수 48건과 그룹 실패 20건이 있다. 실패는 근접 판정 8건, 자연 줄 높이 불일치 10건, 가시성 기준 미달 2건이다. 나머지 실패 43건은 개별 표현에서 발생했다. 그중 6건은 다른 실험에서 완료된 항목에 속한다. 두 결과를 모두 보존한다.

저장된 417행은 표현 101개에 해당한다. 그중 92개만 같은 실험에서 4개 조합이 모두 있다. 글머리표 간격 32개, 지름 20개, 배경 확장 4개 변마다 10개다. 배경 확장 결과는 모두 20 sp 단어 하나와 변경 값 5 dp를 사용했다. 나머지는 일부 성공 9개와 성공 행이 없는 5개다. `listMarkerSize`의 `vw`는 154, 235, 334, 370행이 실험 2개에 걸치고 390 × 844의 1배율이 빠져 있다. `clamp` 분기는 피연산자가 서로 다른 8묶음 48건을 따로 확인한다.

[판정 기록](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/fixtures/platform-verdicts.json)의 어두운 테마 190건은 기본 사례 24개를 가리킨다. 직접 확인 30건, 동등성 150건, 가시적 변화 없음 10건이다. 별도의 밝은 테마 92건은 동등성 기록이다. GPUI 열의 출처는 `fixture`로 확인한다. `lineHeightMode`의 `inherit`와 `token`은 Android 레이아웃을 가리킨다. `fontSynthesisStyle`과 `fontSynthesisWeight`의 `auto`는 이 Compose 비교에서 변화가 없었지만 다른 근거가 있다. 미완료 표현 14개는 기존 판정을 유지한다.

## 추가로 확인할 화면 시나리오

`cases.tsv`의 행 번호로 찾는다. 먼저 내용, 너비, 방향과 글꼴을 고정한다. 테마 전환과 글자 배율 변경은 하나씩 적용해 반복한다. 앱의 원래 상태와 각 프레임까지 이어진 동작을 보존한다.

| ID | 행 | 변경 조건과 독립 확인 |
| --- | --- | --- |
| CO01 | 48–49 | [텍스트 움직임](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/TextMotion) · 2배율의 너비 68과 67 dp를 비교한다. 1배율에서는 정적 너비가 66이다. 글자를 움직이며 글자 진행 폭, 기준선과 픽셀 맞춤을 확인한다. |
| CO02 | 29–40 | 14 sp에서 4가지 모드별로 위아래 여백을 잘라낸 경우와 유지한 경우를 비교한다. `Tight`의 높이는 58과 63 dp다. 23 sp는 여백을 유지한 사례만 있다. 큰 글자가 있는 구간 전후를 줄마다 확인한다. |
| CO03 | 8–11 | 정자체 하나에서 굵기 900의 기울임꼴을 요청한다. 합성 옵션 4개 모두 2배율에서 83.5 × 30 dp다. 적용된 글꼴과 실제 획을 보고 굵기와 기울기를 판정한다. |
| CO04 | 6 | [캐럿](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L164-L180) · 깜박임을 끄고 시작할 때 초점을 요청한다. 초점 없는 새 입력란, 누르기, 선택, 초점 해제와 복원을 비교한다. 보이는 캐럿과 `caretColor`를 대조하고 접근성 초점은 따로 본다. |
| CO05 | 7 | [FlowRow](https://developer.android.com/develop/ui/compose/layouts/flow) · 120 dp에 항목 5개, 줄당 최대 2개면 3줄을 예상한다. 자식 위치로 확인한다. 너비를 44에서 43 dp로 줄여 첫 두 항목의 줄바꿈을 구분한다. |
| CO06 | 41 | 90 × 40 dp의 모서리 30%에서 짧은 변 기준 예상값 12 dp를 확인한다. 가로와 세로를 바꿔 윤곽, 잘림과 입력 영역을 대조한다. |
| CO07 | 2–3 | 흐림 사례 모두 96 × 76 dp다. 축과 양 끝 반경이 함께 바뀐다. 먼저 반경을 일치시키고 방향과 잘림을 따로 바꾼다. |
| CO08 | 12–28 | 조명 17개 모두 90 × 50 dp다. 합성 방식은 점광원과 표면을 고정한 채 비교한다. 이후 굴곡과 재질을 하나씩 바꾸고 밝은 영역과 그림자를 분리한다. |
| CO09 | 4–5, 50–61 | [글머리표](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/Bullet) · 4행과 5행은 간격과 지름을 함께 바꾼다. 대조군의 세 값으로 분리한다. 간격만 없앨 때, 지름만 없앨 때와 속성 생략을 대조한다. |
| CO10 | 42–47, 62–88 | 테두리가 있는 한 줄과 여러 줄을 비교한다. 입력은 `left`와 `right`, 판정 항목은 `Start`와 `End`를 쓴다. 방향을 반대로 바꿔 실제로 그려진 변을 확인한 뒤 대응 관계를 판단한다. |

## 표를 읽는 방법

파일과 행 참조는 머리글을 1행으로 센다. 인덱스는 0부터다. `file`은 [호스트](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt)의 Kotlin 파일 이름이다. `arguments`는 내부 단위를 유지한다. `textLength`와 `valueLength`는 유니코드 코드 포인트 수다. 이미지 경로는 [캡처 폴더](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/README.md) 기준이다. `replay.tsv`의 길이에 `basis`를 곱하면 논리 픽셀 값이다. 초기 `clamp` 표현은 모든 피연산자가 같고 별도 실험에서는 다르다. 붙임표는 없거나 해당하지 않는 값이다. 1배율 예외 기록이 없다는 사실로 추가 캡처를 입증할 수 없다.

실제 앱에서는 [의미 정보](https://developer.android.com/develop/ui/compose/testing/semantics)와 [동기화한 프레임](https://developer.android.com/develop/ui/compose/testing/synchronization)을 독립적으로 얻는다. 초기 화면과 바뀐 화면에 대해 선택 상태, 모델 값, 공통 배치와 두 뷰어 출력을 대조한다. 변환 누락과 그리기 한계는 나눠 기록한다. 기존 파일만 대조했으며 앱 실행, 독립 화면 비교와 회귀 검증은 미검증이다.
