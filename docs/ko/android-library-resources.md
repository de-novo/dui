[English](../en/android-library-resources.md) | [简体中文](../zh-CN/android-library-resources.md) | 한국어

# Android Views · 컨트롤 스타일과 상태별 색상

[라이브러리](android-libraries.md) · [라이브러리 호출](android-library-ui-calls.md) · [호스트 입력](android-view-host.md) · [모델](mobile-model.md) · [그림과 전환](android-library-artwork.md)

**스위치를 누를 때를 추적한다.** `styles.tsv` 1430행의 `Widget.Material3.CompoundButton.MaterialSwitch`에는 `thumbTint`를 포함한 항목 12개가 있다. `@color/mtrl_switch_thumb_tint`를 따라 `selectors.tsv` 266행을 연다. `states.tsv`에서 `selectorRow=266`인 행을 고른다. 비트 순서는 선택, 활성화, 누름이다.

[`styles.tsv`](../evidence/android/library-resources/styles.tsv) · [`items.tsv`](../evidence/android/library-resources/items.tsv) · [`chains.tsv`](../evidence/android/library-resources/chains.tsv) · [`selectors.tsv`](../evidence/android/library-resources/selectors.tsv) · [`states.tsv`](../evidence/android/library-resources/states.tsv) · [`scalars.tsv`](../evidence/android/library-resources/scalars.tsv) · [`refs.tsv`](../evidence/android/library-resources/refs.tsv)

| 비트 | 첫 일치 항목 | 매크로가 가리키는 테마 입력 | 확인할 내용 |
| --- | --- | --- | --- |
| `000`, `001` | 1 | `?attr/colorOnSurface` | 비활성·미선택. 알파 참조를 유지한다. |
| `100`, `101` | 2 | `?attr/colorSurface` | 비활성·선택. 여기서는 누름 비트가 영향을 주지 않는다. |
| `111` | 3 | `?attr/colorPrimaryContainer` | 선택한 채 누르고 있다. |
| `110` | 4 | `?attr/colorOnPrimary` | 누르지 않은 선택 상태다. |
| `011` | 5 | `?attr/colorOnSurfaceVariant` | 미선택 상태에서 누른다. |
| `010` | 6 | `?attr/colorOutline` | 누르지 않은 미선택 상태다. |

`chains.tsv`에서 프레임워크 경계 전까지 1430 → 433 → 270행을 따라간다. 조건 없는 부모를 쓰면 서로 다른 속성 이름 17개 중 5개가 상속되며 앞선 선언 3개가 덮인다. 아이콘 크기는 16dp를 가리킨다. 아이콘, 트랙, 장식의 색과 [LC01](android-library-ui-calls.md)의 애니메이션을 따로 확인한다. 스위치가 상태 배열을 직접 만들 수 있다. 배열과 테마 값을 확인한 뒤 색을 판단한다.

## 문맥에 따른 입력 해석

