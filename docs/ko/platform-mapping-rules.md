# 플랫폼별 UI 매핑 규칙 설계

[English](../en/platform-mapping-rules.md) | [한국어](../ko/platform-mapping-rules.md)

[연구용 매핑 코드 표와 디스패치 검증](../../experiments/platform-style-rules/README.md)

표의 ID는 제안하는 중립 의미다. 현재 구현 범위와 JSON 필드는 [v1 대응표](source-expression-crosswalk.md)에 있다. 각 플랫폼 칸은 **읽을 선언 → 그릴 연산 / 보존해야 할 차이 또는 손실** 순서다. 테스트 칸은 새로 제안하는 픽스처다.

| ID | HTML / CSS | SwiftUI | Compose | 픽스처 |
|---|---|---|---|---|
| flow.block | div·display:block → 블록 배치 / 마진 상쇄 | VStack → 세로 스택 / 제안 크기·간격 | Column → 세로 측정 / 자식 제약 | 인접 세로 마진 |
| flow.inline | span·텍스트 → 인라인 조각 / 양방향·익명 상자 | Text 조각 → 서식 텍스트 / 뷰 삽입 제한 | AnnotatedString → 단락 / 자리표시자 크기 필요 | 혼합 문자와 인라인 아이콘 |
| layout.axis | flex-direction → 플렉스 / 축소·기준 크기·줄바꿈 | HStack·VStack → 스택 / 배치 우선순위 | Row·Column → 축 배치 / 부모 범위의 weight | 폭 부족과 고유 너비 |
| layout.grid | grid-template-columns → 트랙 / 콘텐츠 기반 크기 | Grid·GridRow → 콘텐츠 기반 열과 병합, LazyVGrid·GridItem → 명시한 지연 트랙 / 크기 입력이 다름 | Grid·gridItem → 행과 열 병합, LazyVerticalGrid → 지연 셀 / 열 병합만 지원 | 좁은 화면의 열 병합(Grid)과 적응형 지연 트랙을 각각 검증 |
| layout.overlay | position·기준 블록 → 위치 지정 / sticky 범위 | ZStack → 겹침 정렬 / 제안 크기 | Box → 자식 정렬 / 제약 | 부모 원점에서 벗어난 겹침 |
| text.run | 문자열·서체·기능 → 글리프 / 대체 폰트 | Text·Font → 시스템 텍스트 / Dynamic Type·opsz | Text·TextStyle → 단락 / sp·대체 폰트·사용자 배율 | 줄바꿈·기준선·글자 외곽 |
| image.fit | img·object-fit → 대체 요소 / 고유 종횡비 | Image·resizable·aspectRatio → 이미지 배치 / 에셋 배율 | Image·contentScale → 이미지 측정 / 고유 크기 | 자동 높이와 자르기 |
| control.edit | input → 기본 필드 / 브라우저 외관·포커스·IME | TextField → 입력 필드 / 환경·키보드 | TextField → Material 필드 / 장식·안쪽 여백 | 빈 값·포커스·입력값 |
| control.action | button → 버튼 / 외관·비활성 상태 | Button → 버튼 스타일 / 역할·환경 | Button → Material 버튼 / 토큰·최소 터치 영역 | 좁은 부모의 비활성 버튼 |
| list.items | ul·li → 목록 / 마커·카운터 | List·ForEach → 행 / 식별자·구분선 | LazyColumn items → 키가 있는 행 / 지연 생성 | 삽입 후 행 식별 |
| scroll.axis | overflow:auto → 스크롤 영역 / 넘침·축별 정책 | ScrollView → 스크롤 뷰 / 인셋·환경 | verticalScroll → 스크롤 컨테이너 / 제약·상태 | 지정 위치의 중첩 클립 |
| navigation.destination | a[href] → 목적지 / 브라우저 히스토리 | NavigationLink → 스택 항목 / 경로 상태 | NavHost·composable → 목적지 / 백 스택 | 목적지 두 개와 뒤로가기 상태 |
| style.winner | 선택자·선언 → cascade / 출처·중요도·레이어·명시도·순서 | 수식어 범위 → 순서 있는 래퍼 / 선택자 순위 없음 | Modifier 체인 → 순서 있는 노드 / 선택자 순위 없음 | 레이어 중요 선언·패딩 순서 반전 |
| style.default | initial → 속성 초깃값, inherit → 부모 계산값(루트는 초깃값), unset → 속성 상속 여부로 선택 / UA 선언은 cascade에 참여 | 환경 키 → 상위 또는 기본값 / 뷰 스타일 | CompositionLocal → 제공값 또는 기본값 / Material 토큰 | div의 display:initial·revert와 형제의 상속 색상 |
| length.resolve | %·em·rem·뷰포트 → 사용 길이 / 기준 상자 | pt 단위 frame·padding → 제안 응답 / 부모와 협상 | dp·sp → 픽셀 / 밀도·텍스트 배율 | 루트 글자 크기와 부모 제약 |
| paint.order | 쌓임 맥락·z-index → 그룹별 그리기 / 중첩 격리 | zIndex → 형제 표시 순서 / 겹침 범위 | zIndex·drawWithContent → 그리기 / 부모 범위 | 중첩 레이어 교차 |

## 규칙을 코드로 관리하는 방법

