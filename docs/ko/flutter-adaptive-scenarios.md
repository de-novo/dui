[English](../en/flutter-adaptive-scenarios.md) | [简体中文](../zh-CN/flutter-adaptive-scenarios.md) | 한국어

# Flutter 적응형 동작 시나리오

[플랫폼 선택](flutter-mobile-scope.md) · [컨트롤 규칙](flutter-adaptive.md) · [입력 경로](flutter-adaptive-inputs.md) · [호스트 제약](flutter-host.md)

제안하는 비교 절차다. 먼저 SDK, 패키지 잠금, OS, 빌드 모드, 단언, 로캘, 방향, 글꼴, 크기와 시계를 고정한다. 필요한 곳에 Material 상위 요소와 미디어 정보, 지역화를 제공한다. 상태 유지 검사 외에는 새 프로세스에서 각 쌍을 시작한다. SDK와 독립 패키지 가져오기는 별도 실행으로 비교한다.

초기, 입력, 콜백, 재빌드 후, 안정 프레임을 분리한다. 위젯, 반환 자식, 부분, 해석 상태, 경계, 방향, 글자 측정값, 시맨틱 소유자와 동작을 기록한다. 소스, 출현 위치, 부분과 프레임으로 맞춘다. [모델 변환](flutter-conversion.md), [기하](flutter-layout.md), [페인트](flutter-paint.md)를 따로 검사한다. 네이티브 이벤트가 없으면 미검증이고 그리기 실패는 이유가 따로 필요하다.

## 입력 분리

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| AP01 | Linux, 단언 켬, `FLUTTER_TEST=false`, 재정의 없음 | 키가 존재하므로 기본값은 Android, IO의 OS는 Linux다. <a id="case-ap01"></a> |
| AP02 | 테마만 iOS로 변경 | 체크박스 자식이 바뀐다. [포매터 호출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1158)은 iOS를 보고 전역 아이콘 선택은 Android를 유지한다. <a id="case-ap02"></a> |
| AP03 | Android 테마를 유지하고 디버그 값만 iOS로 변경 | 적응형 스위치는 Android 분기를 유지한다. [뒤로 가기 아이콘](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L39)을 확인하고 재정의 값을 복원한다. <a id="case-ap03"></a> |
| AP04 | 모바일 변형 뒤 일반 테스트 실행 | 세 대상과 이전 재정의 복원을 기록한다. 캐시된 객체는 따로 확인한다. <a id="case-ap04"></a> |
| AP05 | Android → iOS 테마를 `0.49`, `0.5`, `0.51`에서 보간 | Android, iOS, iOS를 기록한다. 연속적인 색 변화와 자식 교체를 나눠 비교한다. <a id="case-ap05"></a> |
| AP06 | 스크롤 래퍼 플랫폼만 변경 | 래퍼 플랫폼과 위임 대상의 물리·초과 스크롤 동작을 비교한다. 불일치를 보존한다. <a id="case-ap06"></a> |
| AP07 | 뒤로 가기 제스처 도중 테마 변경 | 시작과 진행 중, 취소 후의 보존된 플랫폼을 확인한다. 사용자 지정 전환 빌더도 비교한다. <a id="case-ap07"></a> |
| AP08 | 데스크톱 호스트에서만 입력 동작 지정 | OS 디버그 검사와 대상별 UI를 구분한다. 기기 IME의 수락 여부는 미검증이다. <a id="case-ap08"></a> |

