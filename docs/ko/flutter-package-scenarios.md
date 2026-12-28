[English](../en/flutter-package-scenarios.md) | [简体中文](../zh-CN/flutter-package-scenarios.md) | 한국어

# Flutter 패키지 검증 시나리오

[고정 판본](flutter-package-deltas.md) · [전달 규칙](flutter-compatibility.md) · [변형](flutter-expressive.md) · [컨트롤 경로](flutter-package-effects.md) · [소비자](flutter-package-consumers.md)

SDK와 의존성 판본, 노드별 라이브러리 URI, 호스트, 빌드 모드, 제약, 글꼴, 지역, 방향, 글자 배율, 테마, 입력 순서와 프레임 시간을 고정한다. API가 양쪽에 있는 경우만 내장과 패키지 경로를 비교한다. 새 인자는 패키지 안에서 생략과 명시값을 비교한다. 혼합 가져오기는 래퍼 양쪽을 기록한다. API 없음, 빌드 거부, 단언, 미해결 분기, 건너뛴 프레임과 측정 불일치를 분리한다.

연결한 테스트는 관련 경로의 원문 근거다. 제안한 변형은 해당 범위를 확장할 수 있다. Material 220개와 Cupertino 71개 테스트 파일을 구문 분석해 수신자 없는 `testWidgets` 호출 6,695개와 1,537개, `test` 호출 259개와 12개를 찾았다. 구문 오류는 없었다. 반복, 조건, 생성기와 래퍼에 따라 등록 수가 달라진다. 실행·통과 수는 미검증이다.

## 의존성과 테마 변경

