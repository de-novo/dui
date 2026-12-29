[English](../en/flutter-host-scenarios.md) | [简体中文](../zh-CN/flutter-host-scenarios.md) | 한국어

# Flutter 호스트 시나리오

[#1495](https://github.com/de-novo/dui/issues/1495), [#2038](https://github.com/de-novo/dui/issues/2038), [#2048](https://github.com/de-novo/dui/issues/2048)에 제안하는 사례다. **신규 실행은 전부 미검증이다.** [보존 자료 대조](flutter-host-evidence.md)는 이전 픽스처를 다룬다. 향후 실행 전에 [실행 제한](flutter-host.md)을 검토한다. 기기 확인은 기본 경로에서 제외한다.

## 사례별 최소 기록

- [빌드 기록](flutter-builds.md), 경로와 인수, 시드, 시간, 콘텐츠, 자산, 글꼴 해시, OS, 엔진, 바인딩과 명령 식별을 고정한다. 라벨이 있는 동작, 비활성 변형, 편집 텍스트가 있는 실제 프로젝트 화면을 선택한다. 한 화면에 없으면 진입 경로를 나눠 기록한다. 비민감 합성 데이터를 쓴다.
- 사건마다 뷰, 입력 기기, 위치, 시간과 결과 [프레임 사실](flutter-observations.md)을 남긴다. 입력 전, 전달 후, 다음 프레임 후, 지정한 중간 시각과 제한한 종료 시점에 표본을 얻는다. 새 실행과 같은 인스턴스의 전환을 반복한다. 남은 작업, 오류, 진단 사유와 빠진 단계를 기록한다.
- 원본 SDK 또는 기기, CLI와 버전 모델, 공통 배치, GPUI, 독립 비교의 기록을 분리한다. 합격선과 차이의 귀속 기준은 채점 전에 고정한다. 시험 대상 변환에서 복사한 기대값은 거부한다. 픽셀이 같아도 모델이나 그리기의 미지원 사실을 드러낸다.

## 초기와 상호작용 프레임

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| O01 | 실제 진입점, 선택 루트 직접 마운트, 리프 픽스처를 차례로 비교한다. | 정의된 첫 프레임, 로딩, 준비, 빈 값과 오류 분기를 남긴다. 건너뛴 시작 처리, 의존성, 탐색, 상속 입력을 식별한다. <a id="case-o01"></a> |
| O02 | [누름](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L1885) 유지 후 대상 위에서 놓고 [취소](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_pointer.dart#L595)로 반복한다. | 적중 경로, 눌림 구간, 인식 제스처, 콜백 횟수, 상태 소유자, 바뀐 픽셀과 정리를 대조한다. 취소된 탭은 탭 동작을 확정하면 안 된다. <a id="case-o02"></a> |
| O03 | 길게 누르기 콜백까지 고려해 같은 버튼을 비활성화하고 다시 활성화한다. | 터치, [키](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L2212), [접근성 동작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L418)을 따로 반복한다. 앱 효과, 포커스, 스타일, 노출 동작과 무관한 컨트롤을 확인한다. <a id="case-o03"></a> |
| O04 | 한글과 라틴 문자 혼합 텍스트의 [선택과 조합 범위](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L210)를 바꾸고 포커스를 옮겨 키보드를 숨긴다. | 컨트롤러와 콜백, 커서, 스크롤, 유효성, 포커스와 접근성 의미를 대조한다. 실제 IME는 독립 확인한다. 모든 산출물에서 비밀번호 내용을 제외한다. <a id="case-o04"></a> |
| O05 | 긴 목록을 경계 너머로 [끌고](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L1591) 멈춘 뒤 키가 있는 행을 재정렬하고 돌아온다. | 마운트 범위, 캐시, 스크롤 보정, 키에 따른 상태 유지, 포커스와 클립을 확인한다. 없는 항목의 기하를 외삽하지 않는다. <a id="case-o05"></a> |
| O06 | 정사각형을 45° 돌리고 컨트롤을 겹친 뒤 자식을 무대 밖으로 옮긴다. | 네 꼭짓점, 실제 클립, 그리기 순서, 적중과 접근성 탐색을 비교한다. 배치됐지만 보이지 않는 자손을 보존한다. <a id="case-o06"></a> |
| O07 | [초기 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L690)를 바꾸고 자식 내비게이터 위에 대화상자를 올려 [뒤로 가기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1125)를 요청한다. | 소유 스택, 차단막, 포커스, 결과, 거부와 복귀 화면을 확인한다. 네이티브 예측형 뒤로 가기는 별도 근거가 필요하다. <a id="case-o07"></a> |
| O08 | [생명주기 변경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1344)을 전달하고 등록 상태 유무별로 [복원](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L755)을 시도한다. | 선택 탭, 필드와 스크롤 위치를 선언된 복원 동작과 대조한다. 테스트 재구성, OS 프로세스 종료와 핫 리로드는 별도 경로다. <a id="case-o08"></a> |

## 환경 입력을 하나씩 변경하기

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| O09 | [DPR](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1050) 1과 2에서 [물리 크기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1130)를 각각 390 × 844, 780 × 1688로 두어 논리 크기 390 × 844를 유지한다. 논리 크기 1440 × 920에서도 반복한다. | 실제 [뷰 제약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1477), 자산 선택, 픽셀 맞춤과 논리 프레임을 확인한다. 그림 표본 배율만 바꾼 대조군도 둔다. <a id="case-o09"></a> |
| O10 | [여백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1102), [키보드 가림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1210), [디스플레이 특성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1076)을 따로 바꾼 뒤 결합한다. | 뷰 입력을 상속된 가림값, 안전 영역 소비, 스크롤 보정과 오버레이 경계에 대조한다. 일관성 없는 합성 프로필은 거부한다. <a id="case-o10"></a> |
| O11 | 시스템, 강제, 부분 재정의 테마에서 [밝기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L370)를 밝게 → 어둡게 → 밝게로 바꾼다. 포커스 또는 비활성 상태를 유지한다. | 전환과 새 마운트에서 테마별 최종값과 프레임을 따로 확인한다. 그대로인 컨트롤과 아이콘 [대체 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L395)도 본다. <a id="case-o11"></a> |
| O12 | [시스템 배율](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L341)을 1 → 1.5 → 2 → 1로 바꾼 뒤 알려진 비선형 [배율 함수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1799)를 사용한다. | 12, 16, 32의 실효 크기, 줄바꿈, 잘림, 기준선, 적중 대상과 접근성 텍스트를 기록한다. [줄 높이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L487)와 [자간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L539)은 따로 시험한다. <a id="case-o12"></a> |
| O13 | [언어권](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L301) 순서와 방향을 바꾸고 대체 글꼴 하나를 제거한다. | 실제 언어권 결정, 조판, 방향 혼합, 접근성 의미와 빠진 글리프를 확인한다. 글꼴 환경이 다르면 픽셀 비교를 거부한다. <a id="case-o13"></a> |
| O14 | [접근성 특성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L768)을 각각 바꾼 다음 고대비, 큰 글자와 애니메이션 감소를 결합한다. | 실제 테마, 시간 경과, 포커스와 읽기 순서를 대조한다. 음성 출력, 네이티브 설정과 입력 전달은 기기에서 별도 검증한다. <a id="case-o14"></a> |

## 실패와 최신성 대조

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| O15 | 플러그인이나 자산을 누락한 다음 명시적 테스트 응답을 제공한다. | 실패, 대체 UI, 빠진 플랫폼 콘텐츠와 대체 출처를 식별한다. 성공이나 기기 결과를 지어내지 않는다. <a id="case-o15"></a> |
| O16 | 새 프로세스에 같은 입력을 두 번 주고 시간과 난수를 각각 변경한다. | 고정 설정에서 정규화된 트리, 사건 순서, 기하와 픽셀 해시를 대조한다. 허용 변화를 기록한다. 통제할 수 없는 차이는 실행을 차단한다. <a id="case-o16"></a> |
| O17 | 도구 자체 통신을 별도 기록하고 준비와 러너의 네트워크 격리를 평가한다. | 프로세스 트리의 독립 근거가 필요하다. 기본 루프백 리스너는 엄격한 소켓 금지와 충돌한다. 모의 응답만으로 부족하다. <a id="case-o17"></a> |
| O18 | 연속 애니메이션, 대기 작업, 명시적 취소와 통제된 자원 제한 사례를 나눈다. | 프레임 표본 수를 제한한다. 실시간 기한, 메모리 정점, 전체 종료, 오래된 결과와 대체 경로를 확인한다. M1 16 GB 측정은 해당 장비에서만 기록한다. <a id="case-o18"></a> |
| O19 | 커서 너비와 스크롤바 두께를 지정, 변경, 제거한다. 모델 미표현 스타일과 미지원 그리기 연산을 포함한다. | [변환](flutter-traces.md)을 따라 기본값 복원과 남은 차이를 추적한다. `unmodeledStyle`, 렌더 한계와 미검증을 별도로 보존한다. <a id="case-o19"></a> |
| O20 | 선언, 자산, 테마나 생성 입력을 하나씩 바꾼다. 요청을 겹치고 오류를 낸 뒤 수정한다. | CLI 다시 불러오기, 원본 갱신과 새 재시작을 대조한다. 이전 응답, 다른 변형, 섞인 입력 해시와 [미처리 실패](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L997)를 거부한다. 근거 누락을 보존한다. <a id="case-o20"></a> |

각 묶음 후 [테스트 뷰](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1294), [디스패처](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L804), 표면 크기 재정의, 전역 플래그, 콜백, 입력 기기와 활성 자원을 초기화한다. 기준 사례를 다시 실행해 누수를 찾는다. 새 프로세스 대조도 필요하다.
