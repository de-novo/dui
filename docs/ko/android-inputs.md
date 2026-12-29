[English](../en/android-inputs.md) | [简体中文](../zh-CN/android-inputs.md) | 한국어

# Android 입력과 모델 공백

[화면](android-ui.md) · [컨트롤](android-controls.md) · [모델](source-model.md) · [근거 파일](../evidence/android/model/dui.tsv)

[`1c52849964d004075f88f1a973eb6bba32444f2a`](https://github.com/de-novo/dui/commit/1c52849964d004075f88f1a973eb6bba32444f2a)의 [행렬](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/support-matrix.v1.json)에서 등록된 입력 경로 2,142개 중 1,301개에 대상 속성이 있다. 대상 속성은 변환을 확인할 위치다. 이것만으로 원본 감지, 실행 상태, 적용값, 화면 모양이나 접근성을 확인할 수 없다. 집계 단위는 규칙 경로다. 오버로드와 상태 조합은 따로 검증한다.

## 양방향 추적

| 항목 | Views / XML · `Android` | `Compose` |
| --- | --- | --- |
| 경로 · [Views](../evidence/android/model/views/paths.tsv) · [Compose](../evidence/android/model/compose/paths.tsv) | 661 | 1,481 |
| 대상 있는 정의 / 없는 정의 | 288 / 1 | 311 / 1 |
| 대상 있는 별칭 / 없는 별칭 | 140 / 7 | 562 / 1 |
| 묶음 / 명시된 사유 | 120 / 105 | 166 / 440 |
| 대상이 있는 경로 / 대상이 여럿인 경로 | 428 / 172 | 873 / 433 |
| 고유 입력·속성 쌍 | 1,385 | 1,984 |
| 속성 / 기하에 영향 / 상속 | 163 / 100 / 47 | 190 / 102 / 55 |
| `writes.tsv` · [Views](../evidence/android/model/views/writes.tsv) · [Compose](../evidence/android/model/compose/writes.tsv) | 385 | 824 |

`input`부터 본다. `source`와 0부터 시작하는 JSON `pointer`로 [기본 레코드](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/input/native.v1.json) 또는 [플랫폼 그룹](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/input/native-inputs/android.v1.json)을 찾는다. 별칭은 부위, 상태와 소유자를 보존한 채 `alias`를 `definition`에 연결한다. `writeIndex` 순서를 따라가되 선택값이 결정된 후에만 분기를 고른다. 값 매핑, 좌우 반전과 추가 대상을 펼친다. [수집기](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/tools/check/src/matrix/sources.rs#L74-L109)에 따라 `directAlso`는 선언한 등록에만 적용한다. 대시는 필드가 없다는 뜻이다. 형식, 기본값이나 순서가 모호할 때는 고정된 원본을 본다.

385행과 824행에는 부분, 조건부, 복합 쓰기가 포함된다. Compose의 선택 조건이 있는 쓰기 14개를 28개 분기 행으로 펼쳤다. 부모 축, 스크롤바 방향, 페인트 스타일이 예다. 합집합에 있어도 해당 상태에서 적용되지 않을 수 있다. `flags` 열에 우선순위, 그룹 해석과 대입 등 옵션을 남겼다. 변환 기본값과 SDK 기본값이 다를 수 있다.

[속성 231개](../evidence/android/model/concepts.tsv)와 계열별 표에서 역추적한다 · [Views](../evidence/android/model/views/properties.tsv) · [Compose](../evidence/android/model/compose/properties.tsv). 공통 122개, 이 자료에서 Views에만 경로가 있는 속성 41개, Compose에만 있는 속성 68개다. 이름이 같아도 단위, 생명주기나 배치가 다를 수 있다. `dp`, `sp`, 픽셀, 부모 제약과 실제 방향을 보존한다.

## 직접 스타일 속성이 없는 입력

| 사유 | Views | Compose | 다음 확인 항목 |
| --- | --- | --- | --- |
| `surroundings` | 80 | 96 | 테마, 부모, 상속값, 배치나 다른 노드를 찾고 선택한 환경을 기록한다. |
| `component` | 0 | 116 | 생성자 인자, 콘텐츠 슬롯, 부위와 컨트롤 상태를 추적한다. |
| `layout-result` / `measure-code` | 0 / 0 | 60 / 35 | 측정값, 정렬선, 제약과 배치 단계를 기록한다. |
| `not-visual` / `not-a-style` | 13 / 2 | 54 / 51 | 다음 동작, 의미 정보와 화면 결과를 확인한다. `contentDescription`은 표시 텍스트와 분리한다. |
| `resource` / `context` | 6 / 2 | 9 / 17 | 빌드 변형, 리소스, 활성 소유자와 테마 연결을 해석한다. |
| `device` / `runtime-state` | 2 / 0 | 0 / 2 | 실제 창 또는 실행 중인 값을 관측한다. |

사유가 있는 행 중 Views 80개, Compose 69개에는 `separate` 규칙이 있다. 위 표와 겹치는 수치다. `R.attr.textAppearance` 같은 묶음은 최종값을 결정하기 전에 해석한다. 별도로 Views의 `noWrites` 8개는 색조 모드이고 Compose 2개는 스크롤바 방향이다. 속성을 직접 쓰지 않는 값도 다른 분기를 선택할 수 있다.

## 값 단위로 독립 대조

[호스트 값 표](../evidence/android/model/host-values.tsv)는 [행렬의 우선순위](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/tools/check/src/matrix/evidence.rs#L187-L228)에 따라 기록 690건을 플랫폼과 셀의 조합 678개로 정리한다. [속성별 합계](../evidence/android/model/host-comparisons.tsv)는 각 조합의 가장 강한 기록을 센다. 직접 일치는 검증된 사례에서 값을 제거하면 그림이 달라졌다는 뜻이다. 동등 일치는 검증된 그림을 재사용한다. 가시적 변화가 없거나 불일치하면 일치 근거로 삼지 않는다.

| 집계 범위 | 속성 | 직접 | 동등 | 가시적 변화 없음 | 불일치 |
| --- | --- | --- | --- | --- | --- |
| Views | 31 | 39 | 351 | 3 | 0 |
| Compose | 24 | 31 | 244 | 10 | 0 |
| Views · 입력 경로 있음 | 28 | 36 | 315 | 2 | 0 |
| Compose · 입력 경로 있음 | 22 | 30 | 242 | 9 | 0 |

Views는 `overflowClipRadius`, `elevationUnderBox`, `pixelSnapping`에 해당 계열 입력 연결 없이 비교 기록이 있다. Compose의 `pixelSnapping`과 `flexShareRounding`도 같다. 양쪽 모두 입력 연결과 호스트 결과가 있는 속성은 `lineHeightMode`와 `caretColor`뿐이다. `caretColor`의 Views 기록은 가시적 변화가 없다. 캐럿 숨김과 캐럿 색상 변경을 따로 시험한다.

[GPUI 표](../evidence/android/model/viewer.tsv)는 `properties.tsv`의 원시 합계에서 속성마다 `=unresolved` 표식 하나를 뺀다. 속성 231개 중 174개는 기록된 구체적 예제가 모두 지원되고 53개는 일부만, 4개는 하나도 지원되지 않는다. 구체적 값의 자리표시자는 분모에 남긴다. GPUI 예제에는 다른 툴킷이나 Chrome의 근거도 있다. 이 수치로 Android 일치를 확정할 수 없다.

| 먼저 분리할 속성 | 지원 / 구체적 예제 | 독립 검증 사례 |
| --- | --- | --- |
| `fallbackFontSpacing` | 0 / 4 | 글꼴 패밀리를 유지하고 대체 글꼴이 필요한 조건만 바꾼다. 상승·하강 높이, 행 상자와 잘림을 비교한다. |
| `slotPlacement` | 0 / 10 | 레이블과 아이콘을 고정한다. 콘텐츠 위치를 바꾸고 차지하는 공간, 터치 경계와 읽기 순서를 확인한다. |
| `tallScriptGlyphVariant` | 0 / 5 | 같은 행에서 세로로 긴 글자와 라틴 문자를 비교하고 선택된 실제 글꼴과 기준선을 기록한다. |
| `grainTexture` | 0 / 3 | 기하와 입력을 고정하고 효과를 끈 프레임과 켠 상태의 반복 프레임을 비교한다. 난수나 시간 의존성이 남으면 공백으로 표시한다. |

선언과 적용값을 구분한다. 해석하지 못한 입력은 변환기의 `unresolvedStyle` 근거로 확인한다. 모델이 표현할 수 없는 최종 스타일 개념은 `unmodeledStyle`에 보존한다. 그릴 수 없는 값은 사유와 함께 렌더러 공백으로 남긴다. 관측이 없으면 미검증이다.
