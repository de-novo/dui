[English](../en/flutter-effect-scenarios.md) | [简体中文](../zh-CN/flutter-effect-scenarios.md) | 한국어

# Flutter 효과와 재조회 시나리오

[판단 기준](flutter-effect-checks.md) · [추가 호출자](flutter-extra-callers.md) · [접근자 쌍](flutter-accessors.md) · [시나리오](flutter-effect-scenarios.md)

[후속 집합](flutter-effect-checks.md)에 대한 검증 제안이다. SDK, 패키지 그래프, 기기 조건, 모드, 프레임, 글꼴과 로케일을 고정하고 한 번에 한 변수만 바꾼다. 선언과 기본값, 수락된 값과 선택 연산, 모델 필드나 누락, 독립 관측과 렌더러 결과를 기록한다. 최초의 불일치를 남긴다. 여기서는 앱, 엔진 테스트와 브리지를 실행하지 않았다.

## 접근성과 텍스트

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| EC01 | 일반 필드를 포커스 없이 시작해 포커스를 준 다음 읽기 전용으로 바꾼다. | [교체 등록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1383), 공개된 `setText`와 플랫폼 동작을 비교한다. 이 경로에서는 가운데 단계만 등록될 것으로 본다. <a id="case-ec01"></a> |
| EC02 | 포커스와 편집 가능 상태를 유지하고 선택 기능만 껐다 켠다. | [`setSelection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1379)과 `setText`를 따로 본다. 다음에는 선택 유효성을 바꾸고 커서 동작을 검사한다. <a id="case-ec02"></a> |
| EC03 | 합성 표본으로 보충 평면 문자 하나를 넣고 가림 설정을 전환한다. | [렌더 객체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1341)에서는 스칼라 하나에 가림 문자 두 개를 예상한다. 플래그, 플랫폼 값의 길이와 보이는 글리프 수를 분리한다. <a id="case-ec03"></a> |
| EC04 | 포매터 제한보다 긴 텍스트로 시맨틱 동작을 통해 교체한다. | [제안한 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1402), [포매터 결과](flutter-formatting.md), 수락된 선택과 다음 공개 노드를 본다. <a id="case-ec04"></a> |
| EC05 | 읽기 전용이고 가리지 않은 모바일 컨트롤의 텍스트 구간에 인식기를 준다. | [명시적 자식 노드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1330)와 경계, 동작 대상을 확인한다. 값이 없다고 판정하기 전에 자식을 본다. <a id="case-ec05"></a> |
| EC06 | 텍스트 처리기가 등록된 노드의 동작을 차단한 뒤 해제한다. | [공개 동작 마스크](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4065)와 처리기 표를 따로 확인한다. 포커스 획득과 상실을 대조한다. <a id="case-ec06"></a> |
| EC07 | 병합한 상위 노드에 조건이 맞는 자식 하나를 두고 제거한 다음 이전 ID를 쓴다. | 공개 ID와 [처리기 소유자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5295)를 기록한다. 일치하는 노드가 없으면 처리기도 없다. 프레임별로 다시 확인한다. <a id="case-ec07"></a> |
| EC08 | 한 구성에 혼합 참, 혼합 거짓, 선택 거짓을 쓰고 첫 연산과 마지막 연산의 순서를 바꾼다. | [첫 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6545)는 거짓, 두 번째는 혼합으로 끝난다. 열거값, 두 게터와 플랫폼 상태를 비교한다. <a id="case-ec08"></a> |

## 그리기와 엔진 관측

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| EC09 | 마이터 이음 외곽선에 각각 `0`, `4`, `6`을 새로 설정한다. | [게터와 유효 한계](flutter-accessors.md)를 비교한다. 너비를 고정하고 각도를 바꿔 모서리 픽셀을 본다. <a id="case-ec09"></a> |
| EC10 | 한계 `6`인 외곽선을 복사하고 게터 값으로 설정한 새 객체와 대조한다. | [저장 내용 복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1301)는 `6`을 유지한다. 재대입은 `2`로 예상한다. 마이터가 아닌 이음과 대조한다. <a id="case-ec10"></a> |
| EC11 | 필터를 두 번 적용하고 바꾼 뒤 지운다. | [생성 객체 동등성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1693), 새 그리기와 별도 경계 픽셀을 본다. 로그용 읽기만으로 그리기를 확인할 수 없다. <a id="case-ec11"></a> |
| EC12 | 대상 클립을 고정한 뒤 캔버스를 `2`배 확대하고 복원한다. | [경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/canvas_test.dart#L977)를 비교한다. 로컬 좌표는 절반이고 대상 경계는 유지된다. 복원을 확인하고 보수적 경계와 실제 경로가 덮는 영역을 구분한다. <a id="case-ec12"></a> |
| EC13 | 각각 저장 횟수 `6`에서 시작해 `2`, `0`, `7`로 복원한다. | [예상 횟수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/canvas_test.dart#L1277)는 `2`, `1`, `6`이다. 다음 연산의 변환과 클립을 확인한다. <a id="case-ec13"></a> |
| EC14 | 길이 `10`인 수평 선분을 측정한 뒤 강제로 닫는다. | [길이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/path_test.dart#L134)는 `20`이 된다. 거리 `1`에서 위치와 각도를 본 뒤 윤곽을 바꿔 반복자의 소유 관계를 확인한다. <a id="case-ec14"></a> |
| EC15 | 올바른 스칼라 유니폼과 잘못된 성분 인덱스 `-1`, `2`를 쓴다. | [`IndexError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L179)와 컴파일된 셰이더 자료 누락을 구분한다. 수락된 슬롯과 출력 표본을 남긴다. <a id="case-ec15"></a> |
| EC16 | 같은 셰이더 프로그램에서 알려진 샘플러와 미지의 이름을 선택한다. | 이 픽스처에서 [알려진 이름](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1215)은 슬롯 `0`을 고른다. 미지의 이름은 조회에 실패한다. 표본 이미지는 별도로 검사한다. <a id="case-ec16"></a> |