[dui `dc5ea8a846d1daf25f51649f1b7f9ffcc350ec92`](https://github.com/de-novo/dui/commit/dc5ea8a846d1daf25f51649f1b7f9ffcc350ec92) · [Android 37.2](../evidence/android/entry/archives.tsv) · [AAR](../evidence/android/libraries/modules.tsv) · [`dui.tsv`](../evidence/android/library-resources/dui.tsv) · [`files.tsv`](../evidence/android/library-resources/files.tsv) · [`other-pins.tsv`](../evidence/android/library-resources/other-pins.tsv) · [`sources.tsv`](../evidence/android/library-resources/sources.tsv)

컨트롤의 문맥에서 앱이 병합한 리소스, 현재 테마와 오버레이를 확인한다. 실제 환경에 맞춰 리소스를 각각 고른다. 속성을 읽을 때는 XML 직접값, 뷰 스타일, 기본 스타일, 테마 순으로 본다. `defStyleAttr`가 0이거나 테마에 없을 때 `defStyleRes`가 대체한다. 이후 설정 호출과 텍스트 스팬을 따로 확인한다. 네임스페이스, 단위, `@null`, `@empty`, 생략을 구분한다.

[Resources.Theme](https://developer.android.com/reference/android/content/res/Resources.Theme) · [Styles and themes](https://developer.android.com/develop/ui/views/theming/themes) · [Configuration](https://developer.android.com/guide/topics/resources/providing-resources) · [ColorStateList](https://developer.android.com/guide/topics/resources/color-list-resource)

| 범위 | `pin` | `compare` | 집계 기준 |
| --- | --- | --- | --- |
| 스타일 | 1762 | 1756 | 모듈과 구성별 이름이다. 각 묶음에 부모, 테마와 텍스트 모양을 포함해 이름 1513개가 있다. |
| 부모 | 1070 / 322 / 201 / 169 | 1070 / 320 / 199 / 167 | 라이브러리 지정, 점으로 구분한 이름에서 추론, 프레임워크 지정, 명시적 공백 순이다. |
| `Widget.*` | 503 + 26 | 503 + 24 | 기본과 조건부 선언이다. Core 비교판에서 알림 동작 스타일의 별도 API 21 판본이 사라진다. |
| 항목 | 7872 | 7868 | 스타일 항목마다 이름과 값을 센다. 항목이 없어도 부모가 달라질 수 있다. |
| 단일 값 | 2704 | 2700 | `values*` 파일의 치수, 색, 매크로, 정수, 불리언과 드로어블 값이다. `dimen` 아래 실수 등 형식과 단위를 유지한다. |
| 색상 목록 | 273 / 872 | 265 / 847 | 파일과 순서가 있는 항목이다. 추가 [호스트 묶음](android-view-host.md) 29개에는 스타일 선언이나 색상 목록이 더 없다. |

라이브러리 모듈 17개에 판본 31개가 있다. 원본 파일이 달라도 기록한 선언이 같으면 `both`를 쓴다. 파일과 표의 행은 TSV 머리글을 포함해 1부터 센다. `pinFile` 또는 `compareFile`에서 원본 묶음과 내부 파일 해시를 찾는다. 위젯의 `baseRows`는 지정한 선언에서 시작해 기본 부모를 따라간다. `allRows`는 대안도 포함한다. 고정판 시작점 529개 중 257개는 구조상 경로가 여러 개다. 환경 조건으로 경로 전체가 제외될 수도 있다. 부모 경로만으로 앱의 최종값을 결정할 수 없다.

참조 키 4844개 중 529개는 프레임워크 필드, 1011개는 [속성 후보](../evidence/android/libraries/attributes.tsv), 3102개는 이 스타일·단일 값·색상 표로 이어진다. 200개는 라이브러리 `R.txt` 기호(모듈과 행)에서 멈춘다. 선택자 272의 `?attr/android:textColorPrimary`와 `?attr/android:textColorSecondary`는 네임스페이스 순서가 특이하다. 컴파일된 리소스를 확인할 때까지 모두 원문 표기를 유지한다. `-`는 없거나 해당하지 않는 경우다.

## 앱 상태를 가정하지 않고 선택자 확인하기

파일별로 `bitOrder`에 나열한 플래그가 없는 경우(0)와 있는 경우(1)를 대조한다. 필수 플래그가 있고 제외 플래그가 없는 첫 항목을 찾는다. `*`는 플래그가 없는 단일 조합이다. 이 비교에서 색상, 알파, `lStar`는 값 입력이다. 원본 빌드에서 속성 ID, 리소스를 읽는 구현, API 수준과 전달된 상태를 확인한다. Android와 호환 라이브러리의 알파 필드를 분리한다.

고정판은 조합 2091개, 비교판은 1997개다. 두 묶음 모두 목록 9개에서 앞선 조건이 같거나 더 넓은 항목 24개를 찾았다. 무조건 항목이 없는 목록 15개 중 13개는 모든 조합을 처리하고 2개는 하나씩 남긴다. 일치하지 않으면 [getColorForState](https://developer.android.com/reference/android/content/res/ColorStateList) 호출자가 넘긴 대체값을 확인한다. 이 결과는 정적 조건 비교다. 도달 가능성, 기본 색과 최종 픽셀은 별도 근거가 필요하다.

| 사례 | 표와 행 | 입력 하나를 바꿔 비교할 내용 |
| --- | --- | --- |
| LR01 | `styles.tsv` 1351, 510, 586 | `TabLayout`은 기본에서 채우고 가로 모드와 최소 너비 600dp 조건에서는 가운데에 둔다. 599dp와 600dp에서 회전해 표시선 너비와 선택 탭을 확인한다. |
| LR02 | `styles.tsv` 1644, 579 | 액션 바 `PrimarySurface`의 항목은 양쪽 모두 0개다. 야간에는 부모가 `Primary`에서 `Surface`로 바뀐다. 다시 만든 후 배경, 제목과 아이콘 색을 본다. |
| LR03 | `styles.tsv` 1501, 511 | 선택 문구가 긴 달력을 회전한다. 가로 모드는 자동 크기 상한 `32sp`와 위 여백 `0dp`를 선언한다. 글자 배율을 따로 키워 줄 수, 잘림과 초점을 기록한다. |
| LR04 | `styles.tsv` 1373, 608 | API 28 경계에서 하단 탐색을 확인한다. 조건부 스타일의 윤곽 그림자 색 둘은 투명색을 참조한다. 높이, 모양과 선택을 따로 보존한다. |
| LR05 | `selectors.tsv` 119, 138 | 목록 위쪽 보조 문구에서 `android:checked`(`0x01010106`)와 `android:state_checked`(`0x010100a0`)를 분리한다. 선택 후 비활성화한다. 라디오 색은 위치 1과 2, 이어서 3과 7을 비교한다. 실제 상태 ID와 선택 항목을 기록한다. |
| LR06 | `selectors.tsv` 142, 172 | 일반 항목 리플의 `000`과 시간 선택 버튼 배경의 `10`을 확인한다. 전달한 대체 색과 실제 도달 여부를 기록한다. 다른 테마에서 반복한다. |

최종 출처와 값, 변환 개념, 측정한 배치, 그리기와 독립 비교를 따로 기록한다. 이번 분석에서는 앱, 호스트와 뷰어를 실행하지 않았다. 재현과 지원 판정은 모두 미검증이다.
