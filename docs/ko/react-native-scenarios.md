[English](../en/react-native-scenarios.md) | [简体中文](../zh-CN/react-native-scenarios.md) | 한국어

# React Native 화면 시나리오

[UI 지도](react-native-ui.md) · [컴포넌트 찾기](react-native-views.md#cases) · [첫 화면](react-native-screen.md) · [근거 기준](react-native-ui.md#layers)

첫 실화면 대조에는 [RNTester 스위치](react-native-switch.md#ownership)를 쓴다. 각 OS에서 같은 화면과 데이터를 유지한다. 한 번에 하나씩 바꾸고 매번 시작 상태로 돌아간다. 서비스가 없거나 결과가 오래됐거나 시간이 초과되면 마지막으로 확인한 단계에서 판정을 멈춘다.

1. [빌드를 식별](react-native-builds.md#join)하고 [화면 탐색을 확인](react-native-screen.md#probe)한다. [RN104](react-native-screen-cases.md#series)에서 두 초기값을 확인한다.
2. [한 조작부를 누르고](react-native-screen-cases.md#rn105) 두 라벨과 값을 확인한다. [거부 사례](react-native-screen-cases.md#rn106)는 따로 본다.
3. [테마](react-native-screen-cases.md#rn110)와 [글자 크기](react-native-screen-cases.md#rn111)를 각각 비교한다. [실패](react-native-screen-cases.md#rn113)와 [독립 회귀 검사](react-native-screen-cases.md#rn114)를 포함한다.

<a id="topics"></a>

## 주제로 사례 찾기

아래 170개 링크는 [RN 0.89.1 기준](react-native-entry.md#inputs)의 원래 사례로 이어진다. 마지막 열은 먼저 비교할 항목이다. 기존 측정은 각 자료가 다룬 범위에서만 유효하다. [#2241](https://github.com/de-novo/dui/issues/2241)의 앱 전체 경로 검증은 `unverified`다.

| 범위 | 주제 |
| --- | --- |
| RN01–RN10 | [입력·덮어쓰기·터치 판정](#public) |
| RN11–RN22 | [조작·목록·이벤트 전달값](#events) |
| RN23–RN30 | [변환·그리기·크기](#paint) |
| RN31–RN48 | [뷰 구조·스크롤·배치](#layout) |
| RN49–RN54 | [빌드 식별과 호스트 한계](#host) |
| RN55–RN67 | [테마·창·글자·접근성](#environment) |
| RN68–RN85 | [제스처·애니메이션·시스템 화면](#gestures) |
| RN86–RN103 | [공식 예제와 기준 이미지](#references) |
| RN104–RN114 | [첫 앱 화면과 회귀 검사](#first) |
| RN115–RN120 | [공통 모델과 정보 손실](#model) |
| RN121–RN139 | [시작 화면·메뉴·탭·중첩 루트](#app) |
| RN140–RN146 | [호스트 뷰 설정](#config) |
| RN147–RN153 | [Android 뷰 갱신](#android) |
| RN154–RN162 | [iOS 뷰 갱신과 재사용](#ios) |
| RN163–RN170 | [Fabric 기본값과 초기화](#fabric) |

<a id="public"></a>

## 입력·덮어쓰기·터치 판정

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN01](react-native-entry.md#button) | 버튼 제목·색·비활성 상태 | 라벨, 색이 적용된 층, 전달된 누르기 |
| [RN02](react-native-prop-cases.md#press) | 동작 하나와 선언 두 곳 | 처리기가 받은 이벤트 유형 |
| [RN03](react-native-prop-cases.md#progress) | 진행과 표시 여부 | 진행 모드와 보이는 트랙 |
| [RN04](react-native-prop-cases.md#presence) | 생략, 빈 값과 명시 값 | 데이터 생략, null, 빈 목록 표시 |
| [RN05](react-native-prop-cases.md#image) | 자식과 참조 | 허용한 자식과 마운트 대상 |
| [RN06](react-native-style-cases.md#order) | 한 값을 추가하고 덮어쓴 뒤 제거 | 값 삭제 후 최종 불투명도 |
| [RN07](react-native-style-cases.md#touch) | 부모와 자식 터치 대상 | 두 지점에서 터치를 받는 대상 |
| [RN08](react-native-style-cases.md#selection) | 선택과 포인터 올리기 | 선택 범위와 커서 |
| [RN09](react-native-style-cases.md#values) | 표기가 비슷해도 결과가 달라지는 값 | 통과한 값, 유형, 단위 |
| [RN10](react-native-style-cases.md#rtl) | 논리 방향과 물리 방향 | 해석된 좌우 여백 |

[주제 목록](#topics)

<a id="events"></a>

## 조작·목록·이벤트 전달값

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN11](react-native-value-cases.md#modal) | 시트 열기와 닫기 | 창의 유지 기간과 닫기 요청 |
| [RN12](react-native-value-cases.md#press) | 길게 누르고 이동한 뒤 놓기 | 이동 전후 이벤트 순서 |
| [RN13](react-native-value-cases.md#list) | 행 삽입 후 끝으로 이동 | 삽입 뒤에도 유지되는 행 식별자 |
| [RN14](react-native-value-cases.md#sticky) | 헤더 고정과 당겨서 새로고침 | 처음 잘린 행과 새로고침 상태 |
| [RN15](react-native-value-cases.md#keyboard) | 입력과 제출 | 포커스와 제출된 텍스트 |
| [RN16](react-native-value-cases.md#spin) | 진행 표시기 중지와 재시작 | 동작 중지 후 남은 공간 |
| [RN17](react-native-event-cases.md#switch) | 스위치 전환, 수락, 거부와 복원 | 콜백 순서와 확정값 |
| [RN18](react-native-event-cases.md#edit) | 편집, 선택과 늦은 응답 | 선택 양끝과 이벤트 횟수 |
| [RN19](react-native-event-cases.md#layout) | 레이블 너비와 글자 크기 변경 | 측정한 상자와 각 줄의 끝 |
| [RN20](react-native-event-cases.md#range) | 범위 읽기와 접근성 동작 호출 | 읽어 준 값과 실행한 동작 |
| [RN21](react-native-event-cases.md#window) | 스크롤해서 행 하나 보이기 | 행과 뷰포트 각각의 노출 비율 |
| [RN22](react-native-event-cases.md#pointer) | 스크롤한 자식 위에서 두 접점 이동 | 접점 식별과 좌표계 |

[주제 목록](#topics)

<a id="paint"></a>

## 변환·그리기·크기

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN23](react-native-transform-cases.md#order) | 연산 두 개의 순서 뒤집기 | 순서별 표식 위치 |
| [RN24](react-native-transform-cases.md#matrix) | 행렬 형태 바꾸기 | 평행 이동과 거부된 행렬 형태 |
| [RN25](react-native-transform-cases.md#axes) | 단위, 원점과 거부 조건 함께 보기 | 회전 중심과 길이 기준 |
| [RN26](react-native-paint-cases.md#color) | 픽셀을 비교하기 전 색 해석 | 두 배경 각각의 합성 픽셀 |
| [RN27](react-native-paint-cases.md#shadow) | 네 가지 그림자 경로 비교 | 외곽선, 흐림, 잘림 범위 |
| [RN28](react-native-paint-cases.md#filters) | 연속 필터 적용과 제거 | 필터 순서와 자식이 벗어난 영역 |
| [RN29](react-native-paint-cases.md#layers) | 그라데이션 레이어 조합 | 보이는 색상 지점과 레이어 순서 |
| [RN30](react-native-paint-cases.md#type) | 종횡비 해석과 글꼴 변경 | 계산한 높이와 글리프 치수 |

[주제 목록](#topics)

<a id="layout"></a>

## 뷰 구조·스크롤·배치

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN31](react-native-view-cases.md#view) | 라벨을 감싼 상자 수 | 소스 노드, 마운트된 뷰, 배치 상자 |
| [RN32](react-native-view-cases.md#text) | 문장 안의 링크 단어 | 문장 내 범위와 탭 대상 |
| [RN33](react-native-view-cases.md#touch) | 같은 자식을 네 방식으로 누르기 | 누름 효과가 그려진 층과 자식 소유자 |
| [RN34](react-native-view-cases.md#drawer) | 탐색 서랍 열기 | 서랍 위치와 활성 탐색 영역 |
| [RN35](react-native-window-cases.md#keyboard) | 마지막 입력란이 보이도록 하기 | 키보드 위쪽과 입력란 아래쪽의 상대 위치 |
| [RN36](react-native-window-cases.md#inset) | 입력 보조 뷰 연결과 회전 | 보조 뷰 식별자와 안전 여백 |
| [RN37](react-native-window-cases.md#bar) | 두 화면이 공유하는 상태 표시줄 | 적용된 창 효과와 복원 여부 |
| [RN38](react-native-window-cases.md#scroll) | 새로고침, 이동, 확대 | 이동량, 확대율, 새로고침 상태 |
| [RN39](react-native-collection-cases.md#section) | 빈 섹션에도 있는 위치 | 머리말·행·꼬리말 위치 번호 |
| [RN40](react-native-collection-cases.md#rules) | 퍼센트의 기준 너비 | 기준 상자와 계산된 폭 |
| [RN41](react-native-collection-cases.md#virtual) | 숨긴 항목이 남기는 공간 | 유지된 영역과 자식 표시 여부 |
| [RN42](react-native-collection-cases.md#collection) | 남은 행과 열의 크기 추정 | 예상 크기와 측정한 셀의 차이 |
| [RN43](react-native-collection-cases.md#image) | 리소스 선택과 캡션 유지 | 리소스 해시, 잘림, 겹친 라벨 |
| [RN44](react-native-layout-evidence.md#pixels) | 여백 하나와 두 가지 독립 검사 | 상자 좌표와 독립 기준 픽셀 |
| [RN45](react-native-layout-cases.md#ratio) | 비율이 있는 항목 늘리기 | 비율 삭제로 인한 크기 변화 |
| [RN46](react-native-layout-cases.md#absolute) | 안쪽 여백이 있는 블록의 퍼센트 | 절대 위치와 안쪽 여백 기준 |
| [RN47](react-native-layout-cases.md#reverse) | 역방향 축에서 자식 하나 이동 | 움직인 자식과 그대로인 형제 |
| [RN48](react-native-layout-cases.md#minimum) | 어떤 항목이 먼저 줄어들기를 멈추는가 | 최소 폭과 재분배된 공간 |

[주제 목록](#topics)

<a id="host"></a>

## 빌드 식별과 호스트 한계

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN49](react-native-builds.md#join) | 빌드의 소스 맵 교체 | 빌드와 소스 맵의 출처 일치 |
| [RN50](react-native-host-cases.md#rn50) | 탐색, 기록과 상태 식별 | 경로·인스턴스·기록한 상태의 식별자 |
| [RN51](react-native-host-cases.md#rn51) | 기하와 글자 배율 | 측정한 경계와 글꼴 환경 |
| [RN52](react-native-host-cases.md#rn52) | 제어된 변경과 복귀 | 전달된 변경과 복원된 조작부 |
| [RN53](react-native-host-cases.md#rn53) | 플랫폼과 리소스 대조 | 누락 리소스와 플랫폼 기본 크기 |
| [RN54](react-native-host-cases.md#rn54) | 스크롤, 시간과 오래된 결과 | 항목 키와 결과의 리비전 |

[주제 목록](#topics)

<a id="environment"></a>

## 테마·창·글자·접근성

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN55](react-native-appearance.md#scheme) | 테마 재정의와 초기화 | 재정의 해제 후 시스템 외관 |
| [RN56](react-native-appearance.md#color) | 이름 있는 색, 조회 실패와 투명 | 색상 이름 해석과 최종 알파 |
| [RN57](react-native-appearance.md#rn57) | 같은 테마에서 고대비 변경 | 밝기를 고정했을 때 대비별 색상 |
| [RN58](react-native-appearance.md#resume) | 전경, 초점과 오래된 상태 | 전경 전환과 포커스 이벤트 순서 |
| [RN59](react-native-metrics.md#window) | 어느 창이 변했는가 | 창·화면·루트 각각의 크기 |
| [RN60](react-native-metrics.md#rn60) | 실제 화면의 높이 경계 | 경계값 양쪽의 배치 |
| [RN61](react-native-metrics.md#scale) | 소수 크기와 밀도 | 반올림한 물리 경계와 밀도 |
| [RN62](react-native-metrics.md#rn62) | 글자 배율, 상속과 상한 | 유효 상한과 상속한 배율 |
| [RN63](react-native-metrics.md#direction) | 쓰기 방향과 시스템 가장자리 | 논리 변과 시스템 여백 |
| [RN64](react-native-accessibility.md#rn64) | 조회, 구독과 변경 | 최초 조회와 후속 이벤트 |
| [RN65](react-native-accessibility.md#rn65) | 두 레이블이 달라지는 경우 | 구독 전후 라벨 |
| [RN66](react-native-accessibility.md#rn66) | 초점과 알림 읽기 | 마운트된 포커스 대상과 낭독 결과 |
| [RN67](react-native-accessibility.md#rn67) | 사라지는 동작 | 요청 시간과 실제 동작 가능 시간 |

[주제 목록](#topics)

<a id="gestures"></a>

## 제스처·애니메이션·시스템 화면

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN68](react-native-gesture.md#rn68) | 누름, 유지와 해제 | 누르기 콜백 순서와 시점 |
| [RN69](react-native-gesture.md#rn69) | 최초 터치와 유지 영역의 경계 | 처음 누른 지점, 취소, 재진입 |
| [RN70](react-native-gesture.md#rn70) | 드래그 소유권 상실 | 마지막 입력 소유자와 최종 이동량 |
| [RN71](react-native-gesture.md#rn71) | 열린 키보드의 크기 변경 | 키보드 경계와 마지막 입력란 노출 |
| [RN72](react-native-gesture.md#rn72) | 뒤로 가기, 모달과 소유자의 거부 | 뒤로 가기 처리기와 남은 화면 |
| [RN73](react-native-motion.md#rn73) | 실제 구동 경로 결정 | 실제 구동 경로와 처음 바뀐 프레임 |
| [RN74](react-native-motion.md#rn74) | 직접 예제가 있는 속성 | 통과한 스타일 키와 확인 가능한 예제 |
| [RN75](react-native-motion.md#rn75) | 값 변경과 교체 | 값 식별자와 교체된 상태 |
| [RN76](react-native-motion.md#rn76) | 시간, 속도와 안정화 | 시점별 위치와 최종 콜백 |
| [RN77](react-native-motion.md#rn77) | 범위와 완화 함수 경계 | 경계값과 범위 밖 보간 결과 |
| [RN78](react-native-motion.md#rn78) | 이벤트와 조합 | 이벤트 대상과 합성된 움직임 |
| [RN79](react-native-motion.md#rn79) | 마지막 프레임보다 빠른 배치 완료 알림 | 완료 신호와 최종 표시 프레임 |
| [RN80](react-native-system.md#rn80) | 알림창 버튼 순서와 닫기 | 표시된 버튼 순서와 취소 경로 |
| [RN81](react-native-system.md#rn81) | 프롬프트 안에서 입력 | 입력 모드와 전달된 값 |
| [RN82](react-native-system.md#rn82) | 기준 뷰가 있는 시트와 비활성 선택지 | 기준점, 비활성 위치, 선택 항목 |
| [RN83](react-native-system.md#rn83) | 공유 시트와 완료 | 표시된 공유 화면과 완료 결과 |
| [RN84](react-native-system.md#rn84) | 안내창, 권한 요청과 소유 UI | 앱 안내와 시스템 응답 |
| [RN85](react-native-system.md#rn85) | 잠시 나타나는 텍스트 | 메시지 위치와 사라지는 시점 |

[주제 목록](#topics)

<a id="references"></a>

## 공식 예제와 기준 이미지

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN86](react-native-catalog-cases.md#rn86) | 같은 모듈인지 확인 | 탭·모듈 키·선택한 예제 |
| [RN87](react-native-catalog-cases.md#rn87) | 직접 URL이 없는 항목 | 앱 메뉴에서 도달 가능한 경로 |
| [RN88](react-native-catalog-cases.md#rn88) | 숨김 행과 플랫폼 제한 | 숨긴 항목과 플랫폼 전용 항목 |
| [RN89](react-native-catalog-cases.md#rn89) | 모듈이 있어도 예제는 조건부인 경우 | 유효 기능 설정에서의 노출 여부 |
| [RN90](react-native-catalog-cases.md#rn90) | 이전 화면으로 복귀 | 유지된 모듈과 선택 경로 |
| [RN91](react-native-visual-tests.md#rn91) | 검사 목록에서 빠진 사례 찾기 | 모음 목록과 개별 흐름 파일 |
| [RN92](react-native-visual-tests.md#rn92) | 중간 컴포넌트를 거쳐 대상 추적 | 선택자와 실제 네이티브 대상 |
| [RN93](react-native-visual-tests.md#rn93) | 고정 헤더 스크롤과 반전 | 고정된 변과 현재 스크롤 위치 |
| [RN94](react-native-visual-tests.md#rn94) | 누르는 중과 손을 뗀 뒤의 결과 | 손을 뗀 시점과 캡처 시점의 차이 |
| [RN95](react-native-visual-tests.md#rn95) | 캡처 경계와 허용 오차 점검 | 원본 프레임·잘라낸 영역·허용 오차 |
| [RN96](react-native-visual-tests.md#rn96) | 기능 검사 기준 이미지 분리 | 각 기준 자료의 용도와 출처 |
| [RN97](react-native-reference-text.md#rn97) | 보이는 변화 측정 | 줄 너비와 주변 빈 공간 |
| [RN98](react-native-reference-text.md#rn98) | 네이티브 판정 확인 | 네이티브 경로가 선택한 폭 모드 |
| [RN99](react-native-reference-text.md#rn99) | 공통 모델 경로 추적 | 변환된 폭과 측정한 배치 |
| [RN100](react-native-reference-images.md#rn100) | 미리 받기와 흐림 결과 분리 | 미리 받기·로드·흐림 완료 순서 |
| [RN101](react-native-reference-images.md#rn101) | 투명 원본과 불투명 합성 결과 | 원본 알파와 최종 배경 |
| [RN102](react-native-reference-images.md#rn102) | 로드 후에도 색 차이가 사라지는 경우 | 원본 색과 합성 픽셀 |
| [RN103](react-native-reference-images.md#rn103) | 데이터 부재와 뒤늦은 완료 | 현재 요청과 뒤늦게 표시된 프레임의 소유자 |

[주제 목록](#topics)

<a id="first"></a>

## 첫 앱 화면과 회귀 검사

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN104](react-native-screen-cases.md#series) | 인스턴스 확정 | 정확한 경로와 두 스위치 식별자 |
| [RN105](react-native-screen-cases.md#rn105) | 네 가지 조합 추적 | 양쪽 값과 각각의 인접 라벨 |
| [RN106](react-native-screen-cases.md#rn106) | 변경 거절 | 잠깐 움직인 상태와 제어값 복귀 |
| [RN107](react-native-screen-cases.md#rn107) | 비활성 조작부 | 터치와 접근성 동작을 시도한 결과 |
| [RN108](react-native-screen-cases.md#rn108) | 형제 간 공유 상태 | 실제로 함께 바뀌는 형제 항목 |
| [RN109](react-native-screen-cases.md#rn109) | 트랙·손잡이·주변 픽셀 | 손잡이·트랙·배경 각각의 색 |
| [RN110](react-native-screen-cases.md#rn110) | 화면 유지 중 테마 변경 | 테마 변경과 복원 뒤 상태 유지 여부 |
| [RN111](react-native-screen-cases.md#rn111) | 글자 크기 확대 | 글자 확대, 잘림, 누를 수 있는 범위 |
| [RN112](react-native-screen-cases.md#rn112) | 창 경계와 주변 조작부 | 창 높이와 주변 조작부 |
| [RN113](react-native-screen-cases.md#rn113) | 서비스 부재와 오래된 결과 | 마지막 유효 결과와 빠진 호스트 기능 |
| [RN114](react-native-screen-cases.md#rn114) | 판정과 회귀 검사 | 플랫폼별 관측과 뷰어 차이 |

[주제 목록](#topics)

<a id="model"></a>

## 공통 모델과 정보 손실

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN115](react-native-model-cases.md#rn115) | 둥근 이미지 바깥쪽 채움 | 이미지 모서리 바깥 색 |
| [RN116](react-native-model-cases.md#rn116) | 착색과 이미지 맞춤·반복 | 착색·투명 영역·반복 경계 |
| [RN117](react-native-model-cases.md#rn117) | 문단 여백과 기준선 | 글꼴 여백과 기준선 이동 |
| [RN118](react-native-model-cases.md#rn118) | 높이와 광원의 결합 | 그림자 범위와 형제 쌓임 순서 |
| [RN119](react-native-model-cases.md#rn119) | 복합 글자 장식과 굵기 | 두 장식과 실제 선택한 글꼴 굵기 |
| [RN120](react-native-model-cases.md#rn120) | 단계별 손실 보존 | 스위치 경로에서 처음 빠진 사실 |

[주제 목록](#topics)

<a id="app"></a>

## 시작 화면·메뉴·탭·중첩 루트

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN121](react-native-starter.md#rn121) | 너비 경계 확인 | 창 폭과 카드 최대 폭 |
| [RN122](react-native-starter.md#rn122) | 테마에 따라 이미지 전환 | 선택한 이미지와 자산 식별자 |
| [RN123](react-native-starter.md#rn123) | 중첩 스크롤과 큰 글자 | 스크롤 소유자와 마지막 항목 도달 여부 |
| [RN124](react-native-starter.md#rn124) | 누르기·취소·동작 격리 | 누름 효과와 선택된 목적지 |
| [RN125](react-native-popup.md#rn125) | 첫 항목과 마지막 항목 | 메뉴 위치 번호·강조·콜백 |
| [RN126](react-native-popup.md#rn126) | 취소와 위치 변경 | 유지된 선택과 바뀐 기준점 위치 |
| [RN127](react-native-popup.md#rn127) | 분리된 기준점과 목록 변경 | 기준점 수명과 현재 항목 식별자 |
| [RN128](react-native-popup.md#rn128) | Android 외 가져오기와 호스트 부재 | 대체 화면이나 네이티브 제공자 누락 |
| [RN129](react-native-app-views.md#rn129) | 탭 선택과 재선택 | 선택 탭과 유지된 화면 상태 |
| [RN130](react-native-app-views.md#rn130) | iOS 창과 탭 바의 경계 | 탭 바·안전 영역·딥 링크 상태 |
| [RN131](react-native-app-views.md#rn131) | Android 선택 상태와 첫 레이아웃 | 첫 배치와 선택한 Android 탭 |
| [RN132](react-native-app-controls.md#rn132) | 첫 색상과 이벤트 응답 | 최초 색과 이벤트에 따른 변경 |
| [RN133](react-native-app-controls.md#rn133) | 표시한 불투명도와 네이티브 알파 | 표시된 수치와 적용된 알파 |
| [RN134](react-native-app-controls.md#rn134) | 오버레이 가장자리·잘림·제거 | 제거 전후 오버레이 개수 |
| [RN135](react-native-app-controls.md#rn135) | 좌표와 늦은 콜백 | 좌표 원점과 콜백이 가리키는 시점 |
| [RN136](react-native-app-controls.md#rn136) | 이벤트 수와 큰 글자 | 전달된 이벤트와 커진 라벨 경계 |
| [RN137](react-native-app-roots.md#rn137) | 자식 삽입 결과를 일반 뷰와 대조 | 자식 순서와 부모 영역 |
| [RN138](react-native-app-roots.md#rn138) | 네이티브 버튼으로 내부 배경 변경 | 중첩 루트와 바뀐 배경 |
| [RN139](react-native-app-roots.md#rn139) | 내부 콘텐츠 크기가 바깥으로 돌아오는 경로 | 전달한 높이와 바깥 배치의 반응 |

[주제 목록](#topics)

<a id="config"></a>

## 호스트 뷰 설정

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN140](react-native-input-cases.md#rn140) | 한 번의 편집과 공개 콜백 두 개 | 편집별 이벤트 수와 콜백 순서 |
| [RN141](react-native-input-cases.md#rn141) | iOS 입력창 안의 링크 | 감지한 링크와 가능한 동작 |
| [RN142](react-native-input-cases.md#rn142) | 이미지 자식과 로딩 표시 | 받아들인 자식과 로딩 상태 |
| [RN143](react-native-input-cases.md#rn143) | 개별 이벤트 목록이 빈 가로 스크롤 | 선택한 호스트와 상속된 이벤트 |
| [RN144](react-native-input-cases.md#rn144) | 문단과 중첩 글자 | 문단 소유자·인라인 범위·선택 |
| [RN145](react-native-input-cases.md#rn145) | `on`이라는 상태 | 상태값과 이벤트 등록 |
| [RN146](react-native-input-cases.md#rn146) | 진행률과 무시되는 입력 | 표시 진행률과 무시된 입력 |

[주제 목록](#topics)

<a id="android"></a>

## Android 뷰 갱신

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN147](react-native-android-cases.md#rn147) | 뒷면, 그림자와 쌓임 순서 | 맨 앞 터치 대상과 실제 그림자 |
| [RN148](react-native-android-cases.md#rn148) | 적용되는 변이 달라지는 테두리 | 물리 모서리별 색과 반경 |
| [RN149](react-native-android-cases.md#rn149) | 상태 삭제와 키보드 초점 | 해제된 의미 상태와 키보드 포커스 |
| [RN150](react-native-android-cases.md#rn150) | 늦게 도착한 편집과 서체 변경 | 조합 범위와 유지된 서체 |
| [RN151](react-native-android-cases.md#rn151) | 선택 가능 단락과 미리 배치한 단락 | 선택한 호스트·인라인 이미지·링크 |
| [RN152](react-native-android-cases.md#rn152) | 같은 행을 계속 보이게 유지하기 | 포커스된 행 키와 표시 위치 |
| [RN153](react-native-android-cases.md#rn153) | 닫기 요청 뒤에도 남는 화면 | 닫기 요청과 실제 창 제거 |

[주제 목록](#topics)

<a id="ios"></a>

## iOS 뷰 갱신과 재사용

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN154](react-native-ios-cases.md#rn154) | 이동, 크기 조절, 화면 모양 변경 | 프레임, 모서리 경로, 결정된 색 |
| [RN155](react-native-ios-cases.md#rn155) | 읽어 주는 범위와 초점 순서 | 대체 낭독값과 포커스 순서 |
| [RN156](react-native-ios-cases.md#rn156) | 순서가 바뀌어 도착한 텍스트 | 마지막 수락 편집과 선택 범위 |
| [RN157](react-native-ios-cases.md#rn157) | 같은 문구에 달라진 단락 | 줄 끝·첨부물·터치 범위 |
| [RN158](react-native-ios-cases.md#rn158) | 키보드가 보일 때 회전 | 보정한 여백과 화면에 보이는 커서 |
| [RN159](react-native-ios-cases.md#rn159) | 첫 새로고침과 스위치 초기값 | 네이티브 초기값과 첫 애니메이션 |
| [RN160](react-native-ios-cases.md#rn160) | 흐림 처리 중 이미지 교체 | 늦게 흐림 처리가 끝난 뒤의 현재 이미지 |
| [RN161](react-native-ios-cases.md#rn161) | 창에 붙은 시트 닫기 | 창 연결·닫힘·포커스 복원 |
| [RN162](react-native-ios-cases.md#rn162) | 숨긴 행을 조회할 때 바뀌는 상태 | 행을 조회하기 전후의 상태 |

[주제 목록](#topics)

<a id="fabric"></a>

## Fabric 기본값과 초기화

| 사례 | 확인할 변화 | 먼저 대조할 항목 |
| --- | --- | --- |
| [RN163](react-native-fabric-cases.md#rn163) | 스위치 값과 색 | 플랫폼 키, 라벨, 손잡이 최종 위치 |
| [RN164](react-native-fabric-cases.md#rn164) | 스위치를 가린 모달 | 가려진 조작부와 다음에 수락한 탭 |
| [RN165](react-native-fabric-cases.md#rn165) | Android 여백과 텍스트 이력 | 이전 값, 초기화한 필드, 기준선 |
| [RN166](react-native-fabric-cases.md#rn166) | 줄바꿈·편집·확대 | 확대 뒤 줄 수와 선택 범위 |
| [RN167](react-native-fabric-cases.md#rn167) | 스크롤 행의 여백 우선순위 | 적용된 변과 다음에 도달하는 행 |
| [RN168](react-native-fabric-cases.md#rn168) | 테마가 바뀔 때의 배경 별칭 | 필터를 통과한 배경 입력 |
| [RN169](react-native-fabric-cases.md#rn169) | iOS 배율과 재사용 | 재사용 뒤 레이어 배율과 픽셀 |
| [RN170](react-native-fabric-cases.md#rn170) | 역할·포커스·동작 | 결합한 접근성 특성과 실제 동작 전달 |

[주제 목록](#topics)