| ID | 입력과 변경 | 독립 비교 | 원문 |
| --- | --- | --- | --- |
| PK01 | 도구 전환 동안 지역을 유지한 뒤 국가와 방향을 바꾼다. | 키별 리소스 타입, 채택된 위임 객체, 자리표시자와 실제 문자열을 비교한다. 빈 도움말과 바뀐 자리표시자로 반복한다. | [Z](flutter-locale-scenarios.md) |
| PK02 | 내장 Material 자식을 감싼다. 밝은 테마를 어둡게 바꾸고 고정 역할과 글자 크기를 바꾼다. | 안팎의 `primary`와 `primaryFixed`를 관측한다. 역할 대체, 글자 스타일 전달과 위젯 재정의를 구분한다. | [M13](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/migration_utility_test.dart#L13) · [M116](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/migration_utility_test.dart#L116) · [M242](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/migration_utility_test.dart#L242) |
| PK03 | 내장 Cupertino 자식을 넣고 위임 목록을 null, `[]`, 사용자 목록 순으로 바꾼다. | 양쪽 경계에서 상속 목록, 리소스 타입별 첫 로드, 동적 색과 텍스트 지표를 기록한다. | [C14](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/migration_utility_test.dart#L14) · [C49](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/migration_utility_test.dart#L49) · [C135](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/migration_utility_test.dart#L135) |
| PK04 | `contrastLevel = 0.25`를 시드 있음, 시드 없음, 명시 구성표만 있음으로 검사한다. | 시드가 있으면 해당 수준이 디버그 검사를 통과한다. 나머지 두 경우의 단언을 따로 확인하고 `0 0.5 1`을 밝기 두 모드에서 비교한다. | [M130](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L130) · [M154](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L154) · [M164](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L164) |
| PK05 | 로컬과 테마의 `sizeVariant`, `iconButtonWidth`, `shapeVariant`를 바꾼다. | 스타일 병합과 `0.5` 전환을 확인하고 최솟값, 실제 상자와 적중 경계를 따로 잰다. | [M23](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_theme_test.dart#L23) |
| PK06 | `material3`와 `material3Expressive`를 전환한다. 누름, 선택, 비활성과 글자 확대를 적용한다. | 버튼 변형 4개, 크기와 폭 15쌍, 결정된 모서리, 색 역할, 오버레이와 제약을 비교한다. | [M35](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_theme_test.dart#L35) |

## 입력과 경로

| ID | 입력과 변경 | 독립 비교 | 원문 |
| --- | --- | --- | --- |
| PK07 | 정렬 가능 열과 고정 열에 다른 로컬·테마 빌더를 주고 방향과 페이지를 바꾼다. | 빌더 호출, 인자, 반환 아이콘 트리, 의미와 실제 순서를 나눠 비교한다. | [M435](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/data_table_test.dart#L435) |
| PK08 | 오늘을 고정한다. 연도 전경색을 다르게 하고 불투명, 투명, 미지정 테두리를 쓴다. | 현재 연도와 인접 연도의 활성·비활성을 비교한다. 그리기 전 테두리를 기록한다. | [M2116](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/calendar_date_picker_test.dart#L2116) · [M2163](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/calendar_date_picker_test.dart#L2163) |
| PK09 | 단일 날짜와 범위 양쪽에 지역 숫자를 입력하고 붙여 넣는다. | 필터 없는 위임과 있는 위임, 각 편집값, 파싱 결과와 역순 끝점을 비교한다. | [M2799](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/date_picker_test.dart#L2799) · [M2818](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/date_picker_test.dart#L2818) |
| PK10 | Material과 두 Cupertino 형식에 `maxLines = 1, 2, null`과 `newline`을 적용한다. | 생략, 텍스트, 여러 줄 키보드 종류별로 디버그 검사와 실제 입력기 요청을 기록한다. | [M](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/text_field.dart#L368) · [C](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/lib/src/text_field.dart#L483) |
| PK11 | 왼쪽에서 쓰는 입력 위에 오른쪽에서 쓰는 라벨을 둔다. 라벨 문자열을 사용자 라벨로 바꾼다. | 문자 순서와 잘림을 커서 방향과 따로 확인한다. 복사와 축소 장식에서도 반복한다. | [M](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/input_decorator.dart#L2392) |
| PK12 | 두 라이브러리에서 경로와 페이지로 각각 열고 `includeRouteSemantics`를 전환한다. | 로컬 범위 노드와 명시 자식을 비교한다. 래퍼가 없어도 팝 순서를 기록한다. | [M1200](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/page_test.dart#L1200) · [M1218](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/page_test.dart#L1218) · [C2343](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/route_test.dart#L2343) · [C2361](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/route_test.dart#L2361) |
| PK13 | `hasPlatformViews`를 끄고 켠 채 시트를 열고 덮는다. | 전환 중, 정지와 복귀 시 독립 레이어 기록을 비교한다. 호스트 없이는 실제 네이티브 콘텐츠를 미검증으로 둔다. | [C2355](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/sheet_test.dart#L2355) · [C2375](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/sheet_test.dart#L2375) |
| PK14 | 탭 `0 1 2`개에 처음, 마지막과 범위 밖 인덱스를 쓴다. | 탭과 콜백 전에 디버그 허용 여부를 기록한다. 항목 하나를 내장 생성자와 비교한다. | [C25](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/bottom_tab_bar_test.dart#L25) · [C38](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/bottom_tab_bar_test.dart#L38) |

## 상호작용과 오버레이

| ID | 입력과 변경 | 독립 비교 | 원문 |
| --- | --- | --- | --- |
| PK15 | 화살표로 제안을 이동한 뒤 한 번은 확정하고 한 번은 취소한다. | 강조 인덱스, 선택 의미, 색, 콜백 횟수와 확정값을 독립 확인한다. | [M878](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/autocomplete_test.dart#L878) |
| PK16 | `A` 뒤 `B`를 시작하고 `B` 뒤 `A`를 완료한다. 다음 완료 전에 닫고 전체 화면에서 크기를 바꾼다. | 이전 응답이 최신 결과를 덮지 않아야 한다. 빌드별 마운트 여부와 제약을 기록한다. | [M2214](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/search_anchor_test.dart#L2214) · [M2264](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/search_anchor_test.dart#L2264) |
| PK17 | 서랍을 열고 빠르게 두 번 닫은 뒤 닫는 중 끌기와 팝을 시험한다. | 제목 의미, 로컬 이력 수, 닫힘 시각과 다음 경로를 대조한다. 역방향 중 폐기도 확인한다. | [M1534](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/drawer_test.dart#L1534) · [M1599](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/drawer_test.dart#L1599) |
| PK18 | 라벨 있는 하위 메뉴를 열고 글자를 확대하고 내부 포커스 상태로 닫는다. | 의미 컨테이너, 클립 전후 경계와 포인터·포커스가 허용된 마지막 프레임을 찾는다. | [M7051](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/menu_anchor_test.dart#L7051) |
| PK19 | 아이콘 대신 사용자 자식을 쓴다. 두 터치 크기에서 활성, 펼침과 비활성을 시험한다. | 각 버튼 노드, 동작, 펼침 플래그와 측정 적중 사각형을 확인한다. | [M1387](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/popup_menu_test.dart#L1387) |
| PK20 | 일반·서식 도움말을 전환한다. 위젯과 테마 값을 반대로 두고 `0.5`를 지난다. | 호버, 길게 누름과 종료의 포인터 전달과 시간을 잰다. 종료 지연을 바꿔 테마를 복사한 뒤 반복한다. | [M1649](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/tooltip_test.dart#L1649) · [M1733](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/tooltip_test.dart#L1733) |

## 기하와 렌더링

| ID | 입력과 변경 | 독립 비교 | 원문 |
| --- | --- | --- | --- |
| PK21 | 각 손잡이에 포커스를 준다. 두 탐색 모드와 방향에서 왼쪽, Enter, 왼쪽, 포커스 상실을 시험한다. `divisions = 3` 뒤 null을 준다. | 편집 모드, 포커스 손잡이, 반올림 후보, 간격 검사, 이산 매핑, 콜백과 부모 값을 기록한다. 터치와 키보드 강조를 비교한다. | [M2787](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2787) · [M2846](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2846) · [M2904](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2904) · [M2937](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2937) · [M4209](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L4209) · [M4260](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L4260) |
| PK22 | 표시기 화면 폭 `0 1 63 64 65`와 무제한 배치에서 긴 라벨을 쓴다. | 해당 폭이 페인터에 도달하면 입력 최댓값은 `∞ 0 0 0 1`과 `∞`다. 앞 단계 거부와 실제 잘림은 별도로 기록한다. | [M3688](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/slider_test.dart#L3688) |
| PK23 | 가중 캐러셀을 마지막 자식까지 스크롤하고 크기를 바꾼 뒤 무한 소스로 반복한다. | 마지막 인덱스 분기, 끝 오프셋과 두 추정값을 비교한 뒤 스크롤 크기를 읽는다. | [M206](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/carousel_test.dart#L206) · [M300](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/carousel_test.dart#L300) |
| PK24 | 로컬 장식과 상속 장식을 주고 잘못된 선택 후 드롭다운 폼을 초기화한다. | 생성자 연결부터 본다. 선택값, 검증 메시지와 밑줄을 비교한다. 지역 이름 변경만으로 시각 판정을 내리지 않는다. | [M4912](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/dropdown_test.dart#L4912) |
| PK25 | 패키지 리소스가 있을 때와 없을 때 `InkSparkle`을 트리거한다. | 실제 번들의 각 키, 첫 요청, 프로그램 완료나 오류와 첫 그리기 프레임을 확인한다. 근거가 없으면 그대로 남긴다. | [M15](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/ink_sparkle_test.dart#L15) · [M39](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/ink_sparkle_test.dart#L39) |
| PK26 | 모든 카드 변형, 시트 손잡이와 표면 색조를 두 기본 팔레트에서 비교한다. | 원문 이동 후에도 평가 기본값이 같은지 확인한다. 주요색을 재정의하고 색조 의존성을 다시 본다. | [M9](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/card_test.dart#L9) · [M37](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/card_test.dart#L37) · [M62](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/card_test.dart#L62) |

## 관측별 판정

쌍을 이룬 위치와 환경을 기록하고 독립 호스트 응답을 추적한다. 모델과 미지원·누락 개념을 확인한 뒤 기하, 의미와 픽셀을 따로 판정한다. 원문 근거만으로 검증 완료로 올리지 않는다. [호스트 한계](flutter-host.md)를 전 구간에 적용한다.