## 컨트롤과 행, 시맨틱

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| AP09 | 값이 null인 [체크박스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/checkbox_test.dart#L2310)에서 세 상태 끄기 | 혼합 시맨틱을 먼저 기록한다. null인 채로 세 상태를 끄면 생성자 단언에 걸린다. <a id="case-ap09"></a> |
| AP10 | [체크박스 행](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/checkbox_list_tile_test.dart#L1159)에 `enabled=false`와 콜백 지정 | 행과 컨트롤을 따로 탭한다. 각각의 차단 조건과 병합 동작을 확인한다. <a id="case-ap10"></a> |
| AP11 | 부모가 제안된 체크박스 변경을 거절 | 콜백 값을 기록한다. 재빌드 뒤 원래 값을 확인한다. 수락 경로와 세 상태에서도 반복한다. <a id="case-ap11"></a> |
| AP12 | [라디오](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/radio_test.dart#L1979)에 명시·상속·부재 레지스트리 적용 | 선택 순서와 포커스 노드를 확인한다. 콜백과 레지스트리 없이 강제로 켜면 디버그 단언을 예상한다. <a id="case-ap12"></a> |
| AP13 | 선택된 [라디오 행](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/radio_list_tile_test.dart#L1343)을 두 번 탭 | 해제 허용과 부모 수락을 교차한다. 레지스트리와 콜백 전달을 따로 센다. <a id="case-ap13"></a> |
| AP14 | 방향을 반전하고 행 선택만 변경 | 라디오의 시작 위치와 체크박스·스위치의 끝 위치를 확인한다. 선택 색과 실제 값을 비교한다. <a id="case-ap14"></a> |
| AP15 | 세 줄 [스위치 행](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_list_tile_test.dart#L2053)의 부제목 생략 | 레이아웃 전 단언을 확인한다. 부제목을 복원하고 글자를 두 배로 키워 높이와 터치 경계를 확인한다. <a id="case-ap15"></a> |
| AP16 | 행과 체크박스 모양을 다르게 하고 자식 배율 변경 | 모양의 소유자, 페인트·배치 경계, 터치 대상, 병합 시맨틱 경계를 각각 확인한다. <a id="case-ap16"></a> |

## 경계와 상태 변경

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| AP17 | [슬라이더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3318)에서 `min = max = value = 0.5` | Android 비활성 결과와 iOS 정규화 위험을 비교한다. 최초 생성과 비어 있지 않은 범위에서 갱신할 때를 모두 본다. <a id="case-ap17"></a> |
| AP18 | 보조 값 범위 초과와 분할 수 0을 각각 지정 | iOS 경로에서도 단언을 확인한다. 이후 유효 범위로 바꿔 iOS에서 빠진 값을 본다. <a id="case-ap18"></a> |
| AP19 | [분할 수와 값을 동시에 변경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3724) | 중간점 직전, 해당 지점, 직후의 반올림을 확인한다. 콜백 순서와 시맨틱 값, 안정된 손잡이 위치를 비교한다. <a id="case-ap19"></a> |
| AP20 | 밝기 두 조건에서 [손잡이 색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3812) 생략 후 지정 | iOS의 흰색 기본값과 명시색을 확인한다. 트랙 색은 분리한다. <a id="case-ap20"></a> |
| AP21 | [스위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_test.dart#L1188)에 이전 활성 색만 지정 | 손잡이와 트랙 중 어느 쪽에 적용됐는지 확인한다. iOS에서는 내부 설정과 CupertinoSwitch 자식의 부재를 본다. <a id="case-ap21"></a> |
| AP22 | 명시 색 다음에 상태별 색 추가 | 선택과 비활성을 함께 적용한다. null이 아닌 결과와 null 대체 경로를 비교한다. [포커스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_test.dart#L4034)는 분리한다. <a id="case-ap22"></a> |
| AP23 | 패딩, 테마 조정, 터치 영역을 한 항목씩 변경 | 외부 크기, 그려진 트랙과 시맨틱 경계를 비교한다. 이후 비활성 불투명도를 따로 본다. <a id="case-ap23"></a> |
| AP24 | 대응 이미지 없이 오류 리스너 설정 | 두 이미지 조건을 확인한다. 디코딩 실패 검사는 이미지 지정 후에 한다. <a id="case-ap24"></a> |

## 표시기와 대화상자, 공유 객체

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| AP25 | [진행률](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/progress_indicator_test.dart#L1160)을 null에서 `-1`, `0`, `0.5`, `1`, `2`로 변경 | 애니메이션과 범위가 제한된 진행률을 비교한다. 생략된 시맨틱 레이블과 [눈금 색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/progress_indicator_test.dart#L1185)은 분리한다. <a id="case-ap25"></a> |
| AP26 | 당겨서 [새로고침](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/refresh_indicator_test.dart#L810)하고 완료 지연 후 종료 | 숨김, 준비, 대기, 안정 상태를 비교한다. 반환 표시기와 콜백, 스크롤 오프셋을 각각 기록한다. <a id="case-ap26"></a> |
| AP27 | 닫기 인자 없이 [적응형 대화상자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2809) 밖을 탭 | Android는 닫힘, iOS는 유지가 예상된다. 참과 거짓을 명시해 반복하고 경로 결과를 센다. <a id="case-ap27"></a> |
| AP28 | [적응형 앱 정보](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/about_test.dart#L1822)로 반복 | 전달된 기본값으로 양쪽 모두 닫을 수 있다. 라이선스 동작도 실행해 다음 경로를 확인한다. <a id="case-ap28"></a> |
| AP29 | 배경막 색과 [애니메이션 스타일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2877) 지정 | 전달 여부와 밝기별 해석 색, 전환 시간을 확인한다. 경로와 내용을 나눠 비교한다. <a id="case-ap29"></a> |
| AP30 | 긴 [알림 내용](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2772)에 동작과 컨트롤러 두 개 지정 | 글자를 두 배로 키운다. 독립 오프셋과 넘침, 제목 시맨틱, 동작 순서와 포커스를 비교한다. <a id="case-ap30"></a> |
| AP31 | 텍스트 선택 후 테마만 변경하고 다음에는 전역 기본값만 변경 | 도구 모음과 버튼 레이블, 실제 콜백을 비교한다. 두 도구 모음 클래스와 명시한 자식 목록을 확인한다. <a id="case-ap31"></a> |
| AP32 | 돋보기 설정을 읽은 뒤 같은 프로세스에서 재정의 변경 | 보존된 핸들 표시와 이후 빌더 선택을 새 프로세스에서 반대 순서로 실행한 경우와 비교한다. <a id="case-ap32"></a> |

연결한 SDK 테스트는 참고 위치다. 여기서 추가한 조합과 실패 예상 사례에는 독립 근거가 필요하다. 과거 결과는 [호스트 근거](flutter-host-evidence.md), 실패 처리는 [검증 시나리오](flutter-host-scenarios.md)를 따른다.
