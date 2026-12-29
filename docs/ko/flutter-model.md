[English](../en/flutter-model.md) | [简体中文](../zh-CN/flutter-model.md) | 한국어

# Flutter 입력과 공통 모델

[화면 차이와 근거 추적](flutter-paint-evidence.md) · [화면 사례](flutter-paint-cases.md)

등록된 목적지를 재현한 것으로 집계하기 전에 [사례 근거](flutter-fixtures.md)와 [스타일 표본 및 제거 대조](flutter-fixture-style.md)를 확인한다.

[63b769c91](https://github.com/de-novo/dui/tree/63b769c91f46447a412049166a4da6426f56e856)의 [소스 모델](source-model.md)에는 스타일 속성 553개가 있다. Flutter에서 직접 도달 가능한 속성은 200개다. 이 중 모델 셀 하나 이상에 Flutter 호스트 비교 성공이 있는 속성은 27개다. 비교와 원본 입력 사이 연결 정보가 없으므로 이 27개도 선택한 앱과 상태에서 근거를 확보해야 한다.

[선언 식별자](flutter-declarations.md), [후보 누락](flutter-style-gaps.md), [값 변환](flutter-conversion.md)과 [추적 사례](flutter-traces.md)를 함께 본다. 수치는 고정 파일을 읽어 대조했다. 이번 검토에서 앱, 렌더러와 비교 도구를 실행하지 않았다.


## 우선 확인할 곳

| 신호 | 속성 | 다음 근거 |
| --- | --- | --- |
| 성공한 구체 GPUI 예시 없음 | 5 | 아래 줄 높이 기준, 커서, 핸들 사례부터 검증한다. |
| 성공과 미지원 예시 공존 | 38 | 정확한 값 형태와 상태로 배치와 그리기를 확인한다. |
| 기록된 구체 예시는 모두 성공 | 157 | 생략값, 다른 상태와 생산 경로 연결을 확인한다. 다른 값의 지원은 미확인이다. |

| 속성 | 정의 | 경로 | 미지원 셀 | 첫 검사 |
| --- | --- | --- | --- | --- |
| `lineStrutFontWeight` | `widgets.Text.strutStyle` | 9 | 4 | 고정 글꼴에서 줄 높이 기준 굵기만 변경 |
| `lineStrutFontStyle` | `widgets.Text.strutStyle` | 9 | 5 | 줄 높이 강제 유무별 보통과 기울임 |
| `caretCornerRadius` | `material.TextField.cursorRadius` | 6 | 35 | 두 밀도에서 직각, 둥근 모서리와 잘림 |
| `selectionHandles` | `widgets.EditableText.showSelectionHandles` | 1 | 5 | 접힘, 범위 선택과 핸들 숨김 |
| `selectionHandleColor` | `material.TextSelectionThemeData.selectionHandleColor` | 3 | 5 | 보이는 핸들의 테마와 명시 색 비교 |

## 양방향으로 재현


1. [기본 정의](../../rules/input/native.v1.json)의 `Flutter/`와 [네이티브 입력](../../rules/input/native-inputs/flutter.v1.json)의 Flutter 블록을 고른다. `inputs` 배열을 전개해 집합 안과 사이의 중복을 검사한다. 이번 Flutter 정의, 별칭 그룹, 묶음에는 `directAlso` 추가가 없다.
2. [매트릭스 선택](../../tools/check/src/matrix/sources.rs)을 따른다. 정의에 `writes`가 있으면 빈 배열도 그대로 쓴다. 없으면 단일 쓰기를 쓴다. `list`도 포함한다. 기본 쓰기에 null이 아닌 `by.cases`를 각각 적용하고 `also`를 포함한다. `mirrored`가 명시적으로 참이나 `swapped`일 때만 반대 변도 추가한다. 조건별 대안이 있어도 표기 하나에서 각 속성을 한 번만 센다.
3. 별칭 `as`를 정의에 연결하고 수신 타입, `on` 대상과 `state` 조건을 보존한다. [매트릭스](../../rules/support-matrix.v1.json) `modelProperties[].sourceInputs.Flutter`를 역으로 펼친다. 독립적으로 전개한 두 집합은 입력과 속성 쌍 8,474개가 모두 같다. 속성 순서를 [스키마](../../schemas/source-model.v1.schema.json)와 대조한다.

| 구분 | 연결 | 쓰기 없음 | 기타 | 합계 |
| --- | --- | --- | --- | --- |
| 기본 정의 | 360 | 6 | 0 | 366 |
| 별칭 | 2,208 | 43 | 0 | 2,251 |
| 묶음 | 0 | 0 | 218 | 218 |
| 등록 | 2,568 | 49 | 218 | 2,835 |
| 직접 변환 밖 판정 | 0 | 0 | 905 | 905 |
| 전체 표기 | 2,568 | 49 | 1,123 | 3,740 |

연결된 정의 360개는 서로 다른 정의·속성 쌍 651개를 만든다. 별칭 전개 후 연결 표기 1,424개는 가능한 목적지가 하나이고 1,144개는 여러 개다. 예를 들어 `widgets.Text.style`은 목적지가 19개다. 실제로 들어온 필드를 확인한다. 쌍 집합 해시는 `Flutter/`를 빼고 표기와 속성 순으로 코드 포인트 정렬해 재현한다. 필드는 탭으로 구분하고 쌍마다 LF로 끝낸다. 헤더 없는 UTF-8 바이트의 SHA-256은 `928958d5e400718e2226ebb1170590131d65603ad5dedfc8b4a991a059f3e030`이다.

- 별칭 그룹 566개는 Flutter 정의 202개를 가리킨다. 별칭 표기 1,308개에는 선택자가 없고 674개에는 `on`만, 136개에는 `state`만, 133개에는 둘 다 있다. 인스턴스 선택과 재지정 과정에서 조건을 각각 유지한다.
- 85개 묶음 그룹은 63개 타입을 가리킨다. 멤버, 재지정과 대체를 해석한 뒤 효과를 센다. 쓰기가 없는 표기 49개는 각각 지정된 `noEffect` 값이 필요하다. 미등록 변형은 미확인으로 둔다.
- 전체 ID로 판정 905개와 [별도 소비자](../../tools/check/src/matrix/consumers.rs)를 교차한다. 216개는 [주변 조건](../../rules/input/native-surroundings.v1.json), 2개는 `ShaderMask`와 `RenderShaderMask`의 [그리기](../../rules/input/drawing.v1.json) 규칙이 있다. 판정 218개와 묶음 218개는 서로 겹치지 않는다. 나머지 687개는 비시각 275개, 요소 131개, 구성요소 120개, 맥락 85개, 주변 조건 75개와 리소스 1개다. 각각 기록된 사유를 유지한다.


## 렌더러와 독립 비교


속성 200개에 대해 [GPUI 셀](../../rules/render/gpui.json)에서 모든 출처를 합치면 지원 예시 3,271개, 구체 미지원 예시 164개다. 미지원에는 공식 증거가 없는 154개와 구체 자리표시자 10개가 포함된다. `=unresolved` 표지 200개는 구체 수치에서 제외한다. 지원된 네이티브 호스트 셀 569개에는 다른 툴킷도 포함된다. 이 수치로 Flutter 검증을 통과시킬 수 없다.

Flutter만 볼 때 [호스트 판정](../../adapters/render-gpui/fixtures/platform-verdicts.json)에 [근거 규칙](../../tools/check/src/matrix/evidence.rs)을 적용한다. 공백까지 포함한 전체 셀을 쓴다. 원본 기록을 유지하고 기록된 시리즈를 확인한 뒤 플랫폼과 셀별로 가장 강한 결과를 고른다. 직접, 동등, 불일치, 가시적 효과 없음 순이다. 동등 비교는 기존 그림을 재사용한다.

| 변형 | 직접 | 동등 | 가시 효과 없음 | 불일치 | 합계 |
| --- | --- | --- | --- | --- | --- |
| `flutter` | 3 | 4 | 1 | 0 | 8 |
| `flutter-caret` | 0 | 10 | 0 | 0 | 10 |
| `flutter-focus` | 1 | 43 | 0 | 0 | 44 |
| `flutter-layers` | 13 | 0 | 0 | 0 | 13 |
| `flutter-styles` | 28 | 309 | 10 | 0 | 347 |
| `flutter-styles@metrics` | 0 | 90 | 0 | 0 | 90 |
| `flutter-text-mask` | 1 | 0 | 3 | 0 | 4 |
| `flutter-text-mask@2x` | 1 | 0 | 3 | 0 | 4 |
| 원본 | 47 | 456 | 17 | 0 | 520 |
| 고유 | 45 | 455 | 9 | 0 | 509 |
| 직접 속성 집합 안 | 44 | 431 | 8 | 0 | 483 |

고유 셀 509개는 속성 32개에 해당한다. 200개 밖에서 `scrollbarThickness`는 직접 1개, 동등 24개가 있고 `pixelSnapping`은 가시적 효과 없음 1개다. 200개 중 기록이 있는 속성은 30개이고 이 중 3개는 보이지 않는 변화만 있다. 나머지 170개는 독립 호스트 관측을 확보할 때까지 미검증이다.

## 속성별 조회


전체 표기는 [매트릭스](support-matrix.md)에서 속성으로 조회한다. `G`는 기하 영향, `I`는 상속이다. 200개 중 82개는 `G`만, 28개는 `I`만, 21개는 둘 다, 69개는 둘 다 없다. 정의와 경로는 가능한 생산자를 센다. GPUI는 전체 출처의 구체 사례를 지원 / 미지원으로 표시한다. Flutter는 고유 호스트 셀의 직접 / 동등 / 가시 효과 없음이다. 불일치 판정은 기록되지 않았다. 대시는 근거가 없다는 뜻이다.

### 성공 예시 없음

| 속성 | `G I` | 정의 | 경로 | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `caretCornerRadius` | `-I` | 1 | 6 | 0/35 | 0/0/1 |
| `lineStrutFontStyle` | `G-` | 1 | 9 | 0/5 | 0/0/1 |
| `lineStrutFontWeight` | `G-` | 1 | 9 | 0/4 | 0/0/1 |
| `selectionHandleColor` | `-I` | 1 | 3 | 0/5 | — |
| `selectionHandles` | `-I` | 1 | 1 | 0/5 | — |

### 지원과 미지원 혼재

| 속성 | `G I` | 정의 | 경로 | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `anchorPlacement` | `G-` | 6 | 6 | 9/1 | — |
| `backdropBlur` | `--` | 3 | 9 | 46/1 | — |
| `blendMode` | `--` | 1 | 5 | 19/14 | 13/0/0 |
| `borderBottomWidth` | `G-` | 2 | 8 | 35/1 | — |
| `borderLeftWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderRightWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderTopWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderWidth` | `G-` | 1 | 2 | 35/1 | — |
| `caretColor` | `-I` | 6 | 14 | 3/2 | 1/2/0 |
| `caretHeight` | `-I` | 1 | 7 | 35/1 | 1/33/1 |
| `caretLayer` | `-I` | 2 | 2 | 3/2 | 1/2/1 |
| `caretWidth` | `-I` | 1 | 6 | 35/1 | 1/34/0 |
| `contentTintColor` | `--` | 1 | 6 | 3/2 | — |
| `controlThumbColor` | `--` | 1 | 13 | 1/3 | — |
| `controlTrackColor` | `--` | 1 | 19 | 1/3 | — |
| `elevation` | `--` | 3 | 104 | 6/29 | — |
| `elevationLight` | `-I` | 1 | 101 | 3/2 | — |
| `fontMetricsRounding` | `GI` | 4 | 176 | 4/3 | 1/2/1 |
| `imageSampling` | `-I` | 1 | 15 | 5/2 | — |
| `initialScrollOffsetX` | `G-` | 1 | 2 | 36/1 | — |
| `initialScrollOffsetY` | `G-` | 1 | 2 | 36/1 | — |
| `layoutQuarterTurns` | `G-` | 2 | 2 | 2/1 | 1/1/0 |
| `leadingDistribution` | `GI` | 4 | 175 | 3/1 | — |
| `lineStrutLeading` | `G-` | 1 | 9 | 3/1 | — |
| `lineStrutLeadingDistribution` | `G-` | 1 | 9 | 4/1 | — |
| `lineStrutLineHeight` | `G-` | 1 | 9 | 4/1 | — |
| `scrollbarPlacement` | `G-` | 3 | 3 | 3/6 | 1/2/1 |
| `selectionHighlightHeight` | `-I` | 1 | 6 | 7/2 | 5/2/1 |
| `selectionHighlightWidth` | `-I` | 1 | 6 | 4/1 | 2/2/0 |
| `shadowBlur` | `--` | 1 | 1 | 35/1 | — |
| `shadowSpread` | `--` | 1 | 1 | 35/1 | — |
| `shadowX` | `--` | 1 | 1 | 35/1 | — |
| `shadowY` | `--` | 1 | 1 | 35/1 | — |
| `textBoxEdge` | `GI` | 1 | 10 | 9/14 | — |
| `textScale` | `GI` | 1 | 21 | 4/1 | 1/2/0 |
| `tickMarks` | `--` | 2 | 2 | 2/2 | — |
| `wheelCurvature` | `--` | 4 | 4 | 3/1 | 1/2/0 |
| `wheelOffAxis` | `--` | 4 | 4 | 2/1 | 1/1/0 |

### 기록된 구체 예시 지원

| 속성 | `G I` | 정의 | 경로 | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `accentColor` | `-I` | 1 | 28 | 5/0 | — |
| `alignContent` | `G-` | 2 | 5 | 10/0 | — |
| `alignItems` | `G-` | 9 | 47 | 7/0 | — |
| `alignSelf` | `G-` | 1 | 4 | 9/0 | — |
| `aspectRatio` | `G-` | 2 | 4 | 4/0 | — |
| `background` | `--` | 12 | 586 | 3/0 | — |
| `blockEllipsis` | `-I` | 1 | 7 | 4/0 | — |
| `borderBottomColor` | `--` | 1 | 5 | 3/0 | — |
| `borderBottomLeftRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderBottomRightRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderBottomStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderColor` | `--` | 1 | 8 | 3/0 | — |
| `borderLeftColor` | `--` | 1 | 5 | 3/0 | — |
| `borderLeftStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderRightColor` | `--` | 1 | 5 | 3/0 | — |
| `borderRightStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderStyle` | `G-` | 2 | 4 | 12/0 | — |
| `borderTopColor` | `--` | 1 | 5 | 3/0 | — |
| `borderTopLeftRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderTopRightRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderTopStyle` | `G-` | 1 | 5 | 12/0 | — |
| `bottom` | `G-` | 1 | 6 | 37/0 | — |
| `boxShadow` | `--` | 4 | 30 | 3/0 | — |
| `boxShape` | `--` | 1 | 1 | 10/0 | — |
| `boxSizing` | `G-` | 1 | 53 | 4/0 | — |
| `caretOffsetX` | `-I` | 2 | 2 | 35/0 | 1/34/0 |
| `caretOffsetY` | `-I` | 2 | 2 | 35/0 | 1/34/0 |
| `clipShape` | `--` | 4 | 11 | 10/0 | — |
| `color` | `-I` | 5 | 290 | 3/0 | — |
| `colorScheme` | `--` | 1 | 7 | 5/0 | — |
| `columnDividerColor` | `--` | 1 | 3 | 4/0 | — |
| `columnDividerStyle` | `--` | 1 | 3 | 12/0 | — |
| `columnDividerWidth` | `--` | 1 | 3 | 35/0 | — |
| `columnGap` | `G-` | 5 | 20 | 36/0 | — |
| `contentLanguage` | `GI` | 4 | 182 | 4/0 | — |
| `contentMirroring` | `--` | 1 | 7 | 4/0 | — |
| `contentTintMode` | `--` | 1 | 5 | 8/0 | — |
| `cornerBottomLeftShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerBottomRightShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerTopLeftShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerTopRightShape` | `--` | 2 | 87 | 6/0 | — |
| `direction` | `G-` | 11 | 83 | 7/0 | — |
| `display` | `G-` | 9 | 63 | 25/0 | — |
| `edgeCutoutMargin` | `--` | 1 | 1 | 35/0 | — |
| `edgeRendering` | `-I` | 1 | 7 | 6/0 | — |
| `elevationAmbientColor` | `--` | 1 | 54 | 3/0 | — |
| `elevationSpotColor` | `--` | 1 | 54 | 3/0 | — |
| `fillLayers` | `--` | 9 | 11 | 3/0 | — |
| `fillRule` | `-I` | 1 | 1 | 4/0 | — |
| `filter` | `G-` | 2 | 11 | 13/0 | — |
| `firstBaselineOffset` | `G-` | 1 | 2 | 36/0 | — |
| `flexBasis` | `G-` | 4 | 7 | 41/0 | — |
| `fontFamily` | `GI` | 4 | 169 | 3/0 | — |
| `fontFeatures` | `GI` | 3 | 165 | 3/0 | — |
| `fontSize` | `GI` | 4 | 182 | 47/0 | — |
| `fontStyle` | `GI` | 3 | 165 | 4/0 | — |
| `fontVariationAxes` | `GI` | 7 | 173 | 3/0 | — |
| `fontWeight` | `GI` | 5 | 171 | 3/0 | — |
| `foregroundLayers` | `--` | 1 | 2 | 5/0 | — |
| `gap` | `G-` | 1 | 3 | 36/0 | — |
| `gridAutoColumns` | `G-` | 1 | 3 | 9/0 | — |
| `gridTemplateColumns` | `G-` | 2 | 3 | 9/0 | — |
| `gridTemplateRows` | `G-` | 1 | 1 | 9/0 | — |
| `grow` | `G-` | 5 | 8 | 3/0 | — |
| `height` | `G-` | 28 | 195 | 41/0 | — |
| `heightStep` | `G-` | 2 | 2 | 35/0 | 1/34/0 |
| `hyphenation` | `GI` | 1 | 4 | 5/0 | — |
| `imageResolution` | `G-` | 6 | 6 | 3/0 | 1/2/0 |
| `imageSlice` | `--` | 1 | 1 | 3/0 | — |
| `inlineTruncation` | `--` | 2 | 8 | 4/0 | — |
| `justifyContent` | `G-` | 9 | 48 | 9/0 | — |
| `justifyItems` | `G-` | 1 | 3 | 7/0 | — |
| `justifySelf` | `G-` | 1 | 3 | 9/0 | — |
| `left` | `G-` | 15 | 28 | 37/0 | — |
| `lensFocusOffsetX` | `--` | 3 | 3 | 35/0 | 1/34/0 |
| `lensFocusOffsetY` | `--` | 3 | 3 | 35/0 | 1/34/0 |
| `lensMagnification` | `--` | 10 | 10 | 3/0 | — |
| `letterSpacing` | `GI` | 3 | 168 | 37/0 | — |
| `lineHeight` | `GI` | 4 | 181 | 38/0 | — |
| `lineStrutFontFamily` | `G-` | 1 | 9 | 5/0 | — |
| `lineStrutFontSize` | `G-` | 1 | 9 | 36/0 | — |
| `lineStrutMode` | `G-` | 1 | 9 | 4/0 | — |
| `marginBottom` | `G-` | 4 | 30 | 37/0 | — |
| `marginEnd` | `G-` | 3 | 30 | 37/0 | — |
| `marginStart` | `G-` | 3 | 32 | 37/0 | — |
| `marginTop` | `G-` | 5 | 31 | 37/0 | — |
| `maxHeight` | `G-` | 11 | 69 | 42/0 | — |
| `maxLines` | `G-` | 1 | 22 | 4/0 | — |
| `maxWidth` | `G-` | 9 | 63 | 42/0 | — |
| `minHeight` | `G-` | 11 | 94 | 41/0 | — |
| `minInteractiveSize` | `G-` | 1 | 13 | 35/0 | — |
| `minLines` | `G-` | 1 | 5 | 3/0 | — |
| `minWidth` | `G-` | 12 | 89 | 41/0 | — |
| `opacity` | `--` | 3 | 21 | 3/0 | — |
| `order` | `G-` | 1 | 6 | 3/0 | — |
| `outlineColor` | `--` | 6 | 145 | 3/0 | — |
| `outlineOffset` | `--` | 6 | 141 | 36/0 | — |
| `outlineStyle` | `--` | 6 | 145 | 12/0 | — |
| `outlineWidth` | `--` | 6 | 141 | 35/0 | — |
| `overflowX` | `G-` | 8 | 100 | 7/0 | — |
| `overflowY` | `G-` | 9 | 102 | 7/0 | — |
| `paddingBottom` | `G-` | 3 | 140 | 36/0 | — |
| `paddingEnd` | `G-` | 3 | 145 | 36/0 | — |
| `paddingStart` | `G-` | 4 | 148 | 36/0 | — |
| `paddingTop` | `G-` | 3 | 140 | 36/0 | — |
| `paragraphSpacing` | `GI` | 1 | 2 | 35/0 | — |
| `placementFallbacks` | `G-` | 3 | 4 | 27/0 | — |
| `placementVisibility` | `G-` | 6 | 11 | 6/0 | — |
| `position` | `G-` | 15 | 42 | 7/0 | — |
| `replacedContentFit` | `--` | 1 | 5 | 9/0 | — |
| `replacedContentPosition` | `--` | 1 | 6 | 6/0 | — |
| `right` | `G-` | 7 | 13 | 37/0 | — |
| `rowDividerColor` | `--` | 1 | 3 | 4/0 | — |
| `rowDividerStyle` | `--` | 1 | 3 | 12/0 | — |
| `rowDividerWidth` | `--` | 1 | 3 | 35/0 | — |
| `rowGap` | `G-` | 5 | 12 | 36/0 | — |
| `scrollbarInsetBottom` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetEnd` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetStart` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetTop` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarWidth` | `G-` | 2 | 21 | 5/0 | — |
| `shadowColor` | `--` | 1 | 1 | 3/0 | — |
| `shrink` | `G-` | 1 | 1 | 3/0 | — |
| `strokeAlignment` | `--` | 2 | 2 | 3/0 | — |
| `strokeLineCap` | `-I` | 1 | 3 | 5/0 | — |
| `strokeLineJoin` | `-I` | 1 | 1 | 5/0 | — |
| `strokeMiterlimit` | `-I` | 1 | 1 | 3/0 | — |
| `strokePaint` | `-I` | 1 | 4 | 5/0 | — |
| `strokeWidth` | `-I` | 1 | 5 | 36/0 | — |
| `subtreeFit` | `G-` | 1 | 2 | 10/0 | — |
| `textAlign` | `GI` | 3 | 18 | 11/0 | — |
| `textBoxTrim` | `G-` | 1 | 10 | 6/0 | — |
| `textDecorationColor` | `--` | 3 | 165 | 3/0 | — |
| `textDecorationLine` | `--` | 3 | 165 | 6/0 | — |
| `textDecorationStyle` | `--` | 3 | 165 | 7/0 | — |
| `textDecorationThickness` | `--` | 3 | 165 | 38/0 | — |
| `textFillColor` | `-I` | 1 | 1 | 4/0 | — |
| `textMask` | `GI` | 2 | 9 | 7/0 | 1/0/0 |
| `textShadow` | `-I` | 3 | 167 | 3/0 | — |
| `textStrokeColor` | `-I` | 1 | 1 | 4/0 | — |
| `textStrokeWidth` | `-I` | 1 | 1 | 35/0 | — |
| `textWidthBasis` | `GI` | 1 | 9 | 4/0 | — |
| `top` | `G-` | 14 | 30 | 37/0 | — |
| `transform` | `G-` | 8 | 23 | 6/0 | — |
| `transformOriginX` | `G-` | 3 | 15 | 36/0 | — |
| `transformOriginY` | `G-` | 3 | 15 | 36/0 | — |
| `verticalAlign` | `G-` | 2 | 2 | 47/0 | — |
| `visibility` | `-I` | 1 | 2 | 5/0 | — |
| `wheelCompactness` | `--` | 4 | 4 | 3/0 | 1/2/0 |
| `wheelPerspective` | `--` | 3 | 3 | 3/0 | 1/2/0 |
| `whiteSpace` | `GI` | 1 | 6 | 8/0 | — |
| `width` | `G-` | 24 | 165 | 41/0 | — |
| `widthStep` | `G-` | 2 | 2 | 35/0 | 1/34/0 |
| `wordSpacing` | `GI` | 3 | 168 | 37/0 | — |
| `wrap` | `G-` | 1 | 2 | 7/0 | — |
| `writingDirection` | `GI` | 1 | 21 | 4/0 | — |
| `zIndex` | `--` | 4 | 4 | 4/0 | — |
