[English](../en/ios-visual-index.md) | [简体中文](../zh-CN/ios-visual-index.md) | 한국어

# iOS · 색인 항목에서 실제 화면 찾기

[iOS UI](ios-ui.md) · [Apple 표본](ios-apple.md) · [입력 키](../evidence/ios/navigation/inputs.tsv) · [구역](../evidence/ios/navigation/sections.tsv) · [색인 판본](../evidence/ios/navigation/indexes.tsv) · [연관 경로](../evidence/ios/navigation/related.tsv) · [상위 문서 대조](ios-owner-evidence.md) · [시나리오 29개](ios-member-scenarios.md)

**경로를 세기 전에 컨트롤을 찾는다.** [`toggleStyle(_:)`](https://developer.apple.com/documentation/swiftui/view/togglestyle%28_:%29)는 컨트롤, 뷰 기본과 스타일에 반복된다. 같은 경로를 한 번만 추적한다. 스타일만 바꾸고 다음에는 값만 바꾼다. [역할, 외형과 동작](ios-controls.md)을 확인한다. 반대로 [오류 경고창](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:%29)에서 연결하는 [다른 오버로드](ios-versioned-controls.md)는 탐색 색인에 없다. 선택된 심볼을 보존한다.

## 수치 해석

2026-12-29에 Apple 탐색 색인과 [`9a2f7fc37`](https://github.com/de-novo/dui/tree/9a2f7fc373d70b9c2b3950726f8190d3201a0b60)의 문서를 대조했다. 가이드, 예제, 타입과 멤버를 포함해 소속 모듈의 경로를 센다. 같은 경로가 Swift와 Objective-C에서 다르게 표시될 수 있다. 다른 경로가 하나의 가져온 심볼을 나타낼 수도 있다. 표는 경로 수다. iOS 적용 여부나 제품 지원을 확정할 수 없다.

| 모듈 · Apple | Swift만 | Objective-C만 | 둘 다 | 고유 | 기존 응답 | 기존 응답 없음 |
| --- | --- | --- | --- | --- | --- | --- |
| [SwiftUI](../evidence/ios/navigation/swiftui.tsv) · [S](https://developer.apple.com/tutorials/data/index/swiftui) | 7,226 | 0 | 0 | 7,226 | 1,866 | 5,360 |
| [UIKit](../evidence/ios/navigation/uikit.tsv) · [U](https://developer.apple.com/tutorials/data/index/uikit) | 2,130 | 1,366 | 9,319 | 12,815 | 2,441 | 10,374 |
| [QuartzCore](../evidence/ios/navigation/quartzcore.tsv) · [Q](https://developer.apple.com/tutorials/data/index/quartzcore) | 43 | 24 | 631 | 698 | 181 | 517 |
| 합계 | 9,399 | 1,390 | 9,950 | 20,739 | 4,488 | 16,251 |

색인 위치 40,795개를 중복 제거하면 21,005경로다. 추가 266개는 루트 3개와 모듈 외부 링크 263개다. 20,739개 중 4,158경로는 소속 언어 색인 안에서 반복되고 2,669경로는 전체 판본에서 여러 구역에 있다. 두 집합은 겹친다. 구역별 수를 합산하면 안 된다. 1,146경로는 한 곳 이상에 사용 중단 표기가 있다. 언어와 플랫폼을 확인한 후 변경을 판단한다.

해당 모듈의 기존 응답 4,488개 중 4,169개는 iOS 도입 버전이 있고 155개는 버전 없이 iOS가 표시되며 164개는 iOS 항목이 없다. 나머지 16,251경로에는 각 수준에 맞는 근거가 필요하다. 한 구역에서 컨트롤, 도구나 다른 플랫폼이 나올 수 있다. 도달 가능한 화면부터 시작한다.

## 양방향 대조

| 출발점 | 결과와 다음 확인 |
| --- | --- |
| [2,530](https://github.com/de-novo/dui/blob/9a2f7fc373d70b9c2b3950726f8190d3201a0b60/docs/evidence/ios/apple/availability.tsv) → [`inputs`](../evidence/ios/navigation/inputs.tsv) | 2,426개 키에 모듈 내 기본 주제가 있다. 2개는 색인의 외부 링크로 연결되고 50개는 다른 출처에만 기본 주제가 있다. 모든 대체 선언의 식별자를 보존한다. 나머지 52개에는 미해결 속도 필드 2개를 포함한 [별도 근거](ios-input-relationships.md)가 있다. |
| [1,988](../evidence/ios/apple/members.tsv) → [108](ios-versioned-controls.md) | 기존 표본의 기본 위치 1,657개는 모두 색인 경로로 이어진다. 색인에 없는 표본 주제 325개는 모두 대체 형식이다. 최근 주제 108개 중 19개가 여기에 포함된다. 제외 전에 기본 링크를 따라 선언 그룹을 확인한다. |
| 4,976 → 21,479 | 기존 응답 표에서 모듈 경로 4,488개와 외부 링크 14개가 색인과 일치한다. SwiftUI 대체 형식 386개와 모듈 밖 기존 주제 88개도 보존한다. 합집합은 21,005개에 없던 474개만 더한다. [호스트 근거](../evidence/ios/entry/apple.tsv)의 HTML 참조 3개는 별도다. |

## 첫 시각 검증 선택

[구역 루트](../evidence/ios/navigation/sections.tsv) 132개를 시작 확인 23개에 연결한다. 이는 조사 순서 제안이다. 실제 멤버와 상속 또는 전달된 값, 현재 뷰와 처음 영향을 받은 프레임을 확인한다. 같은 데이터로 밝고 어두운 테마, 기본과 확대 글자를 반복한다. 초기 상태, 단일 동작, 첫 변화, 중단과 새 초기화를 남긴다.

### 첫 프레임과 이동

| `probe` | 초기 상태를 고정하고 비교 |
| --- | --- |
| `entry` | 새 시작과 장면 복원을 대조한다. 창, 최상위 컨트롤러, 활성 탭과 첫 포커스 항목을 확인한다. |
| `identity` | 겉모양이 같은 형제의 식별자를 바꾼다. 상태, 레이블과 입력 대상을 유지한 요소를 확인한다. |
| `present` | 열고 일부 닫은 뒤 취소하고 돌아온다. 표시 주체, 겹침 순서, 배경 접근 차단과 포커스 복원을 확인한다. |
| `bridge` | 부모를 유지하고 호스팅 콘텐츠를 바꾼다. 자식 식별자, 제안 크기, 인셋 조정과 이벤트 수신자를 비교한다. |
| `change` | 바인딩 값 하나를 바꾸고 장면을 복원한다. 첫 레이블, 동작 또는 순서 변화를 추적한다. UI에 영향이 없는 저장은 제외한다. |
| `environment` | 하위 트리의 외형을 덮어쓴 뒤 제거한다. 상속 색조, 대비, 텍스트와 영향 없는 형제를 비교한다. |

### 컨트롤과 동작

| `probe` | 초기 상태를 고정하고 비교 |
| --- | --- |
| `control` | 탭, 직접 값 지정과 비활성 탭을 비교한다. 체크, 선택, 누름, 활성과 이벤트 수를 구분한다. |
| `collection` | 선택 앞에 행을 삽입하고 화면 밖으로 스크롤했다 돌아온다. 항목 식별자, 재사용 콘텐츠, 오프셋과 포커스를 비교한다. |
| `command` | 동작을 더보기로 옮긴 뒤 비활성화한다. 단축키, 표시된 메뉴 상태와 실행 여부를 비교한다. |
| `gesture` | 안에서 누르고 경계를 넘어 취소한다. 입력 종류와 좌표계를 고정한다. 인식, 스크롤 경합과 최종 변환을 확인한다. |
| `transfer` | 일치하는 항목과 유효하지 않은 항목을 차례로 제공한다. 미리보기, 수락, 행 이동과 취소를 구분한다. |
| `access` | 자식 병합과 숨김을 따로 적용한다. 화면 읽기 도구로 읽은 레이블, 값, 동작, 순서와 시각 경계를 비교한다. |
| `focus` | 시트나 키보드가 보일 때 포커스 필드를 없앤다. 다음 응답자, 포커스 표시와 접근성 커서를 각각 추적한다. |

### 배치와 픽셀

| `probe` | 초기 상태를 고정하고 비교 |
| --- | --- |
| `geometry` | 형제에 제약을 주고 우선순위를 바꾸고 회전한다. 제안 및 할당 사각형, 안전 영역과 최종 대상을 확인한다. |
| `text` | 혼합 문자와 조합 중인 글자로 줄바꿈 경계를 넘는다. 대체 글꼴, 기준선, 선택, 커서, 잘림과 스크롤을 비교한다. |
| `paint` | 모서리, 마스크나 레이어 하나를 바꾼다. 투명 콘텐츠의 피복, 선, 합성 순서, 잘림과 입력 영역을 비교한다. |
| `motion` | 전환을 중단하고 반전한다. 같은 시점의 목표값, 실제 표시와 다음 입력 결과를 기록한다. |
| `resource` | 프레임을 고정하고 자원을 정상, 지연, 누락으로 바꾼다. 대체 이미지, 배율과 고유 크기를 확인한다. |
| `surface` | 콘텐츠 사각형, 독립 픽셀과 가림을 비교한다. 원본 콘텐츠가 없으면 해당 레이어의 공백을 명시한다. |

### 분석 범위 확인

| `probe` | 초기 상태를 고정하고 비교 |
| --- | --- |
| `handoff` | 화면 전환이 보일 때만 추적한다. 앱 프레임, 외부 소유자, 취소와 복귀를 기록한다. 시스템 뷰를 표시하지 못하는 호스트에서는 중간 화면이 미관측이다. |
| `platform` | iOS 배포 조건과 실제 대상을 먼저 확인한다. 이 대상에 영향을 주는 공유 선언만 추적한다. |
| `legacy` | 실제 프로젝트의 정확한 사용 중단 심볼과 대체 항목을 찾는다. 해당 빌드가 택한 경로만 비교한다. |
| `context` | 예제, 글이나 도구에서 실행 심볼까지 추적한다. 작성 도구와 관련 없는 서비스는 시각 작업에서 제외한다. |

## 조회 재현

[판본 표](../evidence/ios/navigation/indexes.tsv)의 응답 URL과 SHA-256을 사용한다. 각 인터페이스 언어에서 문서 순서대로 부모를 자식보다 먼저 방문한다. `groupMarker`는 건너뛴다. 남은 항목에 1부터 번호를 붙인다. `/documentation/` 접두사만 제거한다. 선택자 구두점, 오버로드 접미사와 튜토리얼 경로를 유지한다. 이 판본은 대소문자 변환이 필요 없다.

| 열 | 뜻 |
| --- | --- |
| `positions` · `sections` | 대문자는 Swift, 소문자는 Objective-C다. SwiftUI의 Objective-C 트리는 비어 있다. 접미사 `d`와 `x`는 해당 위치의 사용 중단 및 외부 표기다. `S2108`, `S3254`와 `S4775`는 같은 토글 스타일 경로다. 구역은 모듈 루트 바로 아래 자식이다. `outside`는 모듈 집합 밖으로 가는 최상위 링크다. |
| `swift` · `occ` · `via` | 모듈 경로는 소속 모듈의 종류만 읽는다. 외부 등장 위치도 위치 목록에 남긴다. 기타 링크는 참조한 색인을 쓴다. `via`는 선언 그룹을 유지한다. `-`는 해당 필드 값 없음이다. |
| `prior` | [O](../evidence/ios/apple/owners.tsv) · [N](../evidence/ios/apple/nested.tsv) · [G](../evidence/ios/apple/guides.tsv) · [Y](../evidence/ios/apple/symbols.tsv) · [M](../evidence/ios/apple/members.tsv) · [C](../evidence/ios/apple/cases.tsv) · [V](../evidence/ios/apple/values.tsv) · [I](../evidence/ios/apple/indirect.tsv) · [H](../evidence/ios/entry/apple.tsv) · [R](../evidence/ios/relationships/topics.tsv) · [D](../evidence/ios/versions/topics.tsv) |
| `iOSEntry` | 기존 주제 응답에서 도입 버전을 읽는다. `listed`는 버전 없음, `no-entry`는 iOS 행 없음이다. 색인이나 읽는 장치의 운영체제로 지원 또는 부재를 추론하지 않는다. |

앱은 실행하지 않았다. [호스트](ios-host.md), [독립 기준](ios-projects.md), [변환](mobile-model.md)과 각 렌더러를 구분한다. 이 수치로 지원 판정을 바꾸지 않는다.