버전 관리되는 선언형 레코드마다 안정된 ID, 의미 정의, 단위·값 문법, 적용 조건, v1 필드 경로 또는 표현 불가 사유, 플랫폼별 읽기 패턴·그리기 연산·손실 코드, 공식 출처, 픽스처 ID를 둔다. 예를 들어 text.run은 문자열·폰트 참조·언어·방향·허용 폭을 입력으로 요구한다. 폰트가 없으면 해당 범위와 원본 위치에 missing-font를 붙인다. 줄바꿈 결과를 소스에 역으로 쓰지 않는다.

동일한 레코드에서 추출기용 패턴 디스패치, 렌더러용 연산 디스패치, 원본 위치를 포함한 손실 설명을 생성한다. 플랫폼별 복잡한 연산은 버전이 있는 어댑터 함수로 참조한다. 중복 ID, 겹치는 패턴에 우선순위가 없는 경우, 빠진 그리기·손실 분기, 존재하지 않는 픽스처는 검증 오류다. 동적 바인딩은 선언과 예제 상태를 구분한다. 사용자 코드로 그리는 Canvas나 UIKit/View 래퍼는 명시적 매핑이 있을 때만 해석한다.

각 행은 동일한 선언을 가진 플랫폼별 최소 예제와 연결한다. 추출 결과 스냅숏으로 읽기 오류를 먼저 찾고 고정된 모델로 렌더를 검증한다. 검증 전용 Chrome·iOS 시뮬레이터·Android 에뮬레이터에서 버전·뷰포트·픽셀 배율·글자 크기 설정·폰트 파일·언어·상태를 고정한다. 화면 전체와 관심 영역 픽셀 오차, 박스·기준선·줄바꿈을 기록한다. 렌더가 비어 있으면 실패다. 내비게이션과 IME는 상태 전후 화면과 목적지·입력 내용도 확인한다. 행 단위 결과와 실제 앱 화면 통과율은 별도 집계한다.

CSS는 표준 엔진으로 후보 선언을 정렬하고 속성별 상속·기본값을 적용한 뒤 미해결 식을 유지한다. 지원하지 않는 레이어나 조건을 만나면 손실을 기록한다. SwiftUI 환경과 Compose 로컬 값의 범위는 독립적으로 처리한다. 우선 투자처는 부모 제약 아래 자식의 크기 결정과 폰트에 따른 줄바꿈이다. 이미지 고유 비율, 컨트롤 고유 크기, opsz는 같은 선언에서도 결과를 바꾼다. 기존 근거는 [이미지와 레이아웃](../../experiments/home-source-layout), [SwiftUI 글꼴 실측](../../experiments/swift-opsz-followup), [규칙 픽스처](../../experiments/run39-rule-fixtures)에 있다. 이 설계는 v1 JSON을 유지한다.

## 공식 출처

[HTML rendering and controls](https://html.spec.whatwg.org/multipage/rendering.html) · [defaulting keywords](https://www.w3.org/TR/css-cascade-5/#defaulting-keywords) · [CSS cascade and value stages](https://www.w3.org/TR/css-cascade-5/) · [CSS Text](https://www.w3.org/TR/css-text-3/) · [Flexbox](https://www.w3.org/TR/css-flexbox-1/) · [Grid](https://www.w3.org/TR/css-grid-2/) · [painting order](https://www.w3.org/TR/CSS22/zindex.html)

[Grid / GridRow](https://developer.apple.com/documentation/swiftui/grid) · [GridItem](https://developer.apple.com/documentation/swiftui/griditem) · [SwiftUI layout](https://developer.apple.com/documentation/swiftui/laying-out-a-simple-view) · [environment](https://developer.apple.com/documentation/swiftui/environmentvalues) · [text](https://developer.apple.com/documentation/swiftui/text) · [controls](https://developer.apple.com/documentation/swiftui/controls-and-indicators) · [lists](https://developer.apple.com/documentation/swiftui/lists) · [navigation](https://developer.apple.com/documentation/swiftui/navigation) · [zIndex](https://developer.apple.com/documentation/swiftui/view/zindex(_:))

[grid item spans](https://developer.android.com/develop/ui/compose/layouts/adaptive/grid/item-properties) · [Compose constraints and modifiers](https://developer.android.com/develop/ui/compose/layouts/constraints-modifiers) · [CompositionLocal](https://developer.android.com/develop/ui/compose/compositionlocal) · [fonts](https://developer.android.com/develop/ui/compose/text/fonts) · [Material controls](https://developer.android.com/develop/ui/compose/components) · [lists and grids](https://developer.android.com/develop/ui/compose/lists) · [navigation](https://developer.android.com/develop/ui/compose/navigation) · [drawing](https://developer.android.com/develop/ui/compose/graphics/draw/modifiers)

### 한 플랫폼에서 정보를 잃는 규칙의 예

`layout.axis`에서 추출기는 HStack의 가로축과 자식 순서를 읽는다. iOS 어댑터는 명시한 간격을 포인트 단위로 보존할 수 있다. 웹 flex 행은 축소와 기준 크기 규칙도 필요하고, SwiftUI에서 생략한 간격은 인접한 뷰에 따라 달라질 수 있다. 이때 웹 어댑터는 축과 순서를 보존하고 간격 미확정 진단을 원본 HStack에 연결한다. 가변 너비 레이블과 고정 너비 아이콘을 둔 픽스처에서 먼저 순서를 확인한 뒤 레이블 줄 수와 아이콘 위치를 비교하면 매핑 오류와 텍스트 측정 오류를 구별할 수 있다.