## 상태 변화와 호스트 경계

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| EC17 | 디버그 조회 사이에 이미지 셰이더를 해제한다. 단언을 끈 조건과 대조한다. | [테스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/image_shader_test.dart#L20)는 거짓에서 참으로 바뀌기를 기대한다. [디버그 게터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4845)는 단언 안에서만 지역 변수를 초기화한다. 릴리스 수명은 별도로 추적한다. <a id="case-ec17"></a> |
| EC18 | 같은 로케일 목록을 유지한 뒤 바꾸고 수신기를 교체한 후 복원한다. | [동일 목록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1104)은 이 갱신을 건너뛴다. 변경 시 구성 콜백이 로케일 콜백보다 앞서는지, 등록 영역, 재빌드와 선택된 문자열을 본다. <a id="case-ec18"></a> |
| EC19 | 같은 동적 색을 재사용한다. 밝은 모드에서 어두운 고대비 대안만 바꾸고 모드를 바꾼다. | 보이는 색보다 [동등성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1067)이 먼저 바뀔 수 있다. 환경, 유효 색과 그리기를 기록한다. 해시가 같아도 동등성이나 재그리기를 입증할 수 없다. <a id="case-ec19"></a> |
| EC20 | 뷰포트 비율을 설정하고 반복한 뒤 캐시 범위를 지운다. | [같은 값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L603)이면 이 경로에서는 무효화를 건너뛴다. null은 [논리 픽셀 `250`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L289)을 복원한다. 레이아웃 요청, 생성된 자식과 표시된 자식을 비교한다. <a id="case-ec20"></a> |
| EC21 | 캐러셀 측정값을 먼저 방향 없이 복사한 다음 반대 방향으로 복사한다. | [상속한 축](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/carousel.dart#L1630)과 명시한 재정의를 확인한다. 스크롤 위치, 그려진 항목 순서와 시맨틱 탐색을 따로 본다. <a id="case-ec21"></a> |
| EC22 | 선호 높이 예제를 더 좁은 부모 제약에서 반복한다. | [예제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/test/widgets/preferred_size/preferred_size.0_test.dart#L27)는 선언 높이와 배치 높이를 비교한다. 부모 조건마다 둘을 기록한다. 선호 크기만으로 최종 기하를 정할 수 없다. <a id="case-ec22"></a> |
| EC23 | 테스트 소유자와 모바일 기본값을 비교한다. 같은 데스크톱 호스트에서 대상 플랫폼 재정의만 바꾼다. | [테스트 등록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1301)과 [실제 운영체제 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_io.dart#L33)을 확인한다. 대상 재정의만으로 테스트 창을 모바일 창으로 바꿀 수 없다. <a id="case-ec23"></a> |
| EC24 | 시맨틱을 켜고 핸들을 하나 더 얻은 뒤 해제하고 픽스처를 초기화한다. | [초기 핸들 수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L1090)와 비교한다. 핸들 누수, [동작 초기화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1145)와 시맨틱 출력 변화를 구분한다. <a id="case-ec24"></a> |
