[English](../en/android-compose-values.md) | [简体中文](../zh-CN/android-compose-values.md) | 한국어

# Compose UI · 화면의 값은 어디서 정해지는가

[SDK](android-compose-sdk.md) · [오버로드](android-compose-overloads.md) · [스위치 재현](android-compose.md) · [호스트](android-host.md)

`AC02`부터 본다. 선택 상태가 그대로여도 스위치 색은 바뀔 수 있다. 픽셀 차이를 분석하기 전에 Material 버전, 활성 상태, 테마, 명시한 값, 프레임을 기록한다. 색상 생성 함수와 스위치, 그려진 손잡이의 증거를 구분한다. 아래 모든 사례의 앱 동작은 **미검증**이다.

2026-12-29 · [dui `7b37090318ef917400ed11a9585b4f8324a834e1`](https://github.com/de-novo/dui/commit/7b37090318ef917400ed11a9585b4f8324a834e1) · [1.13.1, 1.5.0](../evidence/android/compose/modules.tsv) · [Kotlin](../evidence/android/compose/sources.tsv) · [SwitchDefaults](https://developer.android.com/reference/kotlin/androidx/compose/material3/SwitchDefaults) · [ColorScheme](https://developer.android.com/reference/kotlin/androidx/compose/material3/ColorScheme)

## 표에서 스위치 추적하기

[`members.tsv`](../evidence/android/compose-values/members.tsv) · [`declarations.tsv`](../evidence/android/compose-values/declarations.tsv) · [`inputs.tsv`](../evidence/android/compose-values/inputs.tsv) · [`positions.tsv`](../evidence/android/compose-values/positions.tsv) · [`cases.tsv`](../evidence/android/compose-values/cases.tsv) · [`ranges.tsv`](../evidence/android/compose-values/ranges.tsv)

머리글 다음 2행부터 세며 위치는 0부터 센다. `module`, `binary`, `jvmName`, `descriptor`를 함께 사용한다. `prior` 열은 [기존 JVM 멤버](../evidence/android/compose/abi.tsv)를 가리킨다. 프로젝트 컴파일러로 호출을 식별할 때까지 오버로드 선택을 미확정으로 둔다.

| 멤버 → 선언 | 비교 대상 |
| --- | --- |
| `1764 → 669` · `CM1768` | 인수가 없는 함수는 테마를 읽는다. 두 색상 구성에서 최종 색을 기록한다. |
| `1765 → 670` · `CM1769` | 다른 오버로드에는 기본값이 16개다. `checkedThumbColor`만 바꾸고 나머지 15개를 각각 비교한다. 투명한 테두리와 테두리가 없는 경우도 비교한다. |
| `CS0794` · 344, 368–465, 566–614 | 활성과 선택을 교차한다. 손잡이, 트랙, 테두리, 아이콘을 각각 확인한다. 비활성·선택 상태의 손잡이는 표면색 위에 합성하는 불투명도까지 따라간다. 아이콘 제공 여부는 색만으로 알 수 없다. |
| `CS0670` · `248` | 다른 Material 패키지는 별도 생성 함수를 쓴다. 패키지 간 역할을 연결하기 전에 해당 인수와 상태 읽기를 비교한다. |

## 호출자가 생략한 값까지 추적하기

[`dui.tsv`](../evidence/android/compose-values/dui.tsv) · [`compatibility.tsv`](../evidence/android/compose-values/compatibility.tsv) · [`legacy-inputs.tsv`](../evidence/android/compose-values/legacy-inputs.tsv)

안정판 15개 아카이브에서 클래스 파일 6860개를 읽었다. 공개 `androidx.compose` 클래스 4805개에서 `@Composable` 표시가 있거나 서술자에 `Composer`가 있거나 반환형이 정확히 `Modifier`인 공개 메서드를 조회했다. 결과 2252개에는 [기존 1018개](../evidence/android/compose/reverse.tsv)가 포함된다. 일반 접근자, 필드, 앱 코드와 다른 의존성은 이 검색 범위 밖이다.

| 추가 JVM 행 | 판독 기준 |
| --- | --- |
| 792 · `composable` | 값을 반환하는 메서드다. 기존 멤버와 연결되는 228개와 연결이 없는 564개를 구분한다. 함수 자체를 반환하면 그 함수의 인수로 화면 값이 나중에 바뀔 수 있다. |
| 23 · `modifier` + 18 · `delegation` | 추가 `Modifier` 경로 중 16개는 `then`, 2개는 `animateEnterExit` 또는 `animateItem`을 재사용한다. 디스패치 수신 객체와 확장 수신 객체를 구분한다. |
| 23 · `suffixed` + 34 · `invoke` | 접미사가 있는 메서드는 날짜 색상과 그림자 높이 등 내부 선언으로 연결된다. 함수 호출 메서드는 바이너리 증거로만 둔다. |
| 344 · `compatibility.tsv` | 기본 인수 처리 157개를 서명 앞부분(146), 인터페이스(8), 값 래퍼(3)로 추적했다. 접근자 31개와 애너테이션 전달용 12개를 구분한다. 사용 중단된 합성 메서드 144개는 바이너리 비교용으로 원문 입력 1212개와 인접한 `HIDDEN` 표시를 남긴다. 호출 가능성은 독립적으로 확인한다. |

연결 856개가 가리키는 파일 224개의 서로 다른 선언 위치 841개에는 오버로드에서 다룬 3개가 포함된다. 새로운 838개 중 원문에 `public`이 있는 것은 689개, `internal`은 124개다. 접근 한정자가 없는 18개와 재정의한 7개는 바깥 타입을 확인한다. 공개 선언도 수신 범위, 버전, 선택적 사용 동의, 사용 중단 및 컴파일러에서의 가용성을 확인한다.

파일, 함수 또는 속성 이름, 인수 개수와 남아 있는 지역 이름을 대조한다. `basis`는 단일 후보(686), 선언부 근처 바이트코드 줄(115), 재정의 후보를 구분한 추상 메서드(39), 인터페이스에서 물려받은 메서드(16)를 기록한다. `firstLines`에는 인라인 코드가 섞일 수 있다. `sameOwnerRows`는 이름 단서다. 호환 항목은 `candidates`로 다른 멤버를 확인한 뒤 입력을 고른다.

| 위치 | 해석 방법 |
| --- | --- |
| 3834 · JVM | 입력 1807개, 확장 수신 객체 79개, 디스패치 수신 객체 18개, 컴포저 위치 812개와 뒤따르는 슬롯 1118개다. 반복 연결도 각 레지스터 위치를 보존한다. |
| 1792 · Kotlin | 기본식이 1338개다. 바깥 `?` 표시 98개 중 기본값이 `null`인 경우는 69개, 다른 기본값은 19개, 기본값이 없는 경우는 10개다. 나머지 5개는 콜백 결과가 널일 수 있다. 생략, 명시적 널, 직접 지정한 값을 나눈다. |
| `typeHead` · `operand` | 구문 단서다. 이 연결에서 `J` 결과 73개는 모두 `Color`이고 `F` 결과 7개는 `Dp` 4개와 `Float` 3개로 나뉜다. 바이너리 이름과 함께 원문과 단위를 남긴다. 기본값 계산에 쓰인 호출은 인수와 환경까지 확인한다. |

## 화면 비교

[State](https://developer.android.com/develop/ui/compose/state) · [Insets](https://developer.android.com/develop/ui/compose/system/insets-ui) · [Lists](https://developer.android.com/develop/ui/compose/lists) · [Pager](https://developer.android.com/develop/ui/compose/layouts/pager) · [Slider](https://developer.android.com/develop/ui/compose/components/slider) · [Animation](https://developer.android.com/develop/ui/compose/animation/value-based) · [Kotlin](https://kotlinlang.org/docs/inline-classes.html) · [BlurredEdgeTreatment](https://developer.android.com/reference/kotlin/androidx/compose/ui/draw/BlurredEdgeTreatment)

각 선언에 첫 비교 사례를 하나씩 연결했다. 개수는 원문 선언 위치 수다. 마지막 사례는 간접 경로를 확인한다. 빌드와 초기 상태를 고정하고 입력 하나를 바꾼 뒤 예상 차이와 유지해야 할 항목을 기록한다.

| 사례 | 선언 | 입력 → 독립 비교 |
| --- | --- | --- |
| CV01 | 5 | 밝은 테마와 어두운 테마에서 위 스위치를 비교한다. 비활성 상태에서는 탭 후 상태와 가능한 동작을 함께 확인한다. |
| CV02 | 52 | 키보드를 열고 닫는다. `safeDrawing`을 시스템 바, 키보드, 화면 잘림 영역의 합집합과 비교한다. 부모가 이미 소비한 여백과 마지막으로 보이는 기준선을 측정한다. |
| CV03 | 39 | 지연 목록 96–98행을 구분한다. 스크롤 후 첫 가시 키 앞에 삽입하고 복원한다. 페이지 오프셋 −0.5, 0, 0.5와 스냅 임계값 0–1, 기본 0.5를 나눠 시험한다. 안정화된 페이지와 오프셋을 기록한다. |
| CV04 | 24 | 656–657행은 0–1 트랙에서 `steps` = 0으로 두고 0 또는 0–1에서 시작한다. 연속·단계 이동, 같은 끝점과 역순 입력을 비교한다. −1은 거부하는 호출에서 따로 확인한다. 손잡이 위치와 전달된 범위를 기록한다. |
| CV05 | 40 | 미선택, 1900년, 2100년 및 바로 바깥 날짜를 비교한다. 00:00과 23:59에서 지역과 시간 형식을 변경한다. 선택 시점을 유지하고 표시 월, 일, 오전·오후를 비교한다. |
| CV06 | 26 | 같은 리소스 ID에서 지역과 밀도를 바꾼다. 형식 적용 문자열, 선택된 이미지, 고유 크기와 벡터 색조를 비교한다. 리소스가 없을 때도 반복하고 실제 실패를 남긴다. |
| CV07 | 74 | 124행에서 빈 필드와 글이 있고 초기에 끝에 커서가 있는 필드를 비교한다. 편집, 복원, 글자 확대 후 커서, 선택 영역, 기준선, 끝 아이콘과 가능한 편집 동작을 대조한다. 보호된 글은 기록하지 않는다. |
| CV08 | 24 | 416행에 색상 구성의 배경색과 일치하지 않는 별도 색을 전달한다. 배경을 유지하고 로컬 콘텐츠 색을 바꿔 상속값과 최종 전경색을 따로 확인한다. |
| CV09 | 47 | 진행 중 목표를 반대로 바꾼다. 시작, 중간, 중단, 안정 프레임과 각 시각, 마지막 목표를 남긴다. 완료 콜백과 그리기를 분리한다. |
| CV10 | 25 | 상자 크기를 제한하고 수식자 순서를 뒤집은 뒤 정렬을 바꾼다. 매 변경 후 자식·레이어 경계, 잘림과 입력 영역을 비교한다. 레이어 제거 후 다음 프레임도 확인한다. |
| CV11 | 22 | 누른 뒤 취소하고 다시 누른 뒤 뗀다. 90행의 상태와 시각 반응, 접근성 초점, 실행 횟수를 비교한다. 취소 후 동작이 계속 활성화되어 있지 않아야 한다. |
| CV12 | 36 | 안정 상태에서 양방향으로 기본 임계값 56 dp 직전, 경계, 직후까지 천천히 끈다. 밀도를 바꿔 반복한다. 속도에 따른 전환은 분리하고 닫힘, 위치와 다음 동작을 비교한다. |
| CV13 | 92 | 짧은 시트와 긴 시트에서 부분 펼침 허용 여부를 바꾼다. 측정 후 도달 가능한 위치, 가림막 범위, 뒤로 닫기와 초점 복원을 확인한다. |
| CV14 | 73 | 766행의 숨은 툴팁에서 표시, 닫기, 다른 기준점과의 경쟁을 비교한다. 449–450행은 진행률 0, 0.5, 1에서 메뉴 버튼 함수를 확인한다. 배경과 아이콘을 따로 기록한다. |
| CV15 | 262 | 선택 상태를 고정하고 활성, 누름, 초점을 하나씩 또는 함께 바꾼다. 지정된 모양, 실제 외곽선, 그림자, 대비, 역할과 입력 영역을 비교한다. 여러 줄 레이블로 반복한다. |
| CV16 | — | 처리 메서드 2076, 2078, 2080행에서 `BlurredEdgeTreatment`와 내부 `Shape`를 대조한다. 다른 색의 이웃을 두고 생략, 사각 경계와 경계 없음을 비교한다. 잘림 안팎을 확인하고 기기 API와 반경을 기록한다. |

모든 사례에서 선언 입력, 앱에서 적용된 값과 시각, [모델 목적지](mobile-model.md), 그린 프레임, 독립 비교 자료를 분리한다. 변환이 빠지면 원래 단위와 출처를 보존한다. 선언이나 스크린샷 하나로 전이를 입증할 수 없다.
