[English](../en/android-compose-overloads.md) | [简体中文](../zh-CN/android-compose-overloads.md) | 한국어

# Compose UI · 오버로드, 수신 객체와 생략한 입력

[SDK 소유자](android-compose-sdk.md) · [화면 대조](android-compose.md) · [호스트](android-host.md) · [입력](android-inputs.md) · [값의 출처](android-compose-values.md)

**앱이 어떤 `clickable`을 호출했는지 확인한다.** 프로젝트 의존성과 정확한 서명에서 시작한다. `CM0184`는 `interactionSource`를 생략할 수 있고 기본값은 `null`이다. `CM0183`는 `interactionSource`와 `indication` 모두 널을 허용하며 이 선언에 기본값이 없다. 호출 지점을 구분한다. 비활성화 전후에 피드백 출처, 누르고 있는 상태, 초점, 역할과 다음 동작을 확인한다.

[dui `79667a7f22bc4a9958acbbdba13e1ba8be7f91bf`](https://github.com/de-novo/dui/commit/79667a7f22bc4a9958acbbdba13e1ba8be7f91bf) · [Android artifacts](../evidence/android/compose/modules.tsv) · [ABI](../evidence/android/compose/abi.tsv) · [Kotlin](../evidence/android/compose/sources.tsv) · [`dui.tsv`](../evidence/android/compose-overloads/dui.tsv)

[`members.tsv`](../evidence/android/compose-overloads/members.tsv) · [`positions.tsv`](../evidence/android/compose-overloads/positions.tsv) · [`declarations.tsv`](../evidence/android/compose-overloads/declarations.tsv) · [`slots.tsv`](../evidence/android/compose-overloads/slots.tsv) · [`delegates.tsv`](../evidence/android/compose-overloads/delegates.tsv)

## 소스 위치 찾기

안정판 Android 묶음 15개(1.13.1과 Material 3 버전 1.5.0)에서 [역방향 대조](../evidence/android/compose/reverse.tsv) 1018개를 읽는다. 이전에 선택한 두 형태로, 컴포저블 형태 580개와 수정자 형태 438개다. 수정자 11개에도 `@Composable`이 있다. 두 사실을 모두 보존한다. 호스트 고정판과 다른 사전 공개판은 [별도 판본](android-compose-sdk.md)이다.

| 단계 | 범위 | 근거와 한계 |
| --- | --- | --- |
| `member` | 1018 | 바이너리 소유자와 JVM 서명을 유지한다. 모양과 확인 가능한 이름을 맞추면 846개는 후보가 하나다. 130개는 소스 행, 36개는 추상 선언, 5개는 함수 인자 모양, 1개는 기본 구현 도우미로 구분한다. |
| `declarationRow` | 977 | 직접 선언 977개 외에 40개가 69단계로 위임된다. `CM2111`은 `CM2109`로 연결된다. 호출 가능 여부는 소스 소유자의 가시성, 선택 동의 요건과 재정의 경로를 확인한다. |
| `position` | 7754 | 소스 인자 출현 5488개, 확장 수신 객체 455개, 디스패치 위치 1개, 컴포저 위치 591개, 그 뒤 1219개다. 소스 인자 83개를 포함해 624개는 대응하는 지역 이름이 없다. 공백을 유지한다. |
| `ordinal` | 5443 | 이 선언에 기본값이 있는 위치는 3367개이며 `null` 기본값 708개가 포함된다. 가변 인자 4개를 포함한 2076개에는 기본값이 없다. 재정의는 기본값을 상속할 수 있다. Kotlin이 실제로 고른 선언을 확인한다. |
| `question` | 988 | 바깥 물음표 974개 중 187개는 이 선언에 기본값이 없다. 다른 12개는 콜백 결과, 2개는 가변 인자 원소에 붙었다. 제네릭 타입에 표시가 없어도 대입할 타입은 확정할 수 없다. |

표의 머리글이 1행이다. 위치와 순번은 0부터 센다. `first`와 `through`는 선언의 인자 목록 또는 한 자리의 첫 행과 끝 행이다. `-`는 없거나 해당하지 않는 경우다. `defaultKind`는 문법 형태다. 이름이 있으면 참조나 호출 대상을 알려 준다. 값은 앱에서 평가한다. 기본값이 있는 직접 선언 위치 1374개는 소스 타입 끝에 물음표가 없는데도 JVM `Nullable`이 있다. 바이너리 표시만으로 호출 지점의 명시적 `null`을 허용할 수 없다.

`CM0556`은 `weight`를 `CM0551`로 위임한다. `ColumnScope`의 `CM0547`과 `RowScope`의 `CM0687`을 비교한다. 가중치 0과 양수, `fill` 생략(참)과 거짓을 확인한다. 주축에 남은 공간과 형제 항목을 본다. 이전에 이름을 못 찾은 28개와 우연히 일치한 8개는 흐름 배치의 위임이다. 너비 또는 높이 비율을 위임하는 호출도 4개 있다.

[Functions](https://kotlinlang.org/docs/functions.html) · [Delegation](https://kotlinlang.org/docs/delegation.html) · [JVM local variables](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html#jvms-4.7.13) · [Composable](https://developer.android.com/reference/kotlin/androidx/compose/runtime/Composable) · [Modifiers](https://developer.android.com/develop/ui/compose/modifiers)

## 화면 비교 사례 선택

[`unlinked.tsv`](../evidence/android/compose-overloads/unlinked.tsv) · [`scenarios.tsv`](../evidence/android/compose-overloads/scenarios.tsv) · [`ranges.tsv`](../evidence/android/compose-overloads/ranges.tsv) · [Review](../evidence/android/compose/review.tsv) · [Trials](android-compose.md)

이전에 경로 단서가 없던 258개에서 검사·테스트 단서 8개를 먼저 분리한다. 나머지는 내부 선언 131개, 명시적 공개 후보 113개, 가시성 미표시 3개, 재정의 2개와 디스패치 도우미 1개다. 131개는 기존 화면 그룹에 두고 호출자를 확인한다. 아래 표는 도우미를 포함한 다른 127개다. 지원 판정은 바뀌지 않는다.

| 사례 | 항목 | 변경할 입력과 기록할 결과 |
| --- | --- | --- |
| [OC01](https://developer.android.com/develop/ui/compose/graphics/draw/modifiers) | 5 | 설명 있는 `Canvas`(`CM0181`)와 없는 경우(`CM0182`). 그리기를 유지하고 경계를 바꾼다. 별도 비교에서 내용 그리기를 생략한다. 픽셀과 의미 정보를 따로 본다. |
| [OC02](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/tap-and-press) | 13 | 여백과 `clickable` 순서를 바꾼다. 여백 경계 안팎을 눌러 영역, 피드백, 길게 누르기, 비활성 상태와 선택 주체를 비교한다. |
| [OC03](https://developer.android.com/develop/ui/compose/accessibility/merging-clearing) | 4 | 자식 분리, 병합, 지우기를 비교한다. `mergeDescendants` 기본은 거짓이다. `progressSemantics`에서 진행량 미정과 0–1 범위, 단계 0, 범위 밖 값을 확인한다. 노출한 진행량과 채움 픽셀을 구분한다. |
| [OC04](https://developer.android.com/develop/ui/compose/migrate/interoperability-apis/views-in-compose) | 4 | `AndroidView`에는 짧은 형태와 재사용 가능한 형태가 있다. `onReset` 생략(`null`)과 콜백 제공을 대조한다. 스크롤로 나갔다 돌아온 뒤 제거한다. 생성, 초기화, 갱신, 해제와 표면 경계를 추적한다. 표면 핸들만으로 픽셀을 알 수 없다. |
| OC05 | 15 | 선택, 전송 승인·거부, 필기와 텍스트 메뉴를 대조한다. 커서, 선택 영역, 다음 동작과 플랫폼 입력 경계를 확인한다. |
| [OC06](https://developer.android.com/develop/ui/compose/touch-input/focus/change-focus-behavior) | 16 | 초점 그룹을 벗어나 초점 항목을 제거한 뒤 다시 들어간다. 대체 대상, 스크롤 요청, 강조와 키보드 동작을 확인한다. |
| [OC07](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/scroll) | 12 | 중첩 스크롤 경계에서 소비한 변위, 부모 이동, 취소와 정지 위치를 비교한다. 회전 입력이 있는 경우만 포함한다. |
| [OC08](https://developer.android.com/develop/ui/compose/graphics/draw/overview) | 4 | 벡터 그룹을 변환한다. 경로, 클립, 변환 원점과 애니메이션 속성을 나눈다. |
| [OC09](https://developer.android.com/develop/ui/compose/lists) | 4 | 키가 있는 항목을 재정렬하고 스크롤한다. 순번, 유지되는 키, 남은 항목과 보이는 경계를 구분한다. |
| OC10 | 7 | Material 서랍, 탐색, 칩과 배경 패널 상태를 비교한다. 가림막, 선택, 초점과 뒤로 가기를 기록하고 Material 3 대응 항목은 별도로 본다. |
| OC11 | 4 | 당김을 임계점 전과 지난 뒤에 놓는다. 변위, 크기 변화, 새로고침 콜백과 갱신 중 상태를 분리한다. |
| OC12 | 10 | 수정자 순서를 뒤집고 로컬 제공자를 교체한다. 크기, 그리기 순서와 동작 영역을 다시 본다. 키와 수신 범위를 보존한다. |
| OC13 | 8 | 자식을 잘랐다 드러낸다. 배치, 전역 경계와 가시성 콜백을 비교한다. `CM2331` 기본값은 0 ms와 가시 비율 1이다. |
| OC14 | 7 | 시스템 제스처 영역과 민감한 콘텐츠는 OS 조건과 캡처 정책을 확인한다. 기준에서 노출할 수 없는 보호 콘텐츠는 누락으로 남긴다. |
| OC15 | 4 | 해당 사례에 필요할 때까지 소리, 화면 켜짐과 프레임 속도 설정을 보류한다. 성능 측정과 시각 지원 판정에서 제외한다. |
| OC16 | 10 | 기존 도구 단서 8개와 `Wrap`, `toolingGraphicsLayer`를 구분한다. 컨트롤을 세기 전에 미리보기 래퍼가 없는 실제 화면을 비교한다. |

Kotlin 소스 표기, 컴파일된 위치와 기록한 판본에 근거한 정적 후보다. 프로젝트 컴파일러로 오버로드 선택을 확인해야 한다. 테마와 글자 배율을 바꿔 같은 입력을 반복한다. 이름, 서명이나 콜백 일치만으로 실행, 변환, 그리기, 독립 비교나 회귀를 확인할 수 없다. 여기서는 모두 미검증이다.
